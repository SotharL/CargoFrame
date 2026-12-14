//! Jira: the reference destination. Works with Jira Cloud (e-mail + API token) and Jira Server or
//! Data Center (personal access token) through REST API v2, which both understand.
//!
//! A share creates an issue, or updates the one the `issue` field names, and attaches the
//! screenshot and, if files were ticked, their zip. An update does to each field what its mapping
//! says (replace it, add below it, add one line, add labels, count one more, leave it); a
//! `comment` field adds a comment either way; `react` votes for an issue that was there. A layout
//! of 0.7.0 or before says none of this: its description becomes a comment, as then. What it has
//! already done is recorded in [`Progress`], so a retry after a failed upload never creates a
//! second issue or updates twice.

use crate::ctx::Ctx;
use crate::error::{from_net, from_response, invalid, not_set_up};
use crate::model::{self, JiraAuth};
use crate::oauth::{self, ClientAuth, OAuthClient, Redirect};
use crate::payload::{first_line, Field, FieldKind, OptionItem, Payload, SendOutcome, Update};
use crate::richtext::{render, Style};
use crate::{Connector, Describe, FieldSpec, InsideSpec, ListSpec, Status};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use cargoframe_i18n::{msg, t, tf};
use cargoframe_net::{check_url, encode_component, Body, Method, Multipart, Request, Response};
use cargoframe_safe::{FailureKind, SendError};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

pub struct JiraConnector {
    settings: model::Jira,
    /// How long the browser sign-in may take (OAuth).
    wait: std::time::Duration,
}

impl JiraConnector {
    pub fn new(settings: model::Jira) -> Self {
        Self {
            settings,
            wait: std::time::Duration::from_secs(180),
        }
    }

    /// A shorter wait for the browser sign-in (tests).
    #[cfg(test)]
    pub fn with_wait(mut self, wait: std::time::Duration) -> Self {
        self.wait = wait;
        self
    }

    /// Jira Data Center's OAuth 2.0 provider, as the incoming application link made by the
    /// company's administrator: authorization code with PKCE, the `WRITE` scope (create and
    /// update issues), the redirect `http://127.0.0.1:<port>/callback` registered in the link.
    fn oauth_client(&self, ctx: &Ctx) -> Result<OAuthClient, SendError> {
        let client_id = self.settings.client_id.trim();
        if client_id.is_empty() {
            return Err(not_set_up(t("Jira needs the Client ID of the incoming application link: ask your Jira administrator for it, then paste it in Connections")));
        }
        let base = self.base()?;
        Ok(OAuthClient {
            auth_url: format!("{base}/rest/oauth2/latest/authorize"),
            token_url: format!("{base}/rest/oauth2/latest/token"),
            // Jira has no revocation address: the person can revoke it in their profile
            revoke_url: None,
            client_id: client_id.to_string(),
            client_secret: ctx
                .secret("client_secret")?
                .filter(|s| !s.trim().is_empty()),
            scopes: vec!["WRITE".into()],
            extra_auth_params: Vec::new(),
            pkce: true,
            client_auth: ClientAuth::Body,
            redirect_port: Some(self.settings.redirect_port),
            redirect: Redirect::Ip,
            wait: self.wait,
        })
    }

    fn cloud(&self) -> bool {
        self.settings.auth == JiraAuth::ApiToken
    }

    fn base(&self) -> Result<String, SendError> {
        check_url(&self.settings.site_url)
            .map_err(|e| invalid(tf("Jira address: {e}", &[("e", &e)])))?;
        Ok(self
            .settings
            .site_url
            .trim()
            .trim_end_matches('/')
            .to_string())
    }

    fn authorization(&self, ctx: &Ctx) -> Result<String, SendError> {
        if self.settings.auth == JiraAuth::Oauth {
            let token = oauth::access_token(&self.oauth_client(ctx)?, ctx)?;
            return Ok(format!("Bearer {token}"));
        }
        let token = ctx
            .secret("token")?
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                not_set_up(t(
                    "Jira has no API token yet: open Connections, paste it and press Save",
                ))
            })?;
        Ok(match self.settings.auth {
            JiraAuth::ApiToken => format!(
                "Basic {}",
                STANDARD.encode(format!("{}:{token}", self.settings.email.trim()))
            ),
            JiraAuth::Pat | JiraAuth::Oauth => format!("Bearer {token}"),
        })
    }

    fn request(&self, ctx: &Ctx, method: Method, path: &str) -> Result<Request, SendError> {
        let url = format!("{}{path}", self.base()?);
        Ok(Request::new(method, url)
            .header("Authorization", self.authorization(ctx)?)
            .header("Accept", "application/json")
            .timeout(ctx.timeout))
    }

    fn call(&self, ctx: &Ctx, req: Request, what: &str) -> Result<Response, SendError> {
        let resp = ctx.http.send(&req).map_err(|e| from_net(&e))?;
        if resp.is_success() {
            Ok(resp)
        } else {
            Err(from_response(&resp, what))
        }
    }

    fn get_json(&self, ctx: &Ctx, path: &str, what: &str) -> Result<Value, SendError> {
        let resp = self.call(ctx, self.request(ctx, Method::Get, path)?, what)?;
        resp.json().ok_or_else(|| {
            invalid(tf(
                "Jira answered {what} with something unreadable",
                &[("what", &t(what))],
            ))
        })
    }

    /// People found by what is typed: anyone, or those who can be assigned in `project`. Jira
    /// Cloud names them by account id, Server and Data Center by user name. With nothing typed,
    /// the first page (Server: everyone, by the `.` that matches all). "Me" comes first, as
    /// `@me`, which a share turns into the person signed in.
    fn people(
        &self,
        ctx: &Ctx,
        project: Option<&str>,
        typed: &str,
    ) -> Result<Vec<OptionItem>, SendError> {
        let cloud = self.cloud();
        let q = encode_component(if typed.is_empty() && !cloud {
            "."
        } else {
            typed
        });
        let by = if cloud { "query" } else { "username" };
        let path = match project {
            // Jira takes a range of users first and only then keeps those who can be assigned, so
            // on a large site a page of 50 can come back nearly empty: ask for the largest range it
            // allows (1000) and keep the first 50 found
            Some(p) => format!(
                "/rest/api/2/user/assignable/search?project={}&{by}={q}&maxResults=1000",
                encode_component(p)
            ),
            // nothing typed on a site of thousands: the first page of everyone helps nobody
            None if typed.is_empty() && cloud => {
                return Ok(vec![OptionItem::new(ME, t("Me"))]);
            }
            None => format!("/rest/api/2/user/search?{by}={q}&maxResults=50"),
        };
        let v = self.get_json(ctx, &path, msg!("search people"))?;
        let mut out = Vec::new();
        let me = t("Me");
        if typed.is_empty() || me.to_lowercase().starts_with(&typed.to_lowercase()) {
            out.push(OptionItem::new(ME, me));
        }
        for u in v.as_array().into_iter().flatten() {
            // apps and bots are listed by /users/search too: people only
            let person = u
                .get("accountType")
                .and_then(Value::as_str)
                .is_none_or(|t| t == "atlassian");
            if !person || u.get("active").and_then(Value::as_bool) == Some(false) {
                continue;
            }
            let id = u
                .get(if cloud { "accountId" } else { "name" })
                .and_then(Value::as_str);
            let Some(id) = id else { continue };
            let name = u.get("displayName").and_then(Value::as_str).unwrap_or(id);
            let label = match u.get("emailAddress").and_then(Value::as_str) {
                Some(mail) if !mail.is_empty() => format!("{name} ({mail})"),
                _ => name.to_string(),
            };
            out.push(OptionItem::new(id, label));
            if out.len() > 50 {
                break;
            }
        }
        Ok(out)
    }

    /// Teams found by what is typed, through the Team field's own search (the suggestions Jira
    /// gives when a query names the field): the value is the team's id, which the field takes.
    fn teams(&self, ctx: &Ctx, typed: &str) -> Result<Vec<OptionItem>, SendError> {
        let fields = self.get_json(ctx, "/rest/api/2/field", msg!("find the Team field"))?;
        let Some(clause) = team_clause(&fields) else {
            return Err(invalid(t("This Jira has no Team field")));
        };
        let ask = |words: &str| self.suggest(ctx, &clause, words);
        let found = ask(typed)?;
        // Jira matches the start of the name as typed: "web front" finds "Web front-end" but not
        // "Front-end (web)". When several words find nothing, the longest word is asked and the
        // teams that have every word are kept.
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        if !found.is_empty() || words.len() < 2 {
            return Ok(found);
        }
        let longest = words
            .iter()
            .max_by_key(|w| w.len())
            .cloned()
            .unwrap_or_default();
        Ok(ask(&longest)?
            .into_iter()
            .filter(|o| {
                let name = o.label.to_lowercase();
                words.iter().all(|w| name.contains(w.as_str()))
            })
            .collect())
    }

    /// The values Jira suggests for a field as something is typed (its search box's suggestions):
    /// labels, components, teams, a custom field's values, on Cloud and Data Center alike.
    fn suggest(&self, ctx: &Ctx, clause: &str, typed: &str) -> Result<Vec<OptionItem>, SendError> {
        let v = self.get_json(
            ctx,
            &format!(
                "/rest/api/2/jql/autocompletedata/suggestions?fieldName={}&fieldValue={}",
                encode_component(clause),
                encode_component(typed)
            ),
            msg!("search the values of a field"),
        )?;
        Ok(v.get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let id = r.get("value").and_then(Value::as_str)?.trim_matches('"');
                let label = r.get("displayName").and_then(Value::as_str).unwrap_or(id);
                Some(OptionItem::new(id, strip_tags(label)))
            })
            .collect())
    }

    /// The Team field by its own id, and a custom field that holds several words (a second labels
    /// field) as the list it is: read from Jira's own description of its fields, so any such field
    /// can be sent by its key without being set up first.
    fn fit_custom(&self, ctx: &Ctx, fields: &mut Map<String, Value>) -> Result<(), SendError> {
        if !fields
            .keys()
            .any(|k| k == "team" || k.starts_with("customfield_"))
        {
            return Ok(());
        }
        // without Jira's description a custom field is sent as before; only the Team field needs it
        let all = match self.get_json(ctx, "/rest/api/2/field", msg!("read Jira's fields")) {
            Ok(all) => all,
            Err(_) if !fields.contains_key("team") => return Ok(()),
            Err(e) => return Err(e),
        };
        if let Some(v) = fields.remove("team") {
            let clause =
                team_clause(&all).ok_or_else(|| invalid(t("This Jira has no Team field")))?;
            fields.insert(
                format!(
                    "customfield_{}",
                    clause.trim_start_matches("cf[").trim_end_matches(']')
                ),
                v,
            );
        }
        let cloud = self.cloud();
        for f in all.as_array().into_iter().flatten() {
            let Some(id) = f.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some(Value::String(text)) = fields.get(id) else {
                continue;
            };
            let kind = |p: &str| f.pointer(p).and_then(Value::as_str).unwrap_or("");
            let many = kind("/schema/type") == "array";
            let one = |v: &str| match kind(if many {
                "/schema/items"
            } else {
                "/schema/type"
            }) {
                "option" => json!({ "value": v }),
                "user" if cloud => json!({ "accountId": v }),
                "user" => json!({ "name": v }),
                "number" => v
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_or(json!(v), |n| json!(n)),
                // labels hold no spaces
                "string" if many => json!(v.split_whitespace().collect::<Vec<_>>().join("-")),
                _ => json!(v),
            };
            let shaped = if many {
                Value::Array(split_list(text).into_iter().map(one).collect())
            } else {
                one(text.trim())
            };
            fields.insert(id.to_string(), shaped);
        }
        Ok(())
    }

    /// The person signed in, as a field names them (Cloud: account id; Server: user name).
    fn me(&self, ctx: &Ctx) -> Result<String, SendError> {
        let me = self.get_json(ctx, "/rest/api/2/myself", msg!("check the sign-in"))?;
        me.get(if self.cloud() { "accountId" } else { "name" })
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| invalid(t("Jira did not say who you are")))
    }

    /// Update the issue `key` as the mapped fields say: read what is there when something is
    /// added below it, counted or filled only if empty, then one PUT.
    /// Make an issue of `fields` and say its key. A field the project's create screen does not
    /// show is refused, and the whole issue with it (a team-managed project often has no
    /// Environment or Priority): such fields are left out (named in `left_out`) and the issue is
    /// made; what the Environment held goes below the description, so nothing is lost.
    fn create(
        &self,
        ctx: &Ctx,
        mut fields: Map<String, Value>,
        left_out: &mut LeftOut,
    ) -> Result<String, SendError> {
        self.fit_custom(ctx, &mut fields)?;
        let says_me = ["assignee", "reporter"].iter().any(|k| {
            fields
                .get(*k)
                .and_then(Value::as_object)
                .is_some_and(|who| who.values().any(|v| v.as_str() == Some(ME)))
        });
        if says_me {
            put_me(&mut fields, &self.me(ctx)?);
        }
        let mut tries = 0;
        let resp = loop {
            let req = self
                .request(ctx, Method::Post, "/rest/api/2/issue")?
                .body(Body::json(&json!({ "fields": fields })));
            let resp = ctx.http.send(&req).map_err(|e| from_net(&e))?;
            if resp.is_success() {
                break resp;
            }
            tries += 1;
            // what the create screen does not show, and a value Jira refuses for a field the
            // ticket can be made without (a parent its plan does not allow, #153; a component
            // the project does not have, 0.9.3): left out, the person told which and why
            if resp.status != 400 || tries > 1 || !left_out.take(&resp, &mut fields) {
                return Err(from_response(&resp, msg!("create the issue")));
            }
        };
        resp.json()
            .and_then(|v| v.get("key").and_then(Value::as_str).map(String::from))
            .ok_or_else(|| invalid(t("Jira did not say which issue it created")))
    }

    /// The parent a new ticket goes under, made first (#140): the first issue type one level
    /// above the ticket's in its project (an epic for a story, a standard type for a sub-task),
    /// with the ticket's summary, assignee, team and components. What its screen does not take
    /// is left out, never in the way of the ticket.
    fn make_parent(
        &self,
        ctx: &Ctx,
        payload: &Payload,
        left_out: &mut LeftOut,
    ) -> Result<String, SendError> {
        const KEPT: [&str; 5] = ["project", "summary", "assignee", "team", "components"];
        let project = payload.value("project").unwrap_or_default();
        let kind = payload.value("issuetype").unwrap_or_default();
        let v = self.get_json(
            ctx,
            &format!("/rest/api/2/project/{}", encode_component(project)),
            msg!("list issue types"),
        )?;
        let above = parent_types(v.get("issueTypes").unwrap_or(&Value::Null), kind)
            .and_then(|ids| ids.split(',').next().map(|id| id.trim().to_string()))
            .ok_or_else(|| {
                invalid(t(
                    "This issue type has no level above it: pick an existing parent, or none",
                ))
            })?;
        // its name as typed under the choice (#146), else the ticket's summary; a line saying
        // what it was made with
        let summary = payload
            .value("summary")
            .unwrap_or(&payload.title)
            .to_string();
        let name = payload
            .value("parent")
            .and_then(new_parent_name)
            .filter(|n| !n.is_empty())
            .map_or_else(|| summary.clone(), str::to_string);
        let parent = Payload {
            title: payload.title.clone(),
            fields: payload
                .fields
                .iter()
                .filter(|f| KEPT.contains(&f.key.as_str()) && f.key != "summary")
                .cloned()
                .chain([
                    Field::choice("issuetype", &above, true),
                    Field::text("summary", &name),
                    Field::text(
                        "description",
                        &tf(
                            "Made with the ticket “{summary}”, from CargoFrame.",
                            &[("summary", &summary)],
                        ),
                    ),
                ])
                .collect(),
            ..Payload::default()
        };
        let fields = build_fields(&parent, self.cloud())?;
        self.create(ctx, fields, left_out)
    }

    fn update(
        &self,
        ctx: &Ctx,
        key: &str,
        payload: &Payload,
        left_out: &mut LeftOut,
    ) -> Result<(), SendError> {
        let mut wanted: Vec<String> = payload
            .fields
            .iter()
            .filter(|f| {
                matches!(
                    f.update,
                    Some(Update::Append | Update::AppendLine | Update::Increment | Update::IfEmpty)
                )
            })
            .map(|f| f.key.clone())
            .collect();
        // the Team field is read by its own id, and known as `team` here
        let team = match wanted.iter().position(|k| k == "team") {
            Some(i) => {
                let all = self.get_json(ctx, "/rest/api/2/field", msg!("read Jira's fields"))?;
                let id = team_clause(&all).map(|c| {
                    format!(
                        "customfield_{}",
                        c.trim_start_matches("cf[").trim_end_matches(']')
                    )
                });
                if let Some(id) = &id {
                    wanted[i] = id.clone();
                }
                id
            }
            None => None,
        };
        let mut now = if wanted.is_empty() {
            Map::new()
        } else {
            let req = self.request(
                ctx,
                Method::Get,
                &format!(
                    "/rest/api/2/issue/{}?fields={}",
                    encode_component(key),
                    encode_component(&wanted.join(","))
                ),
            )?;
            let resp = self.call(ctx, req, &tf("read {key}", &[("key", &key)]))?;
            resp.json()
                .and_then(|v| v.get("fields").and_then(Value::as_object).cloned())
                .unwrap_or_default()
        };
        if let Some(v) = team.and_then(|id| now.get(&id).cloned()) {
            now.insert("team".into(), v);
        }
        let (mut set, ops) = build_update(payload, self.cloud(), &now)?;
        self.fit_custom(ctx, &mut set)?;
        if names_me(payload) {
            put_me(&mut set, &self.me(ctx)?);
        }
        if set.is_empty() && ops.is_empty() {
            return Ok(());
        }
        let mut body = Map::new();
        if !set.is_empty() {
            body.insert("fields".into(), Value::Object(set));
        }
        if !ops.is_empty() {
            body.insert("update".into(), Value::Object(ops));
        }
        // a value Jira refuses for a field the issue can do without (a component the project
        // does not have) is left out and the rest sent, as for a new issue (0.9.3)
        for tries in 1.. {
            let req = self
                .request(
                    ctx,
                    Method::Put,
                    &format!("/rest/api/2/issue/{}", encode_component(key)),
                )?
                .body(Body::json(&Value::Object(body.clone())));
            let resp = ctx.http.send(&req).map_err(|e| from_net(&e))?;
            if resp.is_success() {
                break;
            }
            let mut set = body
                .get("fields")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut ops = body
                .get("update")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let (before, also) = (left_out.refused.len(), left_out.fields.len());
            let took = left_out.take(&resp, &mut set);
            // a refusal of an `update` operation (a label added) is taken out the same way
            let took_op = left_out.take(&resp, &mut ops);
            if resp.status != 400 || tries > 1 || !(took || took_op) {
                left_out.refused.truncate(before);
                left_out.fields.truncate(also);
                return Err(from_response(&resp, &tf("update {key}", &[("key", &key)])));
            }
            body.insert("fields".into(), Value::Object(set));
            body.insert("update".into(), Value::Object(ops));
            body.retain(|_, v| v.as_object().is_none_or(|o| !o.is_empty()));
            if body.is_empty() {
                break;
            }
        }
        Ok(())
    }

    /// The issues a JQL search finds, as `KEY  summary` (25 at most), in `group` when given.
    fn find_issues(
        &self,
        ctx: &Ctx,
        jql: &str,
        group: Option<&str>,
    ) -> Result<Vec<OptionItem>, SendError> {
        let jql = encode_component(jql);
        // Jira Cloud replaced /search with /search/jql
        let search = if self.cloud() { "search/jql" } else { "search" };
        let path = format!("/rest/api/2/{search}?jql={jql}&fields=summary&maxResults=25");
        let v = self.get_json(ctx, &path, msg!("list recent issues"))?;
        Ok(v["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| {
                let key = i["key"].as_str()?;
                let summary = i["fields"]["summary"].as_str().unwrap_or("");
                let mut item = OptionItem::new(key, format!("{key}  {summary}"));
                item.group = group.map(str::to_string);
                Some(item)
            })
            .collect())
    }

    /// The payload with its files renamed where the issue already has an attachment of that
    /// name: Jira shows `!name!` as the first attachment so named, so a second `screenshot.png`
    /// showed the old picture in the text (#135). `None` when no name is taken. The names chosen
    /// are kept in the share's progress, so a retry writes and attaches the same ones.
    fn fresh_names(
        &self,
        ctx: &Ctx,
        key: &str,
        payload: &Payload,
    ) -> Result<Option<Payload>, SendError> {
        if payload.image.is_none() && payload.still.is_none() && payload.files_zip.is_none() {
            return Ok(None);
        }
        let chosen = match ctx.progress.get("jira.names") {
            Some(kept) => serde_json::from_str::<Vec<String>>(&kept).unwrap_or_default(),
            None => {
                let path = format!(
                    "/rest/api/2/issue/{}?fields=attachment",
                    encode_component(key)
                );
                let issue = self.get_json(ctx, &path, &tf("read {key}", &[("key", &key)]))?;
                let mut taken: HashSet<String> = issue["fields"]["attachment"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a["filename"].as_str().map(str::to_lowercase))
                    .collect();
                let chosen: Vec<String> = [&payload.image, &payload.still, &payload.files_zip]
                    .into_iter()
                    .map(|a| {
                        let name = a.as_ref().map_or("", |a| a.name.as_str());
                        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
                        let fresh = (1..)
                            .map(|n| match n {
                                1 => name.to_string(),
                                n if ext.is_empty() => format!("{stem}-{n}"),
                                n => format!("{stem}-{n}.{ext}"),
                            })
                            .find(|c| name.is_empty() || !taken.contains(&c.to_lowercase()))
                            .unwrap_or_default();
                        taken.insert(fresh.to_lowercase());
                        fresh
                    })
                    .collect();
                ctx.progress.set("jira.names", &json!(chosen).to_string());
                chosen
            }
        };
        let same = [&payload.image, &payload.still, &payload.files_zip]
            .iter()
            .zip(&chosen)
            .all(|(a, c)| a.as_ref().is_none_or(|a| a.name == *c));
        if same {
            return Ok(None);
        }
        let mut renamed = payload.clone();
        for (a, c) in [
            &mut renamed.image,
            &mut renamed.still,
            &mut renamed.files_zip,
        ]
        .into_iter()
        .zip(chosen)
        {
            if let Some(a) = a.as_mut().filter(|_| !c.is_empty()) {
                a.name = c;
            }
        }
        Ok(Some(renamed))
    }

    fn attach(
        &self,
        ctx: &Ctx,
        key: &str,
        name: &str,
        mime: &str,
        data: &[u8],
    ) -> Result<(), SendError> {
        let req = self
            .request(
                ctx,
                Method::Post,
                &format!("/rest/api/2/issue/{}/attachments", encode_component(key)),
            )?
            .header("X-Atlassian-Token", "no-check")
            .body(Body::multipart(Multipart::form_data().file(
                "file",
                name,
                mime,
                data.to_vec(),
            )));
        self.call(
            ctx,
            req,
            &tf("attach {name} to {key}", &[("name", &name), ("key", &key)]),
        )
        .map(|_| ())
    }
}

// ----- fields -----

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn id_or_name(v: &str) -> Value {
    if is_digits(v) {
        json!({ "id": v })
    } else {
        json!({ "name": v })
    }
}

fn split_list(v: &str) -> Vec<&str> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The screenshot and the recording shown where the text puts them: they are attached to the
/// issue under these names, and Jira shows an attachment named in the text in its place, across
/// the width of the text and as tall as its own shape (`width=100%`; a name alone, or
/// `thumbnail`, is a 200 × 183 box on Cloud). Data Center's tables end a cell at the `|`, so a
/// file in one is shown there at its own size.
fn with_media(text: &str, payload: &Payload, cloud: bool) -> String {
    let embed = |a: Option<&crate::payload::Attachment>, in_table: bool| match a {
        Some(a) if in_table && !cloud => format!("!{}!", a.name),
        Some(a) => format!("!{}|width=100%!", a.name),
        None => String::new(),
    };
    text.split('\n')
        .map(|line| {
            let t = line.trim_start().starts_with('|');
            crate::payload::place_media(
                line,
                &embed(payload.screenshot(), t),
                &embed(payload.recording(), t),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The value of a person field that means the person signed in.
pub const ME: &str = "@me";

/// Does a person field of the share say "Me"?
fn names_me(payload: &Payload) -> bool {
    payload
        .fields
        .iter()
        .any(|f| f.value.trim() == ME && matches!(f.key.as_str(), "assignee" | "reporter"))
}

/// Put the person signed in where a person field said "Me" (`{"accountId": "@me"}`).
fn put_me(fields: &mut Map<String, Value>, me: &str) {
    for key in ["assignee", "reporter"] {
        if let Some(Value::Object(who)) = fields.get_mut(key) {
            for v in who.values_mut() {
                if v.as_str() == Some(ME) {
                    *v = Value::String(me.to_string());
                }
            }
        }
    }
}

/// Jira's suggestions mark the matched part in bold: the text alone.
fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
}

/// A summary must be one line of at most 255 characters.
fn clean_summary(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 255 {
        format!("{}…", one.chars().take(254).collect::<String>())
    } else {
        one
    }
}

/// How one field's value is shaped for Jira's API.
fn shape(f: &Field, cloud: bool) -> Result<Value, String> {
    let v = f.value.trim();
    Ok(match f.key.as_str() {
        "project" => {
            if is_digits(v) {
                json!({ "id": v })
            } else {
                json!({ "key": v })
            }
        }
        "issuetype" | "priority" => id_or_name(v),
        "summary" => Value::String(clean_summary(v)),
        // the description is Jira's wiki markup: the text's bold, italic, code, quotes and lists
        // are written that way (see `richtext`)
        "description" => Value::String(render(&f.value, Style::Jira)),
        "environment" | "duedate" => Value::String(f.value.trim_end().to_string()),
        "labels" => Value::Array(
            split_list(v)
                .into_iter()
                // Jira labels cannot contain spaces
                .map(|l| Value::String(l.split_whitespace().collect::<Vec<_>>().join("-")))
                .collect(),
        ),
        "components" | "fixVersions" | "versions" => {
            Value::Array(split_list(v).into_iter().map(id_or_name).collect())
        }
        "assignee" | "reporter" => {
            if cloud {
                json!({ "accountId": v })
            } else {
                json!({ "name": v })
            }
        }
        "parent" => json!({ "key": v }),
        // the Team field takes the team's id as it is (#121)
        "team" => Value::String(v.to_string()),
        _ => match f.kind {
            FieldKind::Text => Value::String(f.value.trim_end().to_string()),
            FieldKind::Number => {
                let n: f64 = v.replace(',', ".").parse().map_err(|_| {
                    tf(
                        "\"{v}\" is not a number (field {field})",
                        &[("v", &v), ("field", &f.key)],
                    )
                })?;
                serde_json::Number::from_f64(n)
                    .map(Value::Number)
                    .ok_or_else(|| {
                        tf(
                            "\"{v}\" is not a number (field {key})",
                            &[("v", &v), ("key", &f.key)],
                        )
                    })?
            }
            FieldKind::Flag => Value::Bool(matches!(
                v.to_lowercase().as_str(),
                "true" | "yes" | "1" | "on"
            )),
            FieldKind::Choice => {
                if f.from_list {
                    json!({ "id": v })
                } else {
                    json!({ "value": v })
                }
            }
            FieldKind::MultiChoice => Value::Array(
                split_list(v)
                    .into_iter()
                    .map(|o| {
                        if f.from_list {
                            json!({ "id": o })
                        } else {
                            json!({ "value": o })
                        }
                    })
                    .collect(),
            ),
        },
    })
}

/// The `fields` object for creating an issue.
pub fn build_fields(payload: &Payload, cloud: bool) -> Result<Map<String, Value>, SendError> {
    let mut out = Map::new();
    for f in &payload.fields {
        if f.key == "issue" || f.key == "comment" || f.value.trim().is_empty() {
            continue;
        }
        let v = shape(f, cloud).map_err(invalid)?;
        out.insert(f.key.clone(), v);
    }
    if !out.contains_key("project") || !out.contains_key("issuetype") {
        return Err(invalid(t("Jira needs a project and an issue type: map them to the fields \"project\" and \"issuetype\" on the sharing button")));
    }
    if !out.contains_key("summary") {
        let title = if payload.title.trim().is_empty() {
            t("CargoFrame capture")
        } else {
            payload.title.trim()
        };
        out.insert("summary".into(), Value::String(clean_summary(title)));
    }
    if !out.contains_key("description") {
        if let Some(p) = payload.prompt.as_deref().filter(|p| !p.trim().is_empty()) {
            out.insert("description".into(), Value::String(render(p, Style::Jira)));
        }
    }
    if let Some(Value::String(d)) = out.get_mut("description") {
        *d = with_media(d, payload, cloud);
    }
    Ok(out)
}

/// Nothing in a field of an issue: null, an empty text or list.
fn blank(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// The fields a list of values is: an update adds to them.
const LISTS: [&str; 4] = ["labels", "components", "fixVersions", "versions"];

/// Jira's fields (or update operations), by key.
type Fields = Map<String, Value>;

/// What an update of an existing issue sends (`fields` set, `update` operations), from the
/// mapped fields and the issue as it is (`now`, its fields, for what is added below or counted).
pub fn build_update(
    payload: &Payload,
    cloud: bool,
    now: &Map<String, Value>,
) -> Result<(Fields, Fields), SendError> {
    let mut set = Map::new();
    let mut ops = Map::new();
    for f in &payload.fields {
        if matches!(
            f.key.as_str(),
            "issue" | "comment" | "project" | "issuetype"
        ) {
            continue;
        }
        let how = f.update.unwrap_or(Update::Replace);
        if how == Update::Skip || (f.value.trim().is_empty() && how != Update::Increment) {
            continue;
        }
        // filled only when the issue has nothing there (#126)
        if how == Update::IfEmpty && now.get(&f.key).is_some_and(|v| !blank(v)) {
            continue;
        }
        match how {
            Update::Add if LISTS.contains(&f.key.as_str()) => {
                let Value::Array(items) = shape(f, cloud).map_err(invalid)? else {
                    continue;
                };
                let adds: Vec<Value> = items.into_iter().map(|i| json!({ "add": i })).collect();
                ops.insert(f.key.clone(), Value::Array(adds));
            }
            Update::Append | Update::AppendLine => {
                let text = if how == Update::AppendLine {
                    first_line(&f.value).to_string()
                } else {
                    f.value.clone()
                };
                let mut added = render(&text, Style::Jira);
                if f.key == "description" {
                    added = with_media(&added, payload, cloud);
                }
                let before = now
                    .get(&f.key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_end();
                let joined = if before.is_empty() {
                    added
                } else if f.key == "summary" {
                    clean_summary(&format!("{before} {added}"))
                } else {
                    format!("{before}\n\n{added}")
                };
                set.insert(f.key.clone(), Value::String(joined));
            }
            Update::Increment => {
                let step: f64 = f.value.trim().replace(',', ".").parse().unwrap_or(1.0);
                let before = now.get(&f.key).and_then(Value::as_f64).unwrap_or(0.0);
                set.insert(f.key.clone(), json!(before + step));
            }
            _ => {
                let mut v = shape(f, cloud).map_err(invalid)?;
                if f.key == "description" {
                    if let Value::String(d) = &mut v {
                        *d = with_media(d, payload, cloud);
                    }
                }
                set.insert(f.key.clone(), v);
            }
        }
    }
    Ok((set, ops))
}

/// The fields Jira's create screen requires and fills in no other way (no default value), from
/// the answer of `createmeta/{project}/issuetypes/{type}`: Jira Cloud lists them under
/// `fields`, Server and Data Center under `values`. The project and the issue type are what was
/// asked about, so they are never missing; nor is the reporter, which Jira sets to the person
/// signed in when it is left out (Jira Cloud marks it required, and not every Jira says it has a
/// default).
pub fn required_fields(v: &Value) -> Vec<OptionItem> {
    let list = v
        .get("fields")
        .or_else(|| v.get("values"))
        .and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter(|f| f.get("required").and_then(Value::as_bool) == Some(true))
        .filter(|f| f.get("hasDefaultValue").and_then(Value::as_bool) != Some(true))
        .filter_map(|f| {
            let id = f
                .get("fieldId")
                .or_else(|| f.get("key"))
                .and_then(Value::as_str)?;
            if matches!(id, "project" | "issuetype" | "reporter") {
                return None;
            }
            let name = f.get("name").and_then(Value::as_str).unwrap_or(id);
            Some(OptionItem::new(id, name))
        })
        .collect()
}

/// What a create or an update left out to go through: fields the create screen does not show,
/// and values Jira refused for fields the issue can do without, each with Jira's reason.
#[derive(Default)]
struct LeftOut {
    fields: Vec<String>,
    refused: Vec<(String, String)>,
}

/// The fields an issue cannot go without: a refusal of one of them fails the share.
const NEEDED: [&str; 4] = ["project", "issuetype", "summary", "description"];

impl LeftOut {
    /// Takes out of `fields` what Jira's 400 answer refuses and the issue can do without (its
    /// `errors`, by field: `parentId` is the parent), noting each. False when nothing could be
    /// taken out, so trying again would change nothing.
    fn take(&mut self, resp: &Response, fields: &mut Map<String, Value>) -> bool {
        let Some(v) = resp.json() else { return false };
        let Some(errors) = v.get("errors").and_then(Value::as_object) else {
            return false;
        };
        let mut took = false;
        for (k, why) in errors {
            let key = if k == "parentId" {
                "parent"
            } else {
                k.as_str()
            };
            let why = why.as_str().unwrap_or_default();
            if NEEDED.contains(&key) {
                continue;
            }
            let Some(v) = fields.remove(key) else {
                continue;
            };
            took = true;
            let noted =
                self.fields.iter().any(|f| f == key) || self.refused.iter().any(|(f, _)| f == key);
            if why.contains("screen") {
                if key == "environment" {
                    fold_into_description(fields, &v);
                }
                if !noted {
                    self.fields.push(key.to_string());
                }
            } else if !noted {
                self.refused.push((key.to_string(), why.trim().to_string()));
            }
        }
        took
    }
}

/// The Environment's text below the description, for a project that has no Environment field.
fn fold_into_description(fields: &mut Map<String, Value>, env: &Value) {
    let Some(env) = env.as_str().filter(|e| !e.trim().is_empty()) else {
        return;
    };
    let now = fields
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let joined = if now.trim().is_empty() {
        env.to_string()
    } else {
        format!("{now}\n\n{env}")
    };
    fields.insert("description".into(), Value::String(joined));
}

/// The JQL name of the Team field. Atlassian's own Team field is chosen by its exact type: a site
/// can hold other fields whose type says "team" (Tempo's, a plugin's), and the first of those is
/// not the one issues are assigned to.
fn team_clause(fields: &Value) -> Option<String> {
    const OWN: [&str; 2] = [
        "com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team",
        "com.atlassian.teams:rm-teams-custom-field-team",
    ];
    let clause = |f: &Value| {
        f.get("clauseNames")
            .and_then(Value::as_array)?
            .iter()
            .filter_map(Value::as_str)
            .find(|c| c.starts_with("cf["))
            .map(str::to_string)
    };
    let custom = |f: &&Value| {
        f.pointer("/schema/custom")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let all: Vec<&Value> = fields.as_array().into_iter().flatten().collect();
    all.iter()
        .filter(|f| OWN.contains(&custom(f).as_str()))
        .find_map(|f| clause(f))
        .or_else(|| {
            all.iter()
                .filter(|f| custom(f).to_lowercase().contains("team"))
                .find_map(|f| clause(f))
        })
}

/// Words typed in a search, safe inside a JQL string: Lucene's signs become spaces.
fn jql_words(typed: &str) -> String {
    typed
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '_' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The JQL of the open tickets that have what a new one would (`@labels=crash,gpu;components=10`):
/// each field picked must match, a list field by any of its values. `None` when nothing is picked.
fn similar_jql(project: Option<&str>, filters: &str) -> Option<String> {
    let quote = |v: &str| format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    let mut clauses = Vec::new();
    for part in filters.split(';') {
        let Some((field, values)) = part.split_once('=') else {
            continue;
        };
        let values: Vec<String> = values
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .take(20)
            .map(quote)
            .collect();
        if values.is_empty() {
            continue;
        }
        let name = match field.trim() {
            "issuetype" => "issuetype",
            "labels" => "labels",
            "components" => "component",
            "fixVersions" => "fixVersion",
            "versions" => "affectedVersion",
            _ => continue,
        };
        clauses.push(format!("{name} in ({})", values.join(", ")));
    }
    if clauses.is_empty() {
        return None;
    }
    if let Some(p) = project {
        clauses.insert(0, format!("project = \"{p}\""));
    }
    clauses.push("statusCategory != Done".into());
    Some(format!("{} ORDER BY updated DESC", clauses.join(" AND ")))
}

/// The JQL that lists the issues offered to update: the project's, when one is chosen (#87's
/// report: issues of other projects are of no use there). Nothing typed: the ones you reported,
/// are assigned or looked at lately. A key (`OOP-12`, or `12` in a project) finds that issue;
/// words find the summaries that have them.
fn issues_jql(project: Option<&str>, typed: &str) -> String {
    let mut clauses = Vec::new();
    if let Some(p) = project {
        clauses.push(format!("project = \"{p}\""));
    }
    clauses.push(typed_issue(project, typed).unwrap_or_else(|| {
        "(reporter = currentUser() OR assignee = currentUser() OR issue in issueHistory())".into()
    }));
    format!("{} ORDER BY updated DESC", clauses.join(" AND "))
}

/// The JQL clause for what is typed to find an issue: a key (`OOP-12`, or `12` in a project), or
/// words of its summary. `None` when nothing usable is typed.
fn typed_issue(project: Option<&str>, typed: &str) -> Option<String> {
    let typed = typed.trim();
    let key = typed.to_ascii_uppercase();
    if issue_key_ok(&key) {
        Some(format!("key = \"{key}\""))
    } else if let (Some(p), true) = (project, is_digits(typed)) {
        Some(format!("key = \"{p}-{typed}\""))
    } else if !jql_words(typed).is_empty() {
        Some(format!("summary ~ \"{}*\"", jql_words(typed)))
    } else {
        None
    }
}

/// The ids of the issue types one level above `kind` in a project's types, joined for JQL:
/// Cloud says each type's `hierarchyLevel` (sub-task -1, story or task 0, epic 1, above that
/// the levels a plan adds); Data Center only which are sub-tasks, whose parents are the others.
/// `None` when nothing in the project can be its parent.
fn parent_types(types: &Value, kind: &str) -> Option<String> {
    let types = types.as_array()?;
    let level = |t: &Value| {
        t["hierarchyLevel"]
            .as_i64()
            .unwrap_or(if t["subtask"].as_bool() == Some(true) {
                -1
            } else {
                0
            })
    };
    let own = level(types.iter().find(|t| t["id"].as_str() == Some(kind))?);
    let ids: Vec<&str> = types
        .iter()
        .filter(|t| t["hierarchyLevel"].is_i64() || own < 0)
        .filter(|t| level(t) == own + 1)
        .filter_map(|t| t["id"].as_str())
        .collect();
    (!ids.is_empty()).then(|| ids.join(", "))
}

fn issue_key_ok(k: &str) -> bool {
    // PROJ-123: letters/digits/underscore, a dash, digits
    let Some((p, n)) = k.rsplit_once('-') else {
        return false;
    };
    !p.is_empty() && is_digits(n) && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Issue types (or priorities) as choices, sub-tasks too, their parent picked from `parents`
/// (#136). The same name can be listed twice on a site (a team-managed project's own "Story"):
/// each keeps its id.
fn issue_types(v: &Value) -> Vec<OptionItem> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    Some(OptionItem::new(
                        t.get("id")?.as_str()?,
                        t.get("name")?.as_str()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Connector for JiraConnector {
    fn describe(&self) -> Describe {
        let f = FieldSpec::new;
        let l = |id: &str, label: &str, param: Option<&'static str>| ListSpec {
            param,
            ..ListSpec::new(id, label)
        };
        // too long to list whole: Jira searches them for what is typed
        let searched = |id: &str, label: &str, param| l(id, label, param).searched();
        Describe {
            fields: vec![
                // an issue picked to update needs neither
                f("project", msg!("Project"), msg!("A project key such as PROJ"), Some("projects")).required(Some("issue")),
                f("issuetype", msg!("Issue type"), msg!("Bug, Task, Story..."), Some("issue_types")).required(Some("issue")),
                f("summary", msg!("Summary"), msg!("One line. Defaults to the window title"), None),
                f("description", msg!("Description"), msg!("Defaults to the prompt text"), None),
                f("priority", msg!("Priority"), "", Some("priorities")),
                f("labels", msg!("Labels"), msg!("Separate several with commas"), Some("labels")),
                f("assignee", msg!("Assignee"), msg!("Me, or anyone found by name"), Some("users")),
                f("team", msg!("Team"), msg!("A team, found by name"), Some("teams")),
                f("components", msg!("Components"), msg!("Separate several with commas"), Some("components")),
                f("fixVersions", msg!("Fix versions"), msg!("Separate several with commas"), Some("versions")),
                f("versions", msg!("Affects versions"), msg!("Separate several with commas"), Some("versions")),
                f("duedate", msg!("Due date"), msg!("YYYY-MM-DD"), None),
                f("environment", msg!("Environment"), "", None),
                f("parent", msg!("Parent issue"), msg!("The issue it goes under: an epic, or a story for a sub-task"), Some("parents")),
                f(
                    "issue",
                    msg!("Update an existing issue"),
                    msg!("An issue key: updates that issue (each field as its mapping says) and attaches the files, instead of creating one. Empty: a new issue"),
                    Some("recent_issues"),
                ),
                f(
                    "comment",
                    msg!("Comment"),
                    msg!("Added as a comment, on the new issue or on the one updated"),
                    None,
                ),
            ],
            lists: vec![
                // one dropdown can hold the whole path: the project, its issue type, the parent (#136)
                l("projects", msg!("Projects"), None).going_on(InsideSpec {
                    list: "issue_types",
                    field: "issuetype",
                    label: msg!("Issue type"),
                }),
                // a project's own issue types once it is chosen (#82); every type without one
                l("issue_types", msg!("Issue types"), Some(msg!("project key")))
                    .after(&["project"])
                    .param_from("projects")
                    .going_on(InsideSpec {
                        list: "parents",
                        field: "parent",
                        label: msg!("Parent issue"),
                    }),
                // empty: the project's default
                l("priorities", msg!("Priorities"), None).or_none(msg!("Default priority")),
                searched("labels", msg!("Labels"), None),
                // any field's values, as Jira suggests them: a custom labels field
                searched("suggestions", msg!("Values of a Jira field"), Some(msg!("field")))
                    .param_from("fields"),
                l("fields", msg!("Jira fields"), None).helper(),
                // a project's issues once it is chosen: yours first, any found by key or words
                searched(
                    "recent_issues",
                    msg!("Issues"),
                    Some(msg!("project key")),
                )
                .after(&["project"])
                .param_from("projects")
                // the open tickets with what the new one would have are listed first: likely the same
                .filtered_by(&["issuetype", "labels", "components", "fixVersions", "versions"])
                // empty: a new ticket
                .or_none(msg!("New ticket")),
                // the level above the issue type picked (#136): a new one made with the ticket, then
                // yours, your team's and the project's open ones; or only yours, as the layout says
                // (#140). Empty: no parent; a key can be typed.
                searched(
                    "parents",
                    msg!("Parent issues"),
                    Some(msg!("project key")),
                )
                .after(&["project", "issuetype"])
                .param_from("projects")
                .filtered_by(&["team"])
                .or_none(msg!("No parent"))
                .free()
                .scoped(&[("mine", msg!("Only the ones assigned to you"))]),
                searched("users", msg!("People"), None),
                searched(
                    "assignable_users",
                    msg!("People who can be assigned"),
                    Some(msg!("project key")),
                )
                .after(&["project"])
                .param_from("projects"),
                searched("teams", msg!("Teams"), None).or_none(msg!("No team")),
                // what the issue type's screen takes comes after it is chosen
                searched("components", msg!("Components"), Some(msg!("project key")))
                    .after(&["project", "issuetype"])
                    .param_from("projects"),
                l("versions", msg!("Versions"), Some(msg!("project key")))
                    .after(&["project", "issuetype"])
                    .param_from("projects"),
            ],
            summary: msg!("Creates an issue, or updates the one picked, and attaches the screenshot (and a zip of the ticked files); a comment can go with either. Custom fields use their key, such as customfield_10042.").into(),
        }
    }

    fn status(&self, ctx: &Ctx) -> Status {
        if self.settings.auth == JiraAuth::Oauth {
            return if oauth::is_signed_in(ctx) {
                Status::Connected
            } else {
                Status::Disconnected
            };
        }
        match ctx.secret("token") {
            Ok(Some(t)) if !t.is_empty() => Status::Connected,
            _ => Status::Disconnected,
        }
    }

    /// A token is tested; OAuth signs in in the browser first.
    fn connect(&self, ctx: &Ctx) -> Result<String, SendError> {
        if self.settings.auth == JiraAuth::Oauth {
            oauth::authorize(&self.oauth_client(ctx)?, ctx)?;
        }
        self.test(ctx)
    }

    fn disconnect(&self, ctx: &Ctx) {
        if let Ok(client) = self.oauth_client(ctx) {
            oauth::sign_out(&client, ctx);
        }
        crate::secrets::delete_all(ctx.secrets, ctx.connection_id, &["token", "oauth"]);
    }

    fn test(&self, ctx: &Ctx) -> Result<String, SendError> {
        let me = self.get_json(ctx, "/rest/api/2/myself", msg!("check the sign-in"))?;
        let who = ["displayName", "emailAddress", "name"]
            .iter()
            .find_map(|k| me.get(k).and_then(Value::as_str))
            .unwrap_or(t("your account"));
        let host = check_url(&self.settings.site_url).unwrap_or_default();
        Ok(tf(
            "Signed in to {host} as {who}",
            &[("host", &host), ("who", &who)],
        ))
    }

    fn options(&self, ctx: &Ctx, list: &str) -> Result<Vec<OptionItem>, SendError> {
        // a searched list carries what is typed after `?`
        let (list, typed) = match list.split_once('?') {
            Some((l, q)) => (l, q.trim()),
            None => (list, ""),
        };
        let (name, param) = match list.split_once(':') {
            Some((n, p)) => (n, Some(p.trim())),
            None => (list, None),
        };
        // a list after several choices is given them all, in order: `components:OOP/10001`
        let (param, also) = match param.and_then(|p| p.split_once('/')) {
            Some((p, rest)) => (Some(p), Some(rest)),
            None => (param, None),
        };
        let need_project = || {
            let key = param.filter(|p| !p.is_empty()).ok_or_else(|| {
                invalid(tf(
                    "The list \"{name}\" needs a project key, like {name}:PROJ",
                    &[("name", &name)],
                ))
            })?;
            if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                Ok(key.to_string())
            } else {
                Err(invalid(tf(
                    "\"{key}\" is not a project key (letters, digits and _ only)",
                    &[("key", &key)],
                )))
            }
        };
        let strings = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(String::from);
        match name {
            "projects" => {
                // Cloud gives them a page at a time: every page, up to a thousand projects
                let mut all = Vec::new();
                let first = loop {
                    let page = self.get_json(
                        ctx,
                        &format!(
                            "/rest/api/2/project/search?maxResults=100&orderBy=name&startAt={}",
                            all.len()
                        ),
                        msg!("list projects"),
                    );
                    let Ok(page) = page else { break page };
                    let values = page
                        .get("values")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let done = values.is_empty()
                        || page.get("isLast").and_then(Value::as_bool) != Some(false);
                    all.extend(values);
                    if done || all.len() >= 1000 {
                        break Ok(Value::Array(std::mem::take(&mut all)));
                    }
                };
                let v = match first {
                    Ok(v) => v,
                    // Server and Data Center have no search endpoint
                    Err(e) if matches!(e.kind, FailureKind::Rejected(404)) => {
                        self.get_json(ctx, "/rest/api/2/project", msg!("list projects"))?
                    }
                    Err(e) => return Err(e),
                };
                Ok(v.as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| {
                                let key = strings(p, "key")?;
                                let label = strings(p, "name")
                                    .map(|n| format!("{n} ({key})"))
                                    .unwrap_or_else(|| key.clone());
                                Some(OptionItem::new(key, label))
                            })
                            .collect()
                    })
                    .unwrap_or_default())
            }
            // a project's issue types: in the project itself, on Cloud and on Server alike
            "issue_types" if param.is_some_and(|p| !p.is_empty()) => {
                let v = self.get_json(
                    ctx,
                    &format!("/rest/api/2/project/{}", need_project()?),
                    msg!("list issue types"),
                )?;
                Ok(issue_types(v.get("issueTypes").unwrap_or(&Value::Null)))
            }
            "issue_types" | "priorities" => {
                let path = if name == "issue_types" {
                    "/rest/api/2/issuetype"
                } else {
                    "/rest/api/2/priority"
                };
                let v = self.get_json(
                    ctx,
                    path,
                    &tf("list {list}", &[("list", &name.replace('_', " "))]),
                )?;
                Ok(issue_types(&v))
            }
            // a site has thousands: what is typed is searched; nothing typed, the first ones
            // (Cloud's label list, else what Jira suggests: Data Center has no label list)
            "labels" if typed.is_empty() => {
                match self.get_json(
                    ctx,
                    "/rest/api/2/label?maxResults=1000",
                    msg!("list labels"),
                ) {
                    Ok(v) => Ok(v
                        .get("values")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(|l| OptionItem::new(l, l))
                        .collect()),
                    Err(e) if matches!(e.kind, FailureKind::Rejected(404)) => {
                        self.suggest(ctx, "labels", "")
                    }
                    Err(e) => Err(e),
                }
            }
            "labels" => self.suggest(ctx, "labels", typed),
            // the site's own fields, by name: what a `suggestions:` list is read for (#115, #116)
            "fields" => {
                let v = self.get_json(ctx, "/rest/api/2/field", msg!("read Jira's fields"))?;
                let mut out: Vec<OptionItem> = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|f| f.get("custom").and_then(Value::as_bool) == Some(true))
                    .filter_map(|f| Some(OptionItem::new(strings(f, "id")?, strings(f, "name")?)))
                    .collect();
                out.sort_by_key(|o| o.label.to_lowercase());
                Ok(out)
            }
            // any field's values: `suggestions:customfield_10050` (or a name Jira searches by)
            "suggestions" => {
                let field = param
                    .filter(|p| !p.is_empty())
                    .ok_or_else(|| invalid(t("Choose the Jira field whose values are listed")))?;
                let clause = match field.strip_prefix("customfield_") {
                    Some(n) if is_digits(n) => format!("cf[{n}]"),
                    _ => field.to_string(),
                };
                self.suggest(ctx, &clause, typed)
            }
            // a project's components, by name; before a project is known, any of the site's
            "components" if param.is_none_or(str::is_empty) => {
                self.suggest(ctx, "component", typed)
            }
            "components" => {
                let v = self.get_json(
                    ctx,
                    &format!("/rest/api/2/project/{}/components", need_project()?),
                    msg!("list components"),
                )?;
                let typed = typed.to_lowercase();
                Ok(v.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| Some(OptionItem::new(strings(c, "id")?, strings(c, "name")?)))
                    .filter(|o| o.label.to_lowercase().contains(&typed))
                    .collect())
            }
            "versions" => {
                let v = self.get_json(
                    ctx,
                    &format!("/rest/api/2/project/{}/versions", need_project()?),
                    msg!("list versions"),
                )?;
                Ok(v.as_array()
                    .map(|a| {
                        a.iter()
                            .filter(|c| c.get("archived").and_then(Value::as_bool) != Some(true))
                            .filter_map(|c| {
                                Some(OptionItem::new(strings(c, "id")?, strings(c, "name")?))
                            })
                            .collect()
                    })
                    .unwrap_or_default())
            }
            "users" | "assignable_users" => {
                let project = param
                    .filter(|p| !p.is_empty())
                    .map(|_| need_project())
                    .transpose()?;
                self.people(ctx, project.as_deref(), typed)
            }
            "teams" => self.teams(ctx, typed),
            // what Jira needs to create an issue of a type in a project: `required:PROJ/10001`
            "required" => {
                let (project, kind) = param
                    .zip(also)
                    .filter(|(p, k)| {
                        !p.is_empty()
                            && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                            && is_digits(k)
                    })
                    .ok_or_else(|| {
                        invalid(t(
                            "The list \"required\" needs a project key and an issue type id, like required:PROJ/10001",
                        ))
                    })?;
                let v = self.get_json(
                    ctx,
                    &format!(
                        "/rest/api/2/issue/createmeta/{project}/issuetypes/{kind}?maxResults=200"
                    ),
                    msg!("read the fields Jira needs"),
                )?;
                Ok(required_fields(&v))
            }
            "recent_issues" => {
                let project = param
                    .filter(|p| !p.is_empty())
                    .map(|_| need_project())
                    .transpose()?;
                // what the new ticket would have, to list the similar open ones
                let similar = typed.strip_prefix('@');
                let jql = match similar {
                    Some(f) => match similar_jql(project.as_deref(), f) {
                        Some(q) => q,
                        None => return Ok(Vec::new()),
                    },
                    None => issues_jql(project.as_deref(), typed),
                };
                let group = similar.map(|_| t("Similar open tickets"));
                self.find_issues(ctx, &jql, group)
            }
            // the issues one of the issue type picked can go under: the level above it in the
            // project's hierarchy (an epic above a story, a story above a sub-task), yours
            // first; `@team=…` lists the team's (#136)
            "parents" => {
                let project = need_project()?;
                let kind = also.filter(|k| is_digits(k)).ok_or_else(|| {
                    invalid(t("The list \"parents\" needs a project key and an issue type id, like parents:PROJ/10001"))
                })?;
                let v = self.get_json(
                    ctx,
                    &format!("/rest/api/2/project/{project}"),
                    msg!("list issue types"),
                )?;
                let Some(above) = parent_types(v.get("issueTypes").unwrap_or(&Value::Null), kind)
                else {
                    return Ok(Vec::new());
                };
                let ask = crate::ListQuery::parse(typed);
                let mut base = format!("project = \"{project}\" AND issuetype in ({above})");
                // as the layout says: only the ones assigned to you (#140)
                let mine_only = ask.get("scope") == Some("mine");
                if mine_only {
                    base.push_str(" AND assignee = currentUser()");
                }
                // a key or words typed: what is found, nothing else
                if let Some(found) = typed_issue(Some(&project), ask.typed) {
                    return self.find_issues(
                        ctx,
                        &format!("{base} AND {found} ORDER BY updated DESC"),
                        None,
                    );
                }
                let open = format!("{base} AND statusCategory != Done");
                // the team picked (the window lists them first, as alike): its open tickets alone
                if let Some(team) = ask.get("team") {
                    if !team.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                        return Ok(Vec::new());
                    }
                    let fields =
                        self.get_json(ctx, "/rest/api/2/field", msg!("read Jira's fields"))?;
                    let Some(clause) = team_clause(&fields) else {
                        return Ok(Vec::new());
                    };
                    let jql = format!("{open} AND {clause} = \"{team}\" ORDER BY updated DESC");
                    return self.find_issues(ctx, &jql, Some(t("Your team's")));
                }
                // a new parent, made with the ticket (#140), then the open ones
                let mut out = vec![OptionItem::new(NEW_PARENT, t("New parent issue"))];
                let groups: &[(&str, &str)] = if mine_only {
                    &[("", msg!("Assigned to you"))]
                } else {
                    &[
                        (" AND assignee = currentUser()", msg!("Assigned to you")),
                        ("", msg!("Open in the project")),
                    ]
                };
                for (narrower, group) in groups {
                    let found = self.find_issues(
                        ctx,
                        &format!("{open}{narrower} ORDER BY updated DESC"),
                        Some(t(group)),
                    )?;
                    for f in found {
                        if !out.iter().any(|o| o.value == f.value) {
                            out.push(f);
                        }
                    }
                }
                Ok(out)
            }
            other => Err(invalid(tf(
                "Jira has no list called \"{other}\"",
                &[("other", &other)],
            ))),
        }
    }

    fn send(&self, ctx: &Ctx, payload: &Payload) -> Result<SendOutcome, SendError> {
        let existing = payload.value("issue").map(str::to_string);
        if let Some(k) = &existing {
            if !issue_key_ok(k) {
                return Err(invalid(tf(
                    "\"{k}\" is not an issue key (like PROJ-123)",
                    &[("k", &k)],
                )));
            }
        }
        // 0. on an issue that was there, names its attachments do not have yet (#135)
        let renamed = match &existing {
            Some(k) => self.fresh_names(ctx, k, payload)?,
            None => None,
        };
        let payload = renamed.as_ref().unwrap_or(payload);
        let base = self.base()?;
        let mut left_out = LeftOut::default();
        // 0. a parent to make with a new ticket (#140), made once
        let fresh = payload.value("parent").and_then(new_parent_name);
        let new_parent = match (fresh, &existing) {
            (Some(_), None) => Some(match ctx.progress.get("jira.parent") {
                Some(k) => k,
                None => {
                    let k = self.make_parent(ctx, payload, &mut left_out)?;
                    ctx.progress.set("jira.parent", &k);
                    k
                }
            }),
            _ => None,
        };
        // an issue that was there keeps its parent: a new one is made only with a new ticket
        let kept;
        let payload = if existing.is_some() && fresh.is_some() {
            kept = Payload {
                fields: payload
                    .fields
                    .iter()
                    .filter(|f| f.key != "parent")
                    .cloned()
                    .collect(),
                ..payload.clone()
            };
            &kept
        } else {
            payload
        };
        // 1. the issue: made now, found from an earlier attempt, or the one the person named
        let (key, created) = match (&existing, ctx.progress.get("jira.issue")) {
            (Some(k), _) => (k.clone(), false),
            (None, Some(k)) => (k, true),
            (None, None) => {
                let mut fields = build_fields(payload, self.cloud())?;
                if let Some(parent) = &new_parent {
                    fields.insert("parent".into(), json!({ "key": parent }));
                }
                let key = self.create(ctx, fields, &mut left_out)?;
                ctx.progress.set("jira.issue", &key);
                (key, true)
            }
        };

        let modern = payload.says_how();
        // 2. an update of the issue that was there, as each field says
        if existing.is_some() && modern && !ctx.progress.done("jira.update") {
            self.update(ctx, &key, payload, &mut left_out)?;
            ctx.progress.set("jira.update", "1");
        }

        // 3. a comment: the `comment` field, or (a layout of before) the description on an
        // issue that was there
        let comment = if modern {
            payload.value("comment").map(str::to_string)
        } else if existing.is_some() {
            payload
                .value("description")
                .map(str::to_string)
                .or_else(|| payload.prompt.clone().filter(|p| !p.trim().is_empty()))
        } else {
            None
        };
        if comment.is_some() && !ctx.progress.done("jira.comment") {
            // written in Jira's markup, the screenshot and recording in their places
            let text = comment.map(|t| with_media(&render(&t, Style::Jira), payload, self.cloud()));
            if let Some(text) = text {
                let req = self
                    .request(
                        ctx,
                        Method::Post,
                        &format!("/rest/api/2/issue/{}/comment", encode_component(&key)),
                    )?
                    .body(Body::json(&json!({ "body": text })));
                self.call(ctx, req, &tf("comment on {key}", &[("key", &key)]))?;
            }
            ctx.progress.set("jira.comment", "1");
        }

        // a vote for an issue that was there (Jira refuses one on an issue you reported: said,
        // not a failure)
        let mut notes = Vec::new();
        let parent_refused = left_out.refused.iter().any(|(f, _)| f == "parent");
        for (field, why) in &left_out.refused {
            notes.push(match (field.as_str(), &new_parent) {
                ("parent", Some(parent)) => tf(
                    "Made without its parent: Jira refused it ({why}). The new parent {parent} was made on its own.",
                    &[("why", why), ("parent", parent)],
                ),
                ("parent", None) => tf("Made without its parent: Jira refused it ({why})", &[("why", why)]),
                _ => tf(
                    "Made without \u{201c}{field}\u{201d}: Jira refused it ({why})",
                    &[("field", field), ("why", why)],
                ),
            });
        }
        if let Some(parent) = new_parent.as_ref().filter(|_| !parent_refused) {
            notes.push(tf("Under the new parent {parent}", &[("parent", parent)]));
        }
        if !left_out.fields.is_empty() {
            notes.push(tf(
                "Left out, as this project's create screen does not show them: {fields}",
                &[("fields", &left_out.fields.join(", "))],
            ));
        }
        if payload.react && existing.is_some() && !ctx.progress.done("jira.vote") {
            let req = self.request(
                ctx,
                Method::Post,
                &format!("/rest/api/2/issue/{}/votes", encode_component(&key)),
            )?;
            if self.call(ctx, req, msg!("vote for the issue")).is_err() {
                notes.push(tf("Jira did not take your vote on {key}", &[("key", &key)]));
            }
            ctx.progress.set("jira.vote", "1");
        }

        // 4. attachments, each at most once
        let uploads = [
            ("jira.att.image", payload.image.as_ref()),
            ("jira.att.still", payload.still.as_ref()),
            ("jira.att.zip", payload.files_zip.as_ref()),
        ];
        for (step, att) in uploads {
            let Some(att) = att else { continue };
            if ctx.progress.done(step) {
                continue;
            }
            if let Err(mut e) = self.attach(ctx, &key, &att.name, &att.mime, &att.data) {
                e.message = if created {
                    tf(
                        "The issue {key} was created, but {problem}",
                        &[("key", &key), ("problem", &lower_first(&e.message))],
                    )
                } else {
                    e.message
                };
                return Err(e);
            }
            ctx.progress.set(step, "1");
        }
        if existing.is_none() && payload.image.is_none() && payload.files_zip.is_none() {
            notes.push(t("There was nothing to attach").to_string());
        }

        Ok(SendOutcome {
            summary: if created {
                tf("Created {key}", &[("key", &key)])
            } else if modern {
                tf("Updated {key}", &[("key", &key)])
            } else {
                tf("Added to {key}", &[("key", &key)])
            },
            url: Some(format!("{base}/browse/{key}")),
            notes,
            place: None,
        })
    }
}

/// The parent chosen to be made with the ticket (#140): one level above it, in the same project,
/// with the same summary, assignee, team and components.
pub const NEW_PARENT: &str = "@new";

/// The name typed for a new parent (`@new:<name>`, #146): `Some("")` for `@new` alone, `None`
/// for an existing parent.
fn new_parent_name(v: &str) -> Option<&str> {
    match v.strip_prefix(NEW_PARENT)? {
        "" => Some(""),
        rest => rest.strip_prefix(':').map(str::trim),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
