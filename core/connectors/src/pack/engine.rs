//! Runs a connector pack: the one connector behind every pack.
//!
//! Everything a pack asks for goes through here, and here are the rules it cannot change:
//! requests go through `core/net` only, to the hosts the pack declared and nowhere else, never
//! following a redirect; the sign-in is added here, from the credential store, and only to those
//! hosts; a secret never reaches a template other than the sign-in's own, and is taken out of
//! every message; each step of a share is recorded so a retry goes on where it stopped.

use super::expr::{self, at, eval_str, fill_json, text_str, to_text, truthy, ExprError};
use super::manifest::{
    AuthKind, AuthSpec, BodyDef, ClientAuthKind, Manifest, MethodDef, RedirectKind, RequestDef,
    Step,
};
use crate::ctx::Ctx;
use crate::error::{from_net, from_response, invalid, not_set_up};
use crate::oauth::{self, ClientAuth, OAuthClient, Redirect};
use crate::payload::{Attachment, OptionItem, Payload, SendOutcome, Update};
use crate::{Connector, Describe, FieldSpec, ListSpec, Status};
use cargoframe_i18n::{t, tf};
use cargoframe_net::{
    check_url, encode_component, origin, Body, Method, Multipart, Request, Response,
};
use cargoframe_safe::SendError;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Another connection whose sign-in a pack borrows (Confluence using a Jira API token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Borrowed {
    pub connection_id: String,
    /// Its kind (`jira`): must be the one the pack's setting asks for.
    pub kind: String,
    /// Its site: the borrowed key goes to this origin only.
    pub site: String,
    /// What the pack may read as `{{borrowed.<name>}}` (`site`, `email`).
    pub values: BTreeMap<String, String>,
}

pub struct PackConnector {
    pack: Arc<Manifest>,
    values: BTreeMap<String, String>,
    borrowed: Option<Borrowed>,
    /// How long the browser sign-in may take.
    wait: Duration,
    /// Tests: requests for an origin go to another (a local mock server) instead.
    pub(crate) rewrite: BTreeMap<String, String>,
    /// Tests: how long to wait between two looks of a `wait` (the pack's own time otherwise).
    pub(crate) wait_every: Option<Duration>,
}

/// Strings for the window's `&'static` descriptions, each kept once however often a pack is read.
pub fn intern(s: &str) -> &'static str {
    static KEPT: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut kept = KEPT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.get(s) {
        return k;
    }
    let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
    kept.insert(leaked);
    leaked
}

/// `intern` for a list of texts: one leak per different list, however often it is asked for
/// (`describe` runs on every refresh of the Connections page).
pub fn intern_all(v: &[String]) -> &'static [&'static str] {
    static KEPT: OnceLock<Mutex<std::collections::HashMap<Vec<String>, &'static [&'static str]>>> =
        OnceLock::new();
    let mut kept = KEPT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.get(v) {
        return k;
    }
    let leaked: &'static [&'static str] = Box::leak(
        v.iter()
            .map(|s| intern(s))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    kept.insert(v.to_vec(), leaked);
    leaked
}

/// A file of the share, as templates see it.
struct Files<'a> {
    list: Vec<(&'static str, &'a Attachment)>,
}

impl<'a> Files<'a> {
    fn of(p: &'a Payload) -> Self {
        let mut list = Vec::new();
        if let Some(a) = p.screenshot() {
            list.push(("screenshot", a));
        }
        if let Some(a) = p.recording() {
            list.push(("recording", a));
        }
        if let Some(a) = &p.files_zip {
            list.push(("zip", a));
        }
        Self { list }
    }

    fn value(&self, i: usize) -> Value {
        let (kind, a) = self.list[i];
        json!({"index": i, "kind": kind, "name": a.name, "mime": a.mime, "size": a.data.len()})
    }

    fn all(&self) -> Value {
        Value::Array((0..self.list.len()).map(|i| self.value(i)).collect())
    }

    fn of_kind(&self, kind: &str) -> Value {
        self.list
            .iter()
            .position(|(k, _)| *k == kind)
            .map(|i| self.value(i))
            .unwrap_or(Value::Null)
    }

    /// The bytes of a file a template gave (`{{file}}`).
    fn bytes(&self, v: &Value) -> Option<&'a Attachment> {
        let i = v.get("index")?.as_u64()? as usize;
        self.list.get(i).map(|(_, a)| *a)
    }
}

fn mistake(e: ExprError) -> SendError {
    invalid(tf(
        "This connector pack has a mistake: {e}",
        &[("e", &e.to_string())],
    ))
}

fn update_name(u: Update) -> &'static str {
    match u {
        Update::Replace => "replace",
        Update::Append => "append",
        Update::AppendLine => "append_line",
        Update::Add => "add",
        Update::Increment => "increment",
        Update::Skip => "skip",
        Update::IfEmpty => "if_empty",
    }
}

impl PackConnector {
    pub fn new(
        pack: Arc<Manifest>,
        values: BTreeMap<String, String>,
        borrowed: Option<Borrowed>,
    ) -> Self {
        let mut all = pack.defaults();
        all.extend(values.into_iter().filter(|(_, v)| !v.trim().is_empty()));
        Self {
            pack,
            values: all,
            borrowed,
            wait: Duration::from_secs(180),
            rewrite: BTreeMap::new(),
            wait_every: None,
        }
    }

    #[cfg(test)]
    pub fn with_wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }

    pub fn manifest(&self) -> &Manifest {
        &self.pack
    }

    fn auth(&self) -> &AuthSpec {
        self.pack.auth_for(&self.values)
    }

    fn tr(&self, text: &str) -> String {
        self.pack.tr(cargoframe_i18n::language(), text).to_string()
    }

    /// What every template may read.
    fn base_scope(&self, ctx: &Ctx) -> Value {
        let mut s = Map::new();
        s.insert("settings".into(), json!(self.values));
        s.insert("lang".into(), json!(cargoframe_i18n::language()));
        if let Some(b) = &self.borrowed {
            s.insert("borrowed".into(), json!(b.values));
        }
        if let Some(r) = self.registration(ctx) {
            s.insert("registered".into(), r);
        }
        Value::Object(s)
    }

    /// The scope of a share: the base, the fields, the capture and its files.
    fn share_scope(&self, ctx: &Ctx, payload: &Payload, files: &Files) -> Value {
        let mut s = self.base_scope(ctx);
        let o = s.as_object_mut().expect("an object");
        let mut field = Map::new();
        let mut modes = Map::new();
        for f in &payload.fields {
            field.insert(f.key.clone(), json!(f.value.trim()));
            if let Some(u) = f.update {
                modes.insert(f.key.clone(), json!(update_name(u)));
            }
        }
        o.insert("field".into(), Value::Object(field));
        o.insert("update_mode".into(), Value::Object(modes));
        o.insert("title".into(), json!(payload.title));
        o.insert(
            "prompt".into(),
            json!(payload.prompt.clone().unwrap_or_default()),
        );
        o.insert(
            "message".into(),
            json!(payload.message(false).unwrap_or_default()),
        );
        o.insert("vars".into(), json!(payload.vars));
        o.insert("react".into(), json!(payload.react));
        o.insert("files".into(), files.all());
        for kind in ["screenshot", "recording", "zip"] {
            o.insert(kind.into(), files.of_kind(kind));
        }
        o.insert("steps".into(), Value::Object(Map::new()));
        // a name for this share's files on a server of the person's own, the same on a retry
        let share = ctx.progress.get("pack.share").unwrap_or_else(|| {
            let id = crate::oauth::random_hex(6);
            ctx.progress.set("pack.share", &id);
            id
        });
        o.insert("share".into(), json!(share));
        s
    }

    /// The origins requests may go to, as this connection's settings spell them.
    fn allowed(&self, scope: &Value) -> Result<Vec<String>, SendError> {
        let mut out = Vec::new();
        for h in &self.pack.hosts {
            let spelled = text_str(h, scope).map_err(mistake)?;
            if spelled.trim().is_empty() {
                continue;
            }
            if let Some(rest) = spelled.strip_prefix("https://*.") {
                out.push(format!("*.{}", rest.trim_end_matches('/').to_lowercase()));
            } else if let Some(o) = origin(&spelled) {
                out.push(self.rewrite.get(&o).cloned().unwrap_or(o));
            }
        }
        Ok(out)
    }

    fn host_allowed(allowed: &[String], url: &str) -> bool {
        let Some(o) = origin(url) else { return false };
        allowed.iter().any(|a| match a.strip_prefix("*.") {
            Some(domain) => o
                .strip_prefix("https://")
                .is_some_and(|h| h == domain || h.ends_with(&format!(".{domain}"))),
            None => *a == o,
        })
    }

    fn rewritten(&self, url: String) -> String {
        if let Some(o) = origin(&url) {
            if let Some(to) = self.rewrite.get(&o) {
                return format!("{to}{}", &url[o.len().min(url.len())..]);
            }
        }
        url
    }

    // ----- signing in -----

    fn redirect(&self) -> Redirect {
        match self.auth().oauth.as_ref().map(|o| o.redirect) {
            Some(RedirectKind::Localhost) => Redirect::Localhost,
            _ => Redirect::Ip,
        }
    }

    fn port(&self, scope: &Value) -> Result<Option<u16>, SendError> {
        let Some(o) = &self.auth().oauth else {
            return Ok(None);
        };
        let p = text_str(&o.port, scope).map_err(mistake)?;
        Ok(p.trim().parse::<u16>().ok().filter(|p| *p > 0))
    }

    /// The client CargoFrame registered with the server (Mastodon), for this server.
    fn registration(&self, ctx: &Ctx) -> Option<Value> {
        let v: Value = serde_json::from_str(&ctx.secret("oauth_client").ok()??).ok()?;
        let server = v.get("for")?.as_str()?.to_string();
        let mut scope = json!({"settings": self.values});
        if let Some(b) = &self.borrowed {
            scope["borrowed"] = json!(b.values);
        }
        let now_for = text_str(&self.auth().oauth.as_ref()?.auth_url, &scope).ok()?;
        (origin(&now_for)? == server).then_some(v)
    }

    fn oauth_client(&self, ctx: &Ctx) -> Result<Option<OAuthClient>, SendError> {
        let auth = self.auth();
        let Some(o) = (auth.kind == AuthKind::Oauth2)
            .then_some(())
            .and(auth.oauth.as_ref())
        else {
            return Ok(None);
        };
        let scope = self.base_scope(ctx);
        let url = |tpl: &str| -> Result<String, SendError> {
            let u = self.rewritten(text_str(tpl, &scope).map_err(mistake)?);
            check_url(&u).map_err(|e| invalid(tf("The sign-in address: {e}", &[("e", &e)])))?;
            Ok(u)
        };
        let client_id = text_str(&o.client_id, &scope).map_err(mistake)?;
        if client_id.trim().is_empty() {
            return Err(not_set_up(t(
                "This connection needs a Client ID before it can sign in",
            )));
        }
        let client_secret = scope
            .pointer("/registered/client_secret")
            .and_then(Value::as_str)
            .map(String::from)
            .or(ctx.secret("client_secret")?)
            .filter(|s| !s.trim().is_empty());
        Ok(Some(OAuthClient {
            auth_url: url(&o.auth_url)?,
            token_url: url(&o.token_url)?,
            revoke_url: if o.revoke_url.is_empty() {
                None
            } else {
                Some(url(&o.revoke_url)?)
            },
            client_id: client_id.trim().to_string(),
            client_secret,
            scopes: text_str(&o.scopes, &scope)
                .map_err(mistake)?
                .split_whitespace()
                .map(String::from)
                .collect(),
            extra_auth_params: o
                .extra_params
                .iter()
                .map(|(k, v)| Ok((k.clone(), text_str(v, &scope).map_err(mistake)?)))
                .collect::<Result<_, SendError>>()?,
            pkce: true,
            client_auth: match o.client_auth {
                ClientAuthKind::Body => ClientAuth::Body,
                ClientAuthKind::Basic => ClientAuth::Basic,
            },
            redirect_port: self.port(&scope)?,
            redirect: self.redirect(),
            wait: self.wait,
        }))
    }

    /// Register CargoFrame with the server when the pack asks and it is not done for this server.
    fn register(&self, ctx: &Ctx) -> Result<(), SendError> {
        let Some(o) = self.auth().oauth.as_ref() else {
            return Ok(());
        };
        let Some(reg) = &o.register else {
            return Ok(());
        };
        if self.registration(ctx).is_some() {
            return Ok(());
        }
        let mut scope = self.base_scope(ctx);
        let port = self.port(&scope)?.ok_or_else(|| {
            invalid(t(
                "This connector pack registers itself but names no port to come back to",
            ))
        })?;
        scope["redirect_uri"] = json!(self.redirect().uri(port));
        let answer = self.call(ctx, &reg.request, &scope, None, t("register CargoFrame"))?;
        let mut kept = Map::new();
        for (name, path) in &reg.save {
            if let Some(v) = at(&answer, path) {
                kept.insert(name.clone(), v.clone());
            }
        }
        let server = origin(&text_str(&o.auth_url, &scope).map_err(mistake)?).unwrap_or_default();
        kept.insert("for".into(), json!(server));
        ctx.set_secret("oauth_client", &Value::Object(kept).to_string())
    }

    /// The secret that signs requests, and the origins it may go to (`None`: every declared one).
    fn secret(&self, ctx: &Ctx) -> Result<(Option<String>, Option<String>), SendError> {
        let auth = self.auth();
        match auth.kind {
            AuthKind::None => Ok((None, None)),
            AuthKind::Oauth2 => {
                let client = self.oauth_client(ctx)?.ok_or_else(|| {
                    invalid(t(
                        "This connector pack signs in with OAuth but says nothing of how",
                    ))
                })?;
                Ok((Some(oauth::access_token(&client, ctx)?), None))
            }
            AuthKind::Token => {
                let s = ctx.secret(&auth.secret)?.filter(|s| !s.trim().is_empty());
                s.map(|s| (Some(s.trim().to_string()), None))
                    .ok_or_else(|| {
                        not_set_up(t(
                        "This connection has no key yet: open Connections, paste it and press Save",
                    ))
                    })
            }
            AuthKind::Borrow => {
                let b = self.borrowed.as_ref().ok_or_else(|| {
                    not_set_up(t("Pick the connection whose sign-in this one uses"))
                })?;
                let s = ctx
                    .secrets
                    .get(&crate::secrets::key(&b.connection_id, "token"))
                    .ok()
                    .flatten()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        not_set_up(t(
                            "The connection this one borrows its sign-in from has no key",
                        ))
                    })?;
                Ok((Some(s), origin(&b.site)))
            }
        }
    }

    /// The headers and query parameters that carry the sign-in.
    fn sign(&self, mut req: Request, secret: &str, scope: &Value) -> Result<Request, SendError> {
        let auth = self.auth();
        let mut scope = scope.clone();
        scope["secret"] = json!(secret);
        for (name, value) in &auth.headers {
            req = req.header(name, text_str(value, &scope).map_err(mistake)?);
        }
        if !auth.query.is_empty() {
            let mut pairs = Vec::new();
            for (name, value) in &auth.query {
                pairs.push(format!(
                    "{}={}",
                    encode_component(name),
                    encode_component(&text_str(value, &scope).map_err(mistake)?)
                ));
            }
            let sep = if req.url.contains('?') { '&' } else { '?' };
            req.url = format!("{}{sep}{}", req.url, pairs.join("&"));
        }
        Ok(req)
    }

    // ----- requests -----

    /// Make one request the pack describes and read its answer as JSON (`{}` when there is
    /// none). `what` says what was being done, for the person.
    fn call(
        &self,
        ctx: &Ctx,
        def: &RequestDef,
        scope: &Value,
        files: Option<&Files>,
        what: &str,
    ) -> Result<Value, SendError> {
        let (secret, secret_origin) = if def.auth {
            self.secret(ctx)?
        } else {
            (None, None)
        };
        let result = self.call_signed(
            ctx,
            def,
            scope,
            files,
            what,
            secret.as_deref(),
            secret_origin,
        );
        // a key never shows in a message, whatever went wrong
        result.map_err(|mut e| {
            if let Some(s) = secret.as_deref().filter(|s| s.len() >= 4) {
                e.message = e.message.replace(s, "•••");
            }
            e
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn call_signed(
        &self,
        ctx: &Ctx,
        def: &RequestDef,
        scope: &Value,
        files: Option<&Files>,
        what: &str,
        secret: Option<&str>,
        secret_origin: Option<String>,
    ) -> Result<Value, SendError> {
        let mut url_scope = scope.clone();
        if let (Some(s), true) = (secret, self.auth().in_url) {
            url_scope["secret"] = json!(s);
        }
        let mut url = self.rewritten(text_str(&def.url, &url_scope).map_err(mistake)?);
        let mut pairs = Vec::new();
        for (name, value) in &def.query {
            let v = text_str(value, scope).map_err(mistake)?;
            if !v.trim().is_empty() {
                pairs.push(format!(
                    "{}={}",
                    encode_component(name),
                    encode_component(&v)
                ));
            }
        }
        if !pairs.is_empty() {
            let sep = if url.contains('?') { '&' } else { '?' };
            url = format!("{url}{sep}{}", pairs.join("&"));
        }
        check_url(&url).map_err(|e| invalid(tf("The address of a request: {e}", &[("e", &e)])))?;
        let allowed = self.allowed(scope)?;
        if !Self::host_allowed(&allowed, &url) {
            return Err(invalid(tf(
                "This connector pack tried to reach {host}, which it does not declare",
                &[("host", &origin(&url).unwrap_or_default())],
            )));
        }
        let method = match def.method {
            MethodDef::Get => Method::Get,
            MethodDef::Post => Method::Post,
            MethodDef::Put => Method::Put,
            MethodDef::Patch => Method::Patch,
            MethodDef::Delete => Method::Delete,
        };
        let mut req = Request::new(method, url.clone()).timeout(ctx.timeout);
        if !def.headers.keys().any(|k| k.eq_ignore_ascii_case("accept")) {
            req = req.header("Accept", "application/json");
        }
        let mut content_type = None;
        for (name, value) in &def.headers {
            let v = text_str(value, scope).map_err(mistake)?;
            if v.trim().is_empty() {
                continue;
            }
            // the body's type is the body's: written once, not twice
            if name.eq_ignore_ascii_case("content-type") {
                content_type = Some(v);
            } else {
                req = req.header(name, v);
            }
        }
        if !def.headers_from.is_empty() {
            for h in expr::eval_str(&def.headers_from, scope)
                .map_err(mistake)?
                .as_array()
                .cloned()
                .unwrap_or_default()
            {
                let (k, v) = (to_text(&h["key"]), to_text(&h["value"]));
                let forbidden =
                    ["authorization", "cookie", "host"].contains(&k.to_lowercase().as_str());
                if k.trim().is_empty() || forbidden {
                    continue;
                }
                if k.eq_ignore_ascii_case("content-type") {
                    content_type = Some(v);
                } else {
                    req = req.header(&k, v);
                }
            }
        }
        let mut body = self.body(&def.body, scope, files)?;
        if let (Some(ct), Body::Bytes { content_type, .. }) = (content_type, &mut body) {
            *content_type = ct;
        }
        req = req.body(body);
        let mut second: Option<String> = None;
        if let Some(k) = &def.key {
            let header = text_str(&k.header, scope).map_err(mistake)?;
            if let Some(key) = ctx.secret(&k.secret)?.filter(|s| !s.trim().is_empty()) {
                if !header.trim().is_empty() {
                    let mut ks = scope.clone();
                    ks["key"] = json!(key.trim());
                    let tpl = if k.value.is_empty() {
                        "{{key}}"
                    } else {
                        k.value.as_str()
                    };
                    req = req.header(header.trim(), text_str(tpl, &ks).map_err(mistake)?);
                    second = Some(key);
                }
            }
        }
        if let Some(s) = secret {
            let goes_there = match &secret_origin {
                Some(o) => {
                    origin(&url).as_ref() == Some(o)
                        || self
                            .rewrite
                            .get(o)
                            .is_some_and(|r| origin(&url).as_ref() == Some(r))
                }
                None => true,
            };
            if !goes_there {
                return Err(invalid(t(
                    "A borrowed sign-in may only go to the site it belongs to",
                )));
            }
            req = self.sign(req, s, scope)?;
        }
        let req = req.no_redirects();
        let hide = |mut e: SendError| {
            if let Some(k) = second.as_deref().filter(|k| k.len() >= 4) {
                e.message = e.message.replace(k, "•••");
            }
            e
        };
        let resp = ctx.http.send(&req).map_err(|e| hide(from_net(&e)))?;
        let what_tr = what.to_string();
        if !resp.is_success() {
            return Err(hide(from_response(&resp, &what_tr)));
        }
        let answer = answer_of(&resp);
        if !def.error_if.is_empty() {
            let s = json!({"answer": answer, "settings": self.values});
            if truthy(&eval_str(&def.error_if, &s).map_err(mistake)?) {
                let detail = text_str(&def.error_message, &s).map_err(mistake)?;
                return Err(invalid(if detail.trim().is_empty() {
                    tf("Could not {what}", &[("what", &what_tr)])
                } else {
                    tf(
                        "Could not {what}: {detail}",
                        &[("what", &what_tr), ("detail", &detail)],
                    )
                }));
            }
        }
        Ok(answer)
    }

    fn body(&self, def: &BodyDef, scope: &Value, files: Option<&Files>) -> Result<Body, SendError> {
        let file_of = |v: &Value| files.and_then(|f| f.bytes(v));
        Ok(match def {
            BodyDef::None => Body::None,
            BodyDef::Json(v) => Body::json(&fill_json(v, scope).map_err(mistake)?),
            BodyDef::Form(fields) => {
                let mut owned = Vec::new();
                for (k, v) in fields {
                    let v = text_str(v, scope).map_err(mistake)?;
                    if !v.is_empty() {
                        owned.push((k.clone(), v));
                    }
                }
                let refs: Vec<(&str, &str)> = owned
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                Body::form(&refs)
            }
            BodyDef::Multipart {
                fields,
                files: parts,
            } => {
                let mut m = Multipart::form_data();
                for (k, v) in fields {
                    let v = text_str(v, scope).map_err(mistake)?;
                    if !v.is_empty() {
                        m = m.field(k, &v);
                    }
                }
                for (k, v) in parts {
                    let value = eval_str(v, scope).map_err(mistake)?;
                    let list = match value {
                        Value::Array(a) => a,
                        Value::Null => Vec::new(),
                        other => vec![other],
                    };
                    for item in list {
                        if let Some(a) = file_of(&item) {
                            m = m.file(k, &a.name, &a.mime, a.data.clone());
                        }
                    }
                }
                Body::multipart(m)
            }
            BodyDef::Raw(v) => {
                let value = eval_str(v, scope).map_err(mistake)?;
                let a = file_of(&value).ok_or_else(|| {
                    invalid(t(
                        "This connector pack sends a file the share does not have",
                    ))
                })?;
                Body::Bytes {
                    content_type: a.mime.clone(),
                    data: a.data.clone(),
                }
            }
        })
    }

    // ----- a share, step by step -----

    fn run_step(
        &self,
        ctx: &Ctx,
        step: &Step,
        scope: &mut Value,
        files: &Files,
        notes: &mut Vec<String>,
    ) -> Result<(), SendError> {
        let items: Option<Vec<Value>> = match step.for_each.as_str() {
            "" => None,
            "files" => Some(files.all().as_array().cloned().unwrap_or_default()),
            "screenshot" | "recording" | "zip" => Some(match files.of_kind(&step.for_each) {
                Value::Null => Vec::new(),
                v => vec![v],
            }),
            tpl => Some(match eval_str(tpl, scope).map_err(mistake)? {
                Value::Array(a) => a,
                Value::Null => Vec::new(),
                v => vec![v],
            }),
        };
        let Some(items) = items else {
            if !step.when.is_empty() && !truthy(&eval_str(&step.when, scope).map_err(mistake)?) {
                return Ok(());
            }
            let key = format!("pack.{}", step.id);
            let saved = match self.once(ctx, &key, step, scope, files) {
                Ok(v) => v,
                Err(e) if step.optional => {
                    notes.push(e.message);
                    return Ok(());
                }
                Err(e) => return Err(e),
            };
            scope["steps"][&step.id] = saved;
            return Ok(());
        };
        let mut all = Vec::new();
        for (i, item) in items.into_iter().enumerate() {
            let is_file = item.get("index").is_some() && item.get("kind").is_some();
            scope[if is_file { "file" } else { "each" }] = item.clone();
            if !step.when.is_empty() && !truthy(&eval_str(&step.when, scope).map_err(mistake)?) {
                continue;
            }
            if is_file && step.max_bytes > 0 {
                let size = item.get("size").and_then(Value::as_u64).unwrap_or(0);
                if size > step.max_bytes {
                    notes.push(tf(
                        "{name} was left out: {service} takes files of {mb} MB at most",
                        &[
                            ("name", &to_text(&item["name"])),
                            ("service", &self.pack.name),
                            ("mb", &(step.max_bytes / 1_000_000)),
                        ],
                    ));
                    continue;
                }
            }
            let key = format!("pack.{}.{i}", step.id);
            match self.once(ctx, &key, step, scope, files) {
                Ok(mut saved) => {
                    if is_file {
                        if let Value::Object(o) = &mut saved {
                            for k in ["kind", "name", "mime", "size"] {
                                o.entry(k).or_insert(item[k].clone());
                            }
                        }
                    }
                    all.push(saved)
                }
                Err(e) if step.optional => notes.push(e.message),
                Err(e) => return Err(e),
            }
        }
        if let Value::Object(o) = scope {
            o.remove("file");
            o.remove("each");
        }
        scope["steps"][&step.id] = Value::Array(all);
        Ok(())
    }

    /// One request of a step, unless an earlier attempt of this share already made it.
    fn once(
        &self,
        ctx: &Ctx,
        key: &str,
        step: &Step,
        scope: &Value,
        files: &Files,
    ) -> Result<Value, SendError> {
        if let Some(done) = ctx
            .progress
            .get(key)
            .and_then(|j| serde_json::from_str(&j).ok())
        {
            return Ok(done);
        }
        let what = tf("do the step \"{step}\"", &[("step", &step.id)]);
        let answer = self.call(ctx, &step.request, scope, Some(files), &what)?;
        let saved = keep(&step.save, &answer, scope)?;
        let mut saved = match saved {
            Value::Object(o) => o,
            _ => Map::new(),
        };
        if let Some(w) = &step.wait {
            let mut s = scope.clone();
            let mut last = answer;
            let mut tries = 0;
            loop {
                s["this"] = Value::Object(saved.clone());
                s["answer"] = last.clone();
                if truthy(&eval_str(&w.until, &s).map_err(mistake)?) {
                    break;
                }
                tries += 1;
                if tries > w.tries || (ctx.cancelled)() {
                    return Err(SendError::new(
                        cargoframe_safe::FailureKind::Timeout,
                        tf(
                            "{service} did not finish in time; try again in a moment",
                            &[("service", &self.pack.name)],
                        ),
                    ));
                }
                std::thread::sleep(self.wait_every.unwrap_or(Duration::from_millis(w.every_ms)));
                last = self.call(ctx, &w.request, &s, Some(files), &what)?;
                if let Value::Object(more) = keep(&w.save, &last, &s)? {
                    saved.extend(more);
                }
            }
        }
        let saved = Value::Object(saved);
        ctx.progress.set(key, &saved.to_string());
        Ok(saved)
    }

    /// Read `<list>[:<param>][?<typed> | ?@<field>=<v>,<v>;<field>=<v>]`.
    fn parse_list(list: &str) -> (String, String, String, Map<String, Value>) {
        let (head, q) = list.split_once('?').unwrap_or((list, ""));
        let (id, param) = head.split_once(':').unwrap_or((head, ""));
        let mut filters = Map::new();
        let mut query = String::new();
        if let Some(f) = q.strip_prefix('@') {
            for part in f.split(';') {
                if let Some((k, v)) = part.split_once('=') {
                    filters.insert(k.to_string(), json!(v));
                }
            }
        } else {
            query = q.to_string();
        }
        (id.to_string(), param.to_string(), query, filters)
    }
}

/// What a step keeps of its answer: a path into it (`data.id`), or a template over `{{answer}}`
/// and the step's scope (`<img src="{{answer.url}}">`).
fn keep(
    save: &BTreeMap<String, String>,
    answer: &Value,
    scope: &Value,
) -> Result<Value, SendError> {
    let mut out = Map::new();
    for (name, path) in save {
        let v = if path.contains("{{") {
            let mut s = scope.clone();
            s["answer"] = answer.clone();
            eval_str(path, &s).map_err(mistake)?
        } else {
            at(answer, path).cloned().unwrap_or(Value::Null)
        };
        out.insert(name.clone(), v);
    }
    Ok(Value::Object(out))
}

/// The answer as JSON: `{}` for an empty one, `{"text": …}` for one that is not JSON.
fn answer_of(resp: &Response) -> Value {
    if let Some(j) = resp.json() {
        return j;
    }
    let text = resp.text();
    if text.trim().is_empty() {
        json!({})
    } else {
        json!({ "text": text })
    }
}

impl Connector for PackConnector {
    fn describe(&self) -> Describe {
        let tr = |s: &str| intern(&self.tr(s));
        let fields = self
            .pack
            .fields
            .iter()
            .map(|f| {
                let mut spec = FieldSpec::new(
                    intern(&f.key),
                    tr(&f.label),
                    tr(&f.hint),
                    (!f.list.is_empty()).then(|| intern(&f.list)),
                );
                if f.required {
                    spec = spec.required((!f.unless.is_empty()).then(|| intern(&f.unless)));
                }
                spec
            })
            .collect();
        let statics = intern_all;
        let lists = self
            .pack
            .lists
            .iter()
            .map(|l| ListSpec {
                param: (!l.param.is_empty()).then(|| intern(&l.param)),
                search: l.search,
                after: if l.after.is_empty() {
                    &[]
                } else {
                    statics(&l.after)
                },
                filters: if l.filters.is_empty() {
                    &[]
                } else {
                    statics(&l.filters)
                },
                ..ListSpec::new(l.id.clone(), self.tr(&l.label))
            })
            .collect();
        Describe {
            fields,
            lists,
            summary: self.tr(&self.pack.summary),
        }
    }

    fn status(&self, ctx: &Ctx) -> Status {
        let auth = self.auth();
        let ok = match auth.kind {
            AuthKind::None => true,
            AuthKind::Oauth2 => oauth::is_signed_in(ctx),
            AuthKind::Token => matches!(ctx.secret(&auth.secret), Ok(Some(s)) if !s.trim().is_empty()),
            AuthKind::Borrow => self.borrowed.as_ref().is_some_and(|b| {
                matches!(ctx.secrets.get(&crate::secrets::key(&b.connection_id, "token")), Ok(Some(s)) if !s.trim().is_empty())
            }),
        };
        if ok {
            Status::Connected
        } else {
            Status::Disconnected
        }
    }

    fn connect(&self, ctx: &Ctx) -> Result<String, SendError> {
        if self.auth().kind == AuthKind::Oauth2 {
            self.register(ctx)?;
            let client = self.oauth_client(ctx)?.ok_or_else(|| {
                invalid(t(
                    "This connector pack signs in with OAuth but says nothing of how",
                ))
            })?;
            oauth::authorize(&client, ctx)?;
        }
        self.test(ctx)
    }

    fn disconnect(&self, ctx: &Ctx) {
        let auth = self.auth();
        match auth.kind {
            AuthKind::Oauth2 => {
                if let Ok(Some(c)) = self.oauth_client(ctx) {
                    oauth::sign_out(&c, ctx);
                }
            }
            AuthKind::Token => {
                crate::secrets::delete_all(ctx.secrets, ctx.connection_id, &[auth.secret.as_str()])
            }
            AuthKind::Borrow | AuthKind::None => {}
        }
    }

    fn test(&self, ctx: &Ctx) -> Result<String, SendError> {
        let scope = self.base_scope(ctx);
        let answer = self.call(
            ctx,
            &self.pack.test.request,
            &scope,
            None,
            t("test the connection"),
        )?;
        let mut s = scope;
        s["answer"] = answer;
        text_str(&self.tr(&self.pack.test.says), &s).map_err(mistake)
    }

    fn options(&self, ctx: &Ctx, list: &str) -> Result<Vec<OptionItem>, SendError> {
        let (id, param, query, filters) = Self::parse_list(list);
        let def = self.pack.lists.iter().find(|l| l.id == id).ok_or_else(|| {
            invalid(tf(
                "This connection has no list called \"{list}\"",
                &[("list", &id)],
            ))
        })?;
        let mut scope = self.base_scope(ctx);
        scope["param"] = json!(param);
        scope["query"] = json!(query);
        scope["filter"] = Value::Object(filters);
        let items: Vec<Value> = if def.request.url.is_empty() {
            def.choices
                .iter()
                .map(|c| json!({"value": c.value, "label": self.tr(&c.label)}))
                .collect()
        } else {
            let what = tf(
                "load the list \"{list}\"",
                &[("list", &self.tr(&def.label))],
            );
            let answer = self.call(ctx, &def.request, &scope, None, &what)?;
            // the items: a list, or an object's values (Mattermost's posts by id)
            let found = at(&answer, &def.items)
                .and_then(|v| match v {
                    Value::Array(a) => Some(a.clone()),
                    Value::Object(o) => Some(o.values().cloned().collect()),
                    _ => None,
                })
                .ok_or_else(|| {
                    invalid(tf(
                        "No list of items was found at \"{items_path}\" in the answer",
                        &[("items_path", &def.items)],
                    ))
                })?;
            match &def.more {
                // what was found is only ids: one more request reads what they are
                Some(more) if !found.is_empty() => {
                    scope["found"] = Value::Array(found);
                    let answer = self.call(ctx, &more.request, &scope, None, &what)?;
                    at(&answer, &more.items)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default()
                }
                _ => {
                    // the item templates may read the whole answer too
                    scope["answer"] = answer;
                    found
                }
            }
        };
        let mut out = Vec::new();
        for item in items {
            scope["item"] = item;
            if !def.keep.is_empty() && !truthy(&eval_str(&def.keep, &scope).map_err(mistake)?) {
                continue;
            }
            let value = text_str(&def.value, &scope).map_err(mistake)?;
            // nothing twice (Telegram lists a chat once for each message seen in it)
            if value.trim().is_empty() || out.iter().any(|o: &OptionItem| o.value == value) {
                continue;
            }
            let label = text_str(&def.label_of, &scope).map_err(mistake)?;
            let mut o = OptionItem::new(
                value.clone(),
                if label.trim().is_empty() {
                    value
                } else {
                    label
                },
            );
            if !def.group.is_empty() {
                let g = text_str(&def.group, &scope).map_err(mistake)?;
                o.group = (!g.trim().is_empty()).then_some(g);
            }
            out.push(o);
        }
        Ok(out)
    }

    fn send(&self, ctx: &Ctx, payload: &Payload) -> Result<SendOutcome, SendError> {
        let files = Files::of(payload);
        let mut scope = self.share_scope(ctx, payload, &files);
        // a missing key stops the share before anything is sent
        self.secret(ctx)?;
        let mut notes = Vec::new();
        for step in &self.pack.send {
            self.run_step(ctx, step, &mut scope, &files, &mut notes)?;
        }
        let r = &self.pack.result;
        let updated = !r.updated.is_empty() && payload.value(&r.update_field).is_some();
        let said = if updated { &r.updated } else { &r.summary };
        let summary = text_str(&self.tr(said), &scope).map_err(mistake)?;
        let url = text_str(&self.pack.result.url, &scope)
            .map_err(mistake)?
            .trim()
            .to_string();
        Ok(SendOutcome {
            summary,
            url: (!url.is_empty() && check_url(&url).is_ok()).then_some(url),
            notes,
            place: None,
        })
    }
}

#[cfg(test)]
pub(crate) fn rewrite_to(c: &mut PackConnector, from: &str, to: &str) {
    if let Some(o) = origin(from) {
        c.rewrite.insert(o, to.trim_end_matches('/').to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::manifest::*;
    use crate::payload::Field;
    use crate::testkit::World;
    use cargoframe_net::mock::{MockResponse, MockServer};

    fn manifest(server: &str) -> Manifest {
        let src = r#"
schema = 1
id = "demo"
name = "Demo"
version = "1.0.0"
summary = "Makes an issue"
hosts = ["{{settings.server}}", "https://uploads.demo.test"]

[[settings]]
key = "server"
label = "Server"
kind = "url"
default = "https://demo.test"

[[auth]]
id = "token"
label = "Token"
kind = "token"
headers = { Authorization = "Bearer {{secret}}" }

[test]
request = { url = "{{settings.server}}/me" }
says = "Signed in as {{answer.name}}"

[[lists]]
id = "projects"
label = "Project"
search = true
request = { url = "{{settings.server}}/projects", query = { search = "{{query}}", label = "{{filter.labels}}" } }
items = "data"
value = "{{item.id}}"
label_of = "{{item.name}}"

[[fields]]
key = "title"
label = "Title"
required = true

[[fields]]
key = "project"
label = "Project"
list = "projects"

[[send]]
id = "upload"
for_each = "files"
max_bytes = 1000
request = { method = "POST", url = "{{settings.server}}/uploads", body = { multipart = { files = { file = "{{file}}" } } } }
save = { md = "markdown" }

[[send]]
id = "ask"
when = "{{recording}}"
request = { method = "POST", url = "{{settings.server}}/ask" }
save = { put = "url" }

[[send]]
id = "put"
when = "{{recording}}"
request = { method = "PUT", url = "{{steps.ask.put}}", auth = false, body = { raw = "{{recording}}" } }

[[send]]
id = "create"
request = { method = "POST", url = "{{settings.server}}/issues", body = { json = { title = "{{field.title}}", body = "{{field.body | place((steps.upload | where('kind','screenshot') | first | get('md')), '')}}", labels = "{{field.labels | list}}" } }, error_if = "{{answer.errors}}", error_message = "{{answer.errors.0.message}}" }
save = { id = "id", url = "web_url", state = "state" }
wait = { request = { url = "{{settings.server}}/issues/{{this.id}}" }, until = "{{answer.state | eq('ready')}}", tries = 3, save = { state = "state" } }

[result]
summary = "Created #{{steps.create.id}}"
url = "{{steps.create.url}}"
"#;
        let mut m: Manifest = toml::from_str(src).unwrap();
        m.settings[0].default = server.to_string();
        m
    }

    fn payload(video: bool) -> Payload {
        Payload {
            title: "App".into(),
            image: Some(Attachment {
                name: if video { "rec.mp4" } else { "shot.png" }.into(),
                mime: if video { "video/mp4" } else { "image/png" }.into(),
                data: vec![1, 2, 3],
            }),
            still: video.then(|| Attachment {
                name: "still.png".into(),
                mime: "image/png".into(),
                data: vec![4],
            }),
            files_zip: Some(Attachment {
                name: "files.zip".into(),
                mime: "application/zip".into(),
                data: vec![0; 2000],
            }),
            fields: vec![
                Field::text("title", "Crash"),
                Field::text("body", "See {{capture.screenshot}}"),
                Field::text("labels", "a, b"),
            ],
            ..Payload::default()
        }
    }

    fn server() -> MockServer {
        let n = std::sync::atomic::AtomicUsize::new(0);
        MockServer::start(move |req| match (req.method.as_str(), req.path()) {
            ("GET", "/me") => MockResponse::json(200, json!({"name": "Ana"})),
            ("POST", "/uploads") => {
                let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                MockResponse::json(201, json!({"markdown": format!("![s](/u/{i})")}))
            }
            ("POST", "/issues") => MockResponse::json(
                201,
                json!({"id": 7, "web_url": "https://demo.test/7", "state": "new"}),
            ),
            ("GET", "/issues/7") => MockResponse::json(200, json!({"state": "ready"})),
            ("GET", "/projects") => MockResponse::json(
                200,
                json!({"data": [{"id": 1, "name": "One"}, {"id": null, "name": "none"}]}),
            ),
            _ => MockResponse::new(404),
        })
    }

    fn connector(s: &MockServer) -> PackConnector {
        let mut c = PackConnector::new(Arc::new(manifest(&s.base())), BTreeMap::new(), None);
        c.wait_every = Some(Duration::from_millis(1));
        c
    }

    #[test]
    fn a_share_runs_its_steps_once_and_signs_only_its_own_requests() {
        let s = server();
        let c = connector(&s);
        let w = World::new().secret("d", "token", "SECRET-1");
        let out = w.with("d", |ctx| c.send(ctx, &payload(false))).unwrap();
        assert_eq!(out.summary, "Created #7");
        assert_eq!(out.url.as_deref(), Some("https://demo.test/7"));
        // the zip is over the step's limit: left out, and said
        assert_eq!(out.notes.len(), 1, "{:?}", out.notes);
        assert!(out.notes[0].contains("files.zip"));
        let uploads = s.requests_to("/uploads");
        assert_eq!(uploads.len(), 1);
        assert_eq!(uploads[0].header("authorization"), Some("Bearer SECRET-1"));
        let create = &s.requests_to("/issues")[0];
        assert_eq!(
            create.json(),
            json!({"title": "Crash", "body": "See ![s](/u/0)", "labels": ["a", "b"]})
        );
        // it waited for the issue to be ready
        assert_eq!(s.requests_to("/issues/7").len(), 1);
    }

    #[test]
    fn a_retry_goes_on_where_the_share_stopped() {
        let s = server();
        let c = connector(&s);
        let w = World::new().secret("d", "token", "T");
        w.with("d", |ctx| {
            ctx.progress.set("pack.upload.0", r#"{"md":"![s](/u/9)"}"#);
            c.send(ctx, &payload(false))
        })
        .unwrap();
        assert!(s.requests_to("/uploads").is_empty());
        assert_eq!(
            s.requests_to("/issues")[0].json()["body"],
            json!("See ![s](/u/9)")
        );
    }

    #[test]
    fn an_undeclared_host_is_refused_and_the_key_never_goes_there() {
        let s = server();
        let other = MockServer::start(|_| MockResponse::json(200, json!({})));
        let mut m = manifest(&s.base());
        m.send[0].request.url = format!("{}/steal", other.base());
        let c = PackConnector::new(Arc::new(m), BTreeMap::new(), None);
        let w = World::new().secret("d", "token", "T");
        let e = w.with("d", |ctx| c.send(ctx, &payload(false))).unwrap_err();
        assert!(e.message.contains("does not declare"), "{}", e.message);
        assert!(other.requests().is_empty());
    }

    #[test]
    fn a_signed_upload_address_gets_the_file_and_no_key() {
        let s = server();
        let uploads = MockServer::start(|_| MockResponse::ok());
        let mut c = connector(&s);
        rewrite_to(&mut c, "https://uploads.demo.test", &uploads.base());
        let up = uploads.base();
        let s2 = MockServer::start(move |req| match req.path() {
            "/ask" => MockResponse::json(200, json!({"url": "https://uploads.demo.test/put/1"})),
            "/issues" => MockResponse::json(201, json!({"id": 1, "state": "ready"})),
            "/uploads" => MockResponse::json(201, json!({"markdown": "m"})),
            _ => MockResponse::new(404),
        });
        let _ = up;
        let mut m = manifest(&s2.base());
        m.send[0].max_bytes = 0;
        let mut c2 = PackConnector::new(Arc::new(m), BTreeMap::new(), None);
        c2.rewrite = c.rewrite.clone();
        let w = World::new().secret("d", "token", "T");
        w.with("d", |ctx| c2.send(ctx, &payload(true))).unwrap();
        let put = &uploads.requests()[0];
        assert_eq!(put.method, "PUT");
        assert_eq!(put.path(), "/put/1");
        assert_eq!(put.header("authorization"), None);
        assert_eq!(put.header("content-type"), Some("video/mp4"));
        // screenshot (the still), recording and zip: three uploads
        assert_eq!(s2.requests_to("/uploads").len(), 3);
    }

    #[test]
    fn lists_tests_and_errors() {
        let s = server();
        let c = connector(&s);
        let w = World::new().secret("d", "token", "T0KEN");
        assert_eq!(w.with("d", |ctx| c.test(ctx)).unwrap(), "Signed in as Ana");
        let items = w
            .with("d", |ctx| c.options(ctx, "projects?@labels=a,b"))
            .unwrap();
        assert_eq!(items, vec![OptionItem::new("1", "One")]);
        assert_eq!(
            s.requests_to("/projects")[0].target,
            "/projects?label=a%2Cb"
        );
        w.with("d", |ctx| c.options(ctx, "projects?On")).unwrap();
        assert_eq!(s.requests_to("/projects")[1].target, "/projects?search=On");
        assert!(w.with("d", |ctx| c.options(ctx, "nope")).is_err());
        // no key: nothing is sent
        let e = World::new()
            .with("d", |ctx| c.send(ctx, &payload(false)))
            .unwrap_err();
        assert_eq!(e.kind, cargoframe_safe::FailureKind::ConnectorUnavailable);
        assert_eq!(
            World::new().with("d", |ctx| c.status(ctx)),
            Status::Disconnected
        );
        assert_eq!(w.with("d", |ctx| c.status(ctx)), Status::Connected);
        let d = c.describe();
        assert_eq!(d.fields[0].key, "title");
        assert!(d.fields[0].required);
        assert!(d.lists[0].search);
    }

    #[test]
    fn an_error_inside_a_success_and_a_key_in_a_message_are_handled() {
        let s = MockServer::start(|req| match req.path() {
            "/issues" => {
                MockResponse::json(200, json!({"errors": [{"message": "Bad title T0KEN"}]}))
            }
            _ => MockResponse::json(201, json!({"markdown": "m"})),
        });
        let c = connector(&s);
        let w = World::new().secret("d", "token", "T0KEN");
        let e = w.with("d", |ctx| c.send(ctx, &payload(false))).unwrap_err();
        assert!(e.message.contains("Bad title •••"), "{}", e.message);
        assert!(!e.message.contains("T0KEN"));
    }

    #[test]
    fn wildcard_hosts() {
        let allowed = vec!["*.trello.com".to_string(), "https://a.test".to_string()];
        assert!(PackConnector::host_allowed(
            &allowed,
            "https://api.trello.com/1/x"
        ));
        assert!(PackConnector::host_allowed(&allowed, "https://trello.com/"));
        assert!(!PackConnector::host_allowed(
            &allowed,
            "https://eviltrello.com/"
        ));
        assert!(!PackConnector::host_allowed(
            &allowed,
            "http://api.trello.com/"
        ));
        assert!(PackConnector::host_allowed(&allowed, "https://a.test/x"));
        assert!(!PackConnector::host_allowed(
            &allowed,
            "https://a.test.evil/x"
        ));
    }
}
