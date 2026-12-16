//! Checking a pack before it is used: by the pack tool and in CI before it is signed, and by
//! the app again when it is installed. A pack that fails is not used at all.

use super::expr::Template;
use super::manifest::*;
use serde_json::Value;
use std::collections::BTreeSet;

/// The languages every text of a pack is translated into, besides English.
pub const LANGUAGES: [&str; 4] = ["fr", "es", "it", "de"];
/// Largest pack, as JSON.
pub const MAX_PACK_BYTES: usize = 512 * 1024;
/// Largest icon.
pub const MAX_ICON_BYTES: usize = 32 * 1024;

/// What a template may read, where it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Hosts, the sign-in addresses and the test.
    Base,
    /// The sign-in's own headers and query (`secret` too).
    Auth,
    /// A list's request and its items.
    List,
    /// A step of a share (and the result).
    Share,
    /// What an answer is read with (`error_if`, `says`, `until`).
    Answer,
}

struct Checker<'a> {
    m: &'a Manifest,
    errors: Vec<String>,
}

fn id_like(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
}

fn version_like(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// An attribute like ` onload=`: an event handler, which a picture has no use for.
fn has_handler(lower: &str) -> bool {
    lower.match_indices("on").any(|(i, _)| {
        let before = lower[..i].chars().last();
        let name: String = lower[i + 2..]
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        let after = lower[i + 2 + name.len()..].trim_start();
        before.is_some_and(char::is_whitespace) && !name.is_empty() && after.starts_with('=')
    })
}

/// `1.2.3` as numbers, for comparing versions.
pub fn version_key(s: &str) -> (u64, u64, u64) {
    let mut it = s
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .map(|p| p.parse::<u64>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

impl<'a> Checker<'a> {
    fn err(&mut self, m: String) {
        self.errors.push(m);
    }

    fn template(&mut self, where_: &str, src: &str, place: Place, steps: &[&str]) {
        let t = match Template::parse(src) {
            Ok(t) => t,
            Err(e) => return self.err(format!("{where_}: {e}")),
        };
        for path in t.paths() {
            let mut segs = path.split('.');
            let root = segs.next().unwrap_or("");
            let next = segs.next().unwrap_or("");
            let ok = match root {
                "settings" => {
                    next.is_empty()
                        || next == "auth"
                        || self.m.settings.iter().any(|s| s.key == next)
                }
                "lang" | "borrowed" | "registered" => true,
                "secret" => place == Place::Auth,
                "redirect_uri" => place == Place::Base,
                "answer" => place == Place::Answer || place == Place::List,
                "this" => place == Place::Answer || place == Place::Share,
                "query" | "param" | "filter" | "item" | "found" => place == Place::List,
                "field" | "update_mode" => {
                    (place == Place::Share || place == Place::Answer)
                        && (next.is_empty() || self.m.fields.iter().any(|f| f.key == next))
                }
                "title" | "prompt" | "message" | "vars" | "react" | "files" | "screenshot"
                | "share" | "recording" | "zip" | "file" | "each" => {
                    place == Place::Share || place == Place::Answer
                }
                "steps" => {
                    (place == Place::Share || place == Place::Answer)
                        && (next.is_empty() || steps.contains(&next))
                }
                _ => false,
            };
            if !ok {
                self.err(format!("{where_}: \"{path}\" cannot be read here"));
            }
        }
    }

    fn request(&mut self, where_: &str, r: &RequestDef, place: Place, steps: &[&str]) {
        let auth_url = self.m.auth.iter().any(|a| a.in_url);
        // the address may hold the secret only when the sign-in says it goes there
        let url_place = if auth_url && place != Place::Answer {
            Place::Auth
        } else {
            place
        };
        self.template(&format!("{where_} url"), &r.url, url_place, steps);
        if !(r.url.starts_with("{{") || r.url.starts_with("https://")) {
            self.err(format!(
                "{where_}: the address must start with https:// or a setting"
            ));
        }
        if !r.headers_from.is_empty() {
            self.template(
                &format!("{where_} headers_from"),
                &r.headers_from,
                place,
                steps,
            );
        }
        for (k, v) in r.headers.iter().chain(r.query.iter()) {
            if k.trim().is_empty() {
                self.err(format!("{where_}: a header or parameter has no name"));
            }
            if k.eq_ignore_ascii_case("authorization") || k.eq_ignore_ascii_case("cookie") {
                self.err(format!(
                    "{where_}: the sign-in is added by CargoFrame; do not write \"{k}\""
                ));
            }
            self.template(&format!("{where_} {k}"), v, place, steps);
        }
        match &r.body {
            BodyDef::None => {}
            BodyDef::Json(v) => self.json(where_, v, place, steps),
            BodyDef::Form(f) => {
                for (k, v) in f {
                    self.template(&format!("{where_} {k}"), v, place, steps);
                }
            }
            BodyDef::Multipart { fields, files } => {
                for (k, v) in fields.iter().chain(files.iter()) {
                    self.template(&format!("{where_} {k}"), v, place, steps);
                }
                if !files.is_empty() && place != Place::Share {
                    self.err(format!("{where_}: only a share sends files"));
                }
            }
            BodyDef::Raw(v) => {
                if place != Place::Share {
                    self.err(format!("{where_}: only a share sends files"));
                }
                self.template(&format!("{where_} raw"), v, place, steps);
            }
        }
        for t in [&r.error_if, &r.error_message] {
            if !t.is_empty() {
                self.template(&format!("{where_} error"), t, Place::Answer, steps);
            }
        }
        if let Some(k) = &r.key {
            if !TYPED_SECRETS.contains(&k.secret.as_str()) {
                self.err(format!(
                    "{where_}: key secret must be one of {TYPED_SECRETS:?}"
                ));
            }
            self.template(&format!("{where_} key header"), &k.header, place, steps);
            if !k.value.is_empty() {
                let t = k.value.replace("{{key}}", "");
                self.template(&format!("{where_} key value"), &t, place, steps);
            }
        }
    }

    fn json(&mut self, where_: &str, v: &Value, place: Place, steps: &[&str]) {
        match v {
            Value::String(s) => self.template(where_, s, place, steps),
            Value::Array(a) => a.iter().for_each(|i| self.json(where_, i, place, steps)),
            Value::Object(o) => {
                for (k, i) in o {
                    if k.contains("{{") {
                        self.template(where_, k, place, steps);
                    }
                    self.json(where_, i, place, steps);
                }
            }
            _ => {}
        }
    }

    fn run(mut self) -> Vec<String> {
        let m = self.m;
        if m.schema != SCHEMA {
            self.err(format!("schema {} is not {SCHEMA}", m.schema));
        }
        if !id_like(&m.id) {
            self.err(format!(
                "id \"{}\": lower case letters, digits and - only",
                m.id
            ));
        }
        if m.name.trim().is_empty() || m.summary.trim().is_empty() {
            self.err("name and summary must say something".into());
        }
        if !version_like(&m.version) {
            self.err(format!("version \"{}\" is not like 1.0.0", m.version));
        }
        if !m.min_app.is_empty() && !version_like(&m.min_app) {
            self.err(format!("min_app \"{}\" is not like 0.8.3", m.min_app));
        }
        if !m.icon.is_empty() {
            let i = m.icon.trim_start();
            let lower = i.to_lowercase();
            if !i.starts_with("<svg") && !i.starts_with("<?xml") {
                self.err("the icon must be an SVG picture".into());
            }
            if m.icon.len() > MAX_ICON_BYTES {
                self.err("the icon is too large (32 KB at most)".into());
            }
            if lower.contains("<script")
                || lower.contains("javascript:")
                || lower.contains("<foreignobject")
                || has_handler(&lower)
            {
                self.err("the icon must not hold scripts".into());
            }
            if lower.contains("href=\"http") || lower.contains("href='http") {
                self.err("the icon must not load anything".into());
            }
        }
        // settings
        let mut keys = BTreeSet::new();
        for s in &m.settings {
            if !id_like(&s.key) || s.key == "auth" {
                self.err(format!("setting \"{}\": not a usable key", s.key));
            }
            if !keys.insert(s.key.clone()) {
                self.err(format!("setting \"{}\" twice", s.key));
            }
            if s.kind == SettingKind::Choice && s.options.is_empty() {
                self.err(format!("setting \"{}\" is a choice with no options", s.key));
            }
            if s.kind == SettingKind::Connection && s.of != "jira" {
                self.err(format!(
                    "setting \"{}\": only a Jira connection can be borrowed",
                    s.key
                ));
            }
            for a in &s.with_auth {
                if !m.auth.iter().any(|x| &x.id == a) {
                    self.err(format!(
                        "setting \"{}\": no way to sign in called \"{a}\"",
                        s.key
                    ));
                }
            }
        }
        // hosts
        if m.hosts.is_empty() {
            self.err("hosts: name at least one".into());
        }
        for h in &m.hosts {
            if h.starts_with("{{") {
                self.template("hosts", h, Place::Base, &[]);
            } else if let Some(rest) = h.strip_prefix("https://") {
                let host = rest.trim_end_matches('/');
                if host.contains('/')
                    || host.is_empty()
                    || host.matches('*').count() > 1
                    || (host.contains('*') && !host.starts_with("*."))
                    || host.split('.').count() < 2
                    // a wildcard names a site's own names, never every `.com`
                    || (host.starts_with("*.") && host.split('.').count() < 3)
                {
                    self.err(format!("hosts: \"{h}\" is not an origin"));
                }
            } else {
                self.err(format!("hosts: \"{h}\" must be https:// or a setting"));
            }
        }
        // sign-in
        if m.auth.is_empty() {
            self.err("auth: name at least one way to sign in".into());
        }
        let mut ids = BTreeSet::new();
        for a in &m.auth {
            if !ids.insert(a.id.clone()) {
                self.err(format!("auth \"{}\" twice", a.id));
            }
            for (k, v) in a.headers.iter().chain(a.query.iter()) {
                self.template(&format!("auth {k}"), v, Place::Auth, &[]);
            }
            match a.kind {
                AuthKind::Token => {
                    if !TYPED_SECRETS.contains(&a.secret.as_str()) {
                        self.err(format!(
                            "auth \"{}\": secret must be one of {TYPED_SECRETS:?}",
                            a.id
                        ));
                    }
                    if a.headers.is_empty() && a.query.is_empty() && !a.in_url {
                        self.err(format!("auth \"{}\": say where the key goes", a.id));
                    }
                }
                AuthKind::Oauth2 => match &a.oauth {
                    None => self.err(format!("auth \"{}\": OAuth needs [auth.oauth]", a.id)),
                    Some(o) => {
                        for t in [
                            &o.auth_url,
                            &o.token_url,
                            &o.revoke_url,
                            &o.client_id,
                            &o.scopes,
                            &o.port,
                        ] {
                            self.template(&format!("auth \"{}\" oauth", a.id), t, Place::Base, &[]);
                        }
                        if let Some(r) = &o.register {
                            if o.port.trim().is_empty() {
                                self.err(format!(
                                    "auth \"{}\": registering needs a fixed port",
                                    a.id
                                ));
                            }
                            self.request(
                                &format!("auth \"{}\" register", a.id),
                                &r.request,
                                Place::Base,
                                &[],
                            );
                        }
                    }
                },
                AuthKind::Borrow => {
                    if !m
                        .settings
                        .iter()
                        .any(|s| s.key == a.from_setting && s.kind == SettingKind::Connection)
                    {
                        self.err(format!(
                            "auth \"{}\": from_setting must name a connection setting",
                            a.id
                        ));
                    }
                }
                AuthKind::None => {}
            }
        }
        self.request("test", &m.test.request, Place::Base, &[]);
        self.template("test says", &m.test.says, Place::Answer, &[]);
        // lists and fields
        let mut list_ids = BTreeSet::new();
        for l in &m.lists {
            if !id_like(&l.id) || !list_ids.insert(l.id.clone()) {
                self.err(format!("list \"{}\": not a usable id, or twice", l.id));
            }
            if l.choices.is_empty() == l.request.url.is_empty() {
                self.err(format!(
                    "list \"{}\": give a request or choices, not both",
                    l.id
                ));
            }
            if !l.request.url.is_empty() {
                self.request(&format!("list \"{}\"", l.id), &l.request, Place::List, &[]);
            }
            if let Some(more) = &l.more {
                self.request(
                    &format!("list \"{}\" more", l.id),
                    &more.request,
                    Place::List,
                    &[],
                );
            }
            for t in [&l.value, &l.label_of, &l.group, &l.keep] {
                self.template(&format!("list \"{}\"", l.id), t, Place::List, &[]);
            }
            for f in l.after.iter().chain(l.filters.iter()) {
                if !m.fields.iter().any(|x| &x.key == f) {
                    self.err(format!("list \"{}\": no field \"{f}\"", l.id));
                }
            }
        }
        let mut field_keys = BTreeSet::new();
        for f in &m.fields {
            if !id_like(&f.key) || !field_keys.insert(f.key.clone()) {
                self.err(format!("field \"{}\": not a usable key, or twice", f.key));
            }
            if !f.list.is_empty() && !list_ids.contains(&f.list) {
                self.err(format!("field \"{}\": no list \"{}\"", f.key, f.list));
            }
            if !f.unless.is_empty() && !m.fields.iter().any(|x| x.key == f.unless) {
                self.err(format!("field \"{}\": no field \"{}\"", f.key, f.unless));
            }
        }
        // the share
        if m.send.is_empty() {
            self.err("send: a share needs at least one step".into());
        }
        let mut done: Vec<&str> = Vec::new();
        for s in &m.send {
            if !id_like(&s.id) || done.contains(&s.id.as_str()) {
                self.err(format!("step \"{}\": not a usable id, or twice", s.id));
            }
            // `pack.share` holds the share's own id in the progress kept between tries
            if s.id == "share" {
                self.err("step \"share\": the name is taken by the share itself".into());
            }
            let w = format!("step \"{}\"", s.id);
            if !matches!(
                s.for_each.as_str(),
                "" | "files" | "screenshot" | "recording" | "zip"
            ) {
                self.template(&w, &s.for_each, Place::Share, &done);
            }
            if !s.when.is_empty() {
                self.template(&w, &s.when, Place::Share, &done);
            }
            self.request(&w, &s.request, Place::Share, &done);
            for v in s.save.values().filter(|v| v.contains("{{")) {
                self.template(&format!("{w} save"), v, Place::Answer, &done);
            }
            if let Some(wait) = &s.wait {
                self.request(&format!("{w} wait"), &wait.request, Place::Share, &done);
                self.template(&format!("{w} until"), &wait.until, Place::Answer, &done);
                if wait.tries == 0 || wait.tries > 120 || wait.every_ms > 10_000 {
                    self.err(format!("{w}: wait 1 to 120 times, 10 s apart at most"));
                }
            }
            done.push(&s.id);
        }
        self.template("result summary", &m.result.summary, Place::Share, &done);
        self.template("result url", &m.result.url, Place::Share, &done);
        if !m.result.updated.is_empty() {
            self.template("result updated", &m.result.updated, Place::Share, &done);
            if !m.fields.iter().any(|f| f.key == m.result.update_field) {
                self.err("result: update_field must name a field".into());
            }
        }
        // the rest
        let mut tkeys = BTreeSet::new();
        for t in &m.templates {
            if !id_like(&t.key) || !tkeys.insert(t.key.clone()) {
                self.err(format!(
                    "template \"{}\": not a usable key, or twice",
                    t.key
                ));
            }
            for b in &t.blocks {
                let w = format!("template \"{}\" block \"{}\"", t.key, b.field);
                let Some(f) = m.fields.iter().find(|f| f.key == b.field) else {
                    self.err(format!("{w}: no such field"));
                    continue;
                };
                if ![
                    "list",
                    "optional_list",
                    "tags",
                    "line",
                    "text",
                    "report",
                    "seen",
                    "environment",
                ]
                .contains(&b.kind.as_str())
                {
                    self.err(format!("{w}: kind \"{}\" is unknown", b.kind));
                }
                let list = if b.list.is_empty() { &f.list } else { &b.list };
                if matches!(b.kind.as_str(), "list" | "optional_list") && !list_ids.contains(list) {
                    self.err(format!("{w}: no list to offer"));
                }
                if !b.mode.is_empty() && super::expr::update_mode(&b.mode).is_none() {
                    self.err(format!("{w}: mode \"{}\" is unknown", b.mode));
                }
            }
            if t.blocks
                .iter()
                .map(|b| &b.field)
                .collect::<BTreeSet<_>>()
                .len()
                != t.blocks.len()
            {
                self.err(format!("template \"{}\": a field twice", t.key));
            }
        }
        for g in &m.guide {
            if g.text.chars().count() > 120 {
                self.err(format!("guide \"{}\": 120 characters at most", g.title));
            }
            if !g.link.is_empty() && !g.link.starts_with("https://") {
                self.err(format!("guide \"{}\": links must be https://", g.title));
            }
            if !g.target.is_empty()
                && !["secret", "sign_in", "test"].contains(&g.target.as_str())
                && !m.settings.iter().any(|s| s.key == g.target)
            {
                self.err(format!(
                    "guide \"{}\": nothing called \"{}\" on the card",
                    g.title, g.target
                ));
            }
        }
        for lang in m.i18n.keys() {
            if !LANGUAGES.contains(&lang.as_str()) {
                self.err(format!("i18n: \"{lang}\" is not one of {LANGUAGES:?}"));
            }
        }
        self.errors
    }
}

/// What is wrong with a pack, in words for whoever wrote it; empty when nothing is.
pub fn check(m: &Manifest) -> Vec<String> {
    Checker {
        m,
        errors: Vec::new(),
    }
    .run()
}

/// Fill the translations a pack leaves out from CargoFrame's own catalog ("Title",
/// "Description"...), so a published pack carries every text it shows, whatever CargoFrame reads it.
pub fn complete_translations(m: &mut Manifest) {
    let texts: Vec<String> = m.texts().into_iter().map(String::from).collect();
    for lang in LANGUAGES {
        let table = m.i18n.entry(lang.to_string()).or_default();
        for t in &texts {
            if !table.contains_key(t) {
                if let Some(tr) = cargoframe_i18n::t_in(lang, t) {
                    table.insert(t.clone(), tr.to_string());
                }
            }
        }
    }
}

/// The texts not yet translated into each language (the pack tool and CI refuse a pack with any).
pub fn untranslated(m: &Manifest) -> Vec<String> {
    let mut out = Vec::new();
    for lang in LANGUAGES {
        let have = m.i18n.get(lang);
        for t in m.texts() {
            if !have.is_some_and(|h| h.contains_key(t)) {
                out.push(format!("{lang}: \"{t}\""));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version_key("0.10.0") > version_key("0.9.9"));
        assert_eq!(version_key("v1.2.3"), (1, 2, 3));
        assert!(version_like("1.0.0") && !version_like("1.0") && !version_like("1.0.x"));
        assert!(id_like("azure-devops") && !id_like("Azure") && !id_like("1x") && !id_like(""));
    }
}
