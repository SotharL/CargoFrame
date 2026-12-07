//! Notion: a share makes a page, a row of a database (a bug tracker, a list of reports) or a page
//! inside another page, with an internal integration's token. Its title, the database's own
//! properties (labels, a status, a link), the text as Notion blocks, the screenshot, the recording
//! and the zip of the ticked files shown in it, and the computer's details folded under
//! *Environment*.
//!
//! The person makes the integration at notion.so/profile/integrations and shares the database (or
//! page) with it; no app to register. Files go through Notion's file uploads (20 MB each at
//! most); a larger one is left out and said. What a share has already done is recorded in
//! [`Progress`](crate::Progress), so a retry never uploads a file twice or makes a second page.

use crate::ctx::Ctx;
use crate::error::{from_net, from_response, invalid, not_set_up};
use crate::model;
use crate::payload::{Attachment, OptionItem, Payload, SendOutcome};
use crate::{Connector, Describe, FieldSpec, ListSpec, Status};
use cargoframe_i18n::{msg, t, tf};
use cargoframe_net::{check_url, Body, Method, Multipart, Request, Response};
use cargoframe_safe::SendError;
use serde_json::{json, Map, Value};

/// The API version every request names.
const VERSION: &str = "2022-06-28";
/// Notion takes one file of at most this many bytes in a single upload.
pub const MAX_FILE: usize = 20 * 1024 * 1024;
/// A rich text holds at most 2,000 characters; a page is made with at most 100 blocks.
const MAX_TEXT: usize = 2000;
const MAX_BLOCKS: usize = 100;

/// The fields a share fills that are not properties of the database.
const OWN: [&str; 6] = ["database", "page", "title", "body", "environment", "tags"];

pub struct NotionConnector {
    settings: model::Notion,
}

/// A Notion id, with or without its dashes, or the end of a link to it
/// (`https://www.notion.so/Bugs-0123456789abcdef0123456789abcdef?v=…`).
pub fn notion_id(v: &str) -> Option<String> {
    let v = v.trim();
    let tail = v.split(['?', '#']).next().unwrap_or_default();
    let tail = tail.rsplit('/').next().unwrap_or_default();
    let hex: String = tail.chars().filter(|c| *c != '-').collect();
    let id = if hex.len() >= 32 {
        &hex[hex.len() - 32..]
    } else {
        return None;
    };
    id.chars().all(|c| c.is_ascii_hexdigit()).then(|| {
        format!(
            "{}-{}-{}-{}-{}",
            &id[..8],
            &id[8..12],
            &id[12..16],
            &id[16..20],
            &id[20..]
        )
        .to_lowercase()
    })
}

/// A text as Notion's rich text: bold, italic, code and links kept, cut in pieces of 2,000
/// characters at most.
pub fn rich(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut push = |s: &str, bold: bool, italic: bool, code: bool, link: Option<&str>| {
        if s.is_empty() {
            return;
        }
        let chars: Vec<char> = s.chars().collect();
        for piece in chars.chunks(MAX_TEXT) {
            let content: String = piece.iter().collect();
            let mut t = json!({"type": "text", "text": {"content": content}});
            if let Some(l) = link.filter(|l| l.starts_with("https://") || l.starts_with("http://"))
            {
                t["text"]["link"] = json!({"url": l});
            }
            if bold || italic || code {
                t["annotations"] = json!({"bold": bold, "italic": italic, "code": code});
            }
            out.push(t);
        }
    };
    let mut rest = text;
    let mut plain = String::new();
    while !rest.is_empty() {
        // `code`, **bold**, *italic* or _italic_, [words](link)
        // (`_` is left alone: it is in names such as snake_case far more often than italics)
        let found = [("`", "`"), ("**", "**"), ("*", "*"), ("[", ")")]
            .iter()
            .find_map(|(open, close)| {
                let body = rest.strip_prefix(open)?;
                let end = body.find(close)?;
                (end > 0).then_some((*open, &body[..end], open.len() + end + close.len()))
            });
        match found {
            Some(("[", inner, used)) => match inner.split_once("](") {
                Some((words, link)) => {
                    push(&plain, false, false, false, None);
                    plain.clear();
                    push(words, false, false, false, Some(link));
                    rest = &rest[used..];
                }
                None => {
                    plain.push('[');
                    rest = &rest[1..];
                }
            },
            Some((open, inner, used)) => {
                push(&plain, false, false, false, None);
                plain.clear();
                push(inner, open == "**", open == "*", open == "`", None);
                rest = &rest[used..];
            }
            None => {
                let c = rest.chars().next().unwrap_or_default();
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    push(&plain, false, false, false, None);
    out
}

fn block(kind: &str, text: &str) -> Value {
    json!({"object": "block", "type": kind, kind: {"rich_text": rich(text)}})
}

/// A text written with CargoFrame's marks, as Notion blocks: paragraphs, headings, lists,
/// quotes and code blocks; a table is kept as its lines in a code block.
pub fn blocks(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let l = line.trim_end();
        if l.trim_start().starts_with("```") {
            let mut code = Vec::new();
            for next in lines.by_ref() {
                if next.trim_start().starts_with("```") {
                    break;
                }
                code.push(next);
            }
            out.push(json!({"object": "block", "type": "code", "code": {
                "rich_text": rich_plain(&code.join("\n")), "language": "plain text"}}));
            continue;
        }
        if l.trim_start().starts_with('|') {
            let mut table = vec![l.to_string()];
            while let Some(next) = lines.peek().filter(|n| n.trim_start().starts_with('|')) {
                table.push(next.trim_end().to_string());
                lines.next();
            }
            out.push(json!({"object": "block", "type": "code", "code": {
                "rich_text": rich_plain(&table.join("\n")), "language": "plain text"}}));
            continue;
        }
        if l.trim().is_empty() {
            continue;
        }
        let s = l.trim_start();
        let b = if let Some(r) = s.strip_prefix("### ") {
            block("heading_3", r)
        } else if let Some(r) = s.strip_prefix("## ") {
            block("heading_2", r)
        } else if let Some(r) = s.strip_prefix("# ") {
            block("heading_1", r)
        } else if let Some(r) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
            block("bulleted_list_item", r)
        } else if let Some(r) = s.strip_prefix("> ") {
            block("quote", r)
        } else if let Some((_, r)) = s
            .split_once(". ")
            .filter(|(n, _)| !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit()))
        {
            block("numbered_list_item", r)
        } else {
            block("paragraph", l)
        };
        out.push(b);
    }
    out
}

/// Text without marks read into it (code, a table).
fn rich_plain(text: &str) -> Vec<Value> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(MAX_TEXT)
        .map(|p| json!({"type": "text", "text": {"content": p.iter().collect::<String>()}}))
        .collect()
}

/// A value as a property of the database, by the property's type. `None`: a type a share does
/// not fill (people, relations, formulas).
pub fn property(kind: &str, value: &str) -> Option<Value> {
    let list = || -> Vec<Value> {
        value
            .split([',', '\n'])
            .map(str::trim)
            .filter(|v| !v.is_empty())
            // Notion refuses an option name with a comma
            .map(|v| json!({"name": v.chars().take(100).collect::<String>()}))
            .collect()
    };
    Some(match kind {
        "title" => json!({"title": rich_plain(value.lines().next().unwrap_or_default())}),
        "rich_text" => json!({"rich_text": rich(value)}),
        "select" => json!({"select": {"name": value.trim()}}),
        "status" => json!({"status": {"name": value.trim()}}),
        "multi_select" => json!({"multi_select": list()}),
        "url" => json!({"url": value.trim()}),
        "email" => json!({"email": value.trim()}),
        "phone_number" => json!({"phone_number": value.trim()}),
        "number" => json!({"number": value.trim().replace(',', ".").parse::<f64>().ok()?}),
        "checkbox" => json!({"checkbox": matches!(
            value.trim().to_lowercase().as_str(), "true" | "yes" | "1" | "x" | "✓")}),
        "date" => json!({"date": {"start": value.trim()}}),
        _ => return None,
    })
}

impl NotionConnector {
    pub fn new(settings: model::Notion) -> Self {
        Self { settings }
    }

    fn api(&self) -> Result<String, SendError> {
        check_url(&self.settings.api_url)
            .map_err(|e| invalid(tf("Notion API address: {e}", &[("e", &e)])))?;
        Ok(self
            .settings
            .api_url
            .trim()
            .trim_end_matches('/')
            .to_string())
    }

    fn token(&self, ctx: &Ctx) -> Result<String, SendError> {
        ctx.secret("token")?
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                not_set_up(t(
                    "Notion has no token yet: open Connections, paste the integration's secret and press Save",
                ))
            })
    }

    fn request(&self, ctx: &Ctx, method: Method, path: &str) -> Result<Request, SendError> {
        Ok(Request::new(method, format!("{}{path}", self.api()?))
            .header(
                "Authorization",
                format!("Bearer {}", self.token(ctx)?.trim()),
            )
            .header("Notion-Version", VERSION)
            .timeout(ctx.timeout))
    }

    fn call(&self, ctx: &Ctx, req: Request, what: &str) -> Result<Response, SendError> {
        let resp = ctx.http.send(&req).map_err(|e| from_net(&e))?;
        if resp.is_success() {
            return Ok(resp);
        }
        let mut e = from_response(&resp, what);
        // Notion answers 404 for a database or page it was not given
        if resp.status == 404 {
            e.message = tf(
                "{problem}. Share the database or the page with your integration (⋯, Connections)",
                &[("problem", &e.message)],
            );
        }
        Err(e)
    }

    fn json(&self, ctx: &Ctx, req: Request, what: &str) -> Result<Value, SendError> {
        self.call(ctx, req, what)?.json().ok_or_else(|| {
            invalid(tf(
                "Notion answered {what} with something unreadable",
                &[("what", &t(what))],
            ))
        })
    }

    /// Databases or pages the integration was given, by the words typed.
    fn search(&self, ctx: &Ctx, object: &str, typed: &str) -> Result<Vec<OptionItem>, SendError> {
        let mut body = json!({
            "filter": {"property": "object", "value": object},
            "sort": {"direction": "descending", "timestamp": "last_edited_time"},
            "page_size": 50,
        });
        if !typed.is_empty() {
            body["query"] = json!(typed);
        }
        let v = self.json(
            ctx,
            self.request(ctx, Method::Post, "/v1/search")?
                .body(Body::json(&body)),
            msg!("list what your integration can reach"),
        )?;
        Ok(v.get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|r| r.get("archived").and_then(Value::as_bool) != Some(true))
            .filter_map(|r| {
                let id = r.get("id")?.as_str()?;
                Some(OptionItem::new(
                    id,
                    title_of(r).unwrap_or_else(|| id.to_string()),
                ))
            })
            .collect())
    }

    /// A database's properties: name and type.
    fn schema(&self, ctx: &Ctx, database: &str) -> Result<Map<String, Value>, SendError> {
        let v = self.json(
            ctx,
            self.request(ctx, Method::Get, &format!("/v1/databases/{database}"))?,
            msg!("read the database"),
        )?;
        Ok(v.get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default())
    }

    /// Put one file in Notion (single part) and say its upload id; one too large is `None`.
    fn upload(&self, ctx: &Ctx, step: &str, att: &Attachment) -> Result<Option<String>, SendError> {
        if let Some(id) = ctx.progress.get(step) {
            return Ok(Some(id));
        }
        if att.data.len() > MAX_FILE {
            return Ok(None);
        }
        let made = self.json(
            ctx,
            self.request(ctx, Method::Post, "/v1/file_uploads")?
                .body(Body::json(&json!({
                    "mode": "single_part",
                    "filename": att.name,
                    "content_type": att.mime,
                }))),
            msg!("start the upload"),
        )?;
        let id = made
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| notion_id(id).is_some())
            .ok_or_else(|| invalid(t("Notion did not say where the file goes")))?
            .to_string();
        self.call(
            ctx,
            self.request(ctx, Method::Post, &format!("/v1/file_uploads/{id}/send"))?
                .body(Body::multipart(Multipart::form_data().file(
                    "file",
                    &att.name,
                    &att.mime,
                    att.data.clone(),
                ))),
            &tf("upload {name}", &[("name", &att.name)]),
        )?;
        ctx.progress.set(step, &id);
        Ok(Some(id))
    }
}

/// The title of a database or a page, as the search gives it.
fn title_of(r: &Value) -> Option<String> {
    let words = |a: &Value| -> Option<String> {
        let s: String = a
            .as_array()?
            .iter()
            .filter_map(|t| t.get("plain_text").and_then(Value::as_str))
            .collect();
        (!s.trim().is_empty()).then_some(s)
    };
    r.get("title").and_then(words).or_else(|| {
        r.get("properties")?
            .as_object()?
            .values()
            .find(|p| p.get("type").and_then(Value::as_str) == Some("title"))
            .and_then(|p| p.get("title"))
            .and_then(words)
    })
}

/// The block that shows an uploaded file.
fn media(kind: &str, upload: &str) -> Value {
    json!({"object": "block", "type": kind, kind: {"type": "file_upload", "file_upload": {"id": upload}}})
}

impl Connector for NotionConnector {
    fn describe(&self) -> Describe {
        let f = FieldSpec::new;
        let l = |id: &str, label: &str| ListSpec {
            id: id.into(),
            label: label.into(),
            param: None,
            inside: None,
            search: true,
            after: &[],
            filters: &[],
            param_from: None,
        };
        Describe {
            fields: vec![
                f("database", msg!("Database"), msg!("The database the page goes in (a row). Defaults to the connection's"), Some("databases"))
                    .required(Some("page")),
                f("page", msg!("Inside a page"), msg!("A page the new page goes inside, when there is no database"), Some("pages")),
                f("title", msg!("Title"), msg!("One line. Defaults to the window title"), None),
                f("body", msg!("Text"), msg!("The page's content; the screenshot and files follow it"), None),
                f("tags", msg!("Tags"), msg!("The database's multi-select property named Tags (or its first one)"), Some("tags")),
                f("environment", msg!("Environment"), msg!("Folded under Environment at the end of the page"), None),
            ],
            lists: vec![
                l("databases", msg!("Databases shared with the integration (search by name)")),
                l("pages", msg!("Pages shared with the integration (search by name)")),
                ListSpec {
                    search: false,
                    param: Some(msg!("database id")),
                    ..l("tags", msg!("Tags of the database"))
                }
                .after(&["database"]),
            ],
            summary: msg!("Makes a page in a Notion database (or inside a page): its title and properties, the text, the screenshot or the recording and the ticked files. Other fields fill the database's property of that name.").into(),
        }
    }

    fn status(&self, ctx: &Ctx) -> Status {
        match ctx.secret("token") {
            Ok(Some(t)) if !t.trim().is_empty() => Status::Connected,
            _ => Status::Disconnected,
        }
    }

    fn disconnect(&self, ctx: &Ctx) {
        let _ = ctx
            .secrets
            .delete(&crate::secrets::key(ctx.connection_id, "token"));
    }

    fn test(&self, ctx: &Ctx) -> Result<String, SendError> {
        let me = self.json(
            ctx,
            self.request(ctx, Method::Get, "/v1/users/me")?,
            msg!("check the token"),
        )?;
        let name = me
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(t("your integration"))
            .to_string();
        let reach = self.search(ctx, "database", "")?.len();
        Ok(tf(
            "Signed in as {name}, which can reach {n} databases",
            &[("name", &name), ("n", &reach.to_string())],
        ))
    }

    fn options(&self, ctx: &Ctx, list: &str) -> Result<Vec<OptionItem>, SendError> {
        let (list, typed) = match list.split_once('?') {
            Some((l, q)) => (l, q.trim()),
            None => (list, ""),
        };
        let (name, param) = match list.split_once(':') {
            Some((n, p)) => (n, Some(p)),
            None => (list, None),
        };
        match name {
            "databases" => self.search(ctx, "database", typed),
            "pages" => self.search(ctx, "page", typed),
            "tags" => {
                let db = param
                    .and_then(notion_id)
                    .or_else(|| notion_id(&self.settings.database))
                    .ok_or_else(|| {
                        invalid(t(
                            "The list \"tags\" needs a database, like tags:<database id>",
                        ))
                    })?;
                let schema = self.schema(ctx, &db)?;
                let tags = tags_property(&schema).and_then(|(_, p)| {
                    p.pointer("/multi_select/options")
                        .and_then(Value::as_array)
                        .cloned()
                });
                Ok(tags
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|o| o.get("name").and_then(Value::as_str))
                    .map(|n| OptionItem::new(n, n))
                    .collect())
            }
            other => Err(invalid(tf(
                "Notion has no list called \"{other}\"",
                &[("other", &other)],
            ))),
        }
    }

    fn send(&self, ctx: &Ctx, payload: &Payload) -> Result<SendOutcome, SendError> {
        let mut notes = Vec::new();
        // 1. where the page goes
        let database = payload
            .value("database")
            .or_else(|| Some(self.settings.database.as_str()).filter(|d| !d.trim().is_empty()))
            .map(|d| {
                notion_id(d).ok_or_else(|| {
                    invalid(tf(
                        "\"{d}\" is not a Notion database: paste its link or its id",
                        &[("d", &d)],
                    ))
                })
            })
            .transpose()?;
        let page = payload
            .value("page")
            .map(|p| {
                notion_id(p).ok_or_else(|| {
                    invalid(tf(
                        "\"{p}\" is not a Notion page: paste its link or its id",
                        &[("p", &p)],
                    ))
                })
            })
            .transpose()?;
        let (parent, schema) = match (&database, &page) {
            (Some(d), _) => (json!({"database_id": d}), self.schema(ctx, d)?),
            (None, Some(p)) => (json!({"page_id": p}), Map::new()),
            (None, None) => {
                return Err(invalid(t("Notion needs a database or a page to put the page in: pick one, or set the connection's database")))
            }
        };

        // 2. the files, each uploaded once
        let mut files = Vec::new();
        let shots = [
            ("notion.up.image", payload.screenshot(), "image"),
            ("notion.up.video", payload.recording(), "video"),
            ("notion.up.zip", payload.files_zip.as_ref(), "file"),
        ];
        for (step, att, kind) in shots {
            let Some(att) = att else { continue };
            match self.upload(ctx, step, att)? {
                Some(id) => files.push(media(kind, &id)),
                None => notes.push(tf(
                    "{name} is over Notion's 20 MB for one file, so it was left out",
                    &[("name", &att.name)],
                )),
            }
        }

        // 3. the page: its properties, its text, the files, the environment folded
        if ctx.progress.done("notion.page") {
            return Ok(SendOutcome {
                summary: t("Made the Notion page").into(),
                url: ctx.progress.get("notion.url"),
                notes,
                place: None,
            });
        }
        let title = payload
            .value("title")
            .map(str::to_string)
            .unwrap_or_else(|| payload.title.trim().to_string());
        let mut properties = Map::new();
        let title_name = schema
            .iter()
            .find(|(_, p)| p.get("type").and_then(Value::as_str) == Some("title"))
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| "title".into());
        properties.insert(title_name, property("title", &title).unwrap_or(Value::Null));
        if let Some(tags) = payload.value("tags") {
            match tags_property(&schema) {
                Some((name, _)) => {
                    properties.insert(name, property("multi_select", tags).unwrap_or(Value::Null));
                }
                None if database.is_some() => notes
                    .push(t("The database has no multi-select property for the tags").to_string()),
                None => {}
            }
        }
        let mut unknown = Vec::new();
        for f in payload
            .fields
            .iter()
            .filter(|f| !OWN.contains(&f.key.as_str()))
        {
            if f.value.trim().is_empty() {
                continue;
            }
            let found = schema
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(&f.key))
                .and_then(|(n, p)| Some((n.clone(), p.get("type")?.as_str()?.to_string())));
            match found.and_then(|(n, kind)| Some((n, property(&kind, &f.value)?))) {
                Some((n, v)) => {
                    properties.insert(n, v);
                }
                None => unknown.push(f.key.clone()),
            }
        }
        if !unknown.is_empty() {
            notes.push(tf(
                "The database has no property it can fill for: {fields}",
                &[("fields", &unknown.join(", "))],
            ));
        }
        let text = payload
            .value("body")
            .map(str::to_string)
            .or_else(|| payload.prompt.clone())
            .map(|b| crate::payload::place_media(&b, "", ""))
            .unwrap_or_default();
        let mut children = blocks(&text);
        children.extend(files);
        if let Some(env) = payload.value("environment") {
            children.push(json!({"object": "block", "type": "toggle", "toggle": {
                "rich_text": rich_plain(t("Environment")),
                "children": env.lines().filter(|l| !l.trim().is_empty()).map(|l| block("paragraph", l)).collect::<Vec<_>>(),
            }}));
        }
        if children.len() > MAX_BLOCKS {
            children.truncate(MAX_BLOCKS);
            notes.push(t("The text was cut to Notion's 100 blocks for a new page").to_string());
        }
        let made = self.json(
            ctx,
            self.request(ctx, Method::Post, "/v1/pages")?
                .body(Body::json(&json!({
                    "parent": parent,
                    "properties": properties,
                    "children": children,
                }))),
            msg!("make the page"),
        )?;
        let url = made.get("url").and_then(Value::as_str).map(String::from);
        if let Some(id) = made.get("id").and_then(Value::as_str) {
            ctx.progress.set("notion.page", id);
        }
        if let Some(u) = &url {
            ctx.progress.set("notion.url", u);
        }
        Ok(SendOutcome {
            summary: tf("Made the Notion page {title}", &[("title", &title)]),
            url,
            notes,
            place: None,
        })
    }
}

/// The database's property the tags go in: one named Tags, else its first multi-select.
fn tags_property(schema: &Map<String, Value>) -> Option<(String, Value)> {
    let multi = |p: &Value| p.get("type").and_then(Value::as_str) == Some("multi_select");
    schema
        .iter()
        .find(|(n, p)| multi(p) && n.eq_ignore_ascii_case("tags"))
        .or_else(|| schema.iter().find(|(_, p)| multi(p)))
        .map(|(n, p)| (n.clone(), p.clone()))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
