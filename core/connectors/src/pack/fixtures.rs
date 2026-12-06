//! Runs every pack in the repository's `connectors/` folder against the tests kept beside it
//! (`connectors/<id>/tests/*.toml`), each against a local server that plays the service.
//!
//! A test file says how the connection is set up, what is shared (or which list is asked
//! for), every request the pack must make in order with the answer the service gives, and what
//! the person must see at the end. `CF_PACK=gitlab cargo test -p cargoframe-connectors pack`
//! runs one pack's tests. The format is in `docs/connector-packs.md`, "Tests".

use super::engine::{rewrite_to, PackConnector};
use super::folder::read_folder;
use super::manifest::Manifest;
use super::validate::{check, complete_translations, untranslated};
use crate::payload::{Attachment, Field, Payload};
use crate::testkit::{ApproveBrowser, World};
use crate::{Connector, SecretStore};
use cargoframe_net::mock::{MockResponse, MockServer, Recorded};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    /// `send`, `test`, `connect` or `options:<list>`.
    call: String,
    #[serde(default)]
    settings: BTreeMap<String, String>,
    #[serde(default)]
    secrets: BTreeMap<String, String>,
    /// Fixed origins of the pack that go to the local server in this test.
    #[serde(default)]
    mock_hosts: Vec<String>,
    /// A Jira connection this one borrows its sign-in from (`site` is the local server).
    #[serde(default)]
    borrow: Option<BorrowCase>,
    #[serde(default)]
    payload: PayloadCase,
    /// What an earlier attempt already did (`pack.<step>` → saved values as JSON).
    #[serde(default)]
    progress: BTreeMap<String, String>,
    #[serde(default)]
    exchange: Vec<Exchange>,
    #[serde(default)]
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BorrowCase {
    email: String,
    token: String,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct PayloadCase {
    #[serde(default)]
    title: String,
    #[serde(default)]
    prompt: String,
    #[serde(default)]
    screenshot: bool,
    #[serde(default)]
    recording: bool,
    #[serde(default)]
    zip: bool,
    #[serde(default)]
    zip_bytes: usize,
    #[serde(default)]
    fields: BTreeMap<String, String>,
    #[serde(default)]
    update: BTreeMap<String, String>,
    #[serde(default)]
    vars: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Exchange {
    method: String,
    path: String,
    /// The whole query, when it matters (`a=1&b=2`).
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// Headers that must not be there (a key on a signed upload address).
    #[serde(default)]
    no_headers: Vec<String>,
    /// Each key of this must be in the JSON body with this value (objects compared the same way).
    #[serde(default)]
    json: Option<Value>,
    /// Form fields that must be there.
    #[serde(default)]
    form: BTreeMap<String, String>,
    /// Texts the raw body must hold.
    #[serde(default)]
    contains: Vec<String>,
    #[serde(default = "ok")]
    status: u16,
    #[serde(default)]
    answer: Option<Value>,
    #[serde(default)]
    answer_text: Option<String>,
}

fn ok() -> u16 {
    200
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Expect {
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    notes: Option<usize>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    says: Option<String>,
    /// For a list: `[value, label]` pairs.
    #[serde(default)]
    options: Option<Vec<(String, String)>>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors")
}

/// Is `got` at least what `want` says (every key of an object, every item of a list)?
fn covers(want: &Value, got: &Value) -> bool {
    match (want, got) {
        (Value::Object(w), Value::Object(g)) => w
            .iter()
            .all(|(k, v)| g.get(k).is_some_and(|gv| covers(v, gv))),
        (Value::Array(w), Value::Array(g)) => {
            w.len() == g.len() && w.iter().zip(g).all(|(a, b)| covers(a, b))
        }
        _ => want == got,
    }
}

fn mismatch(e: &Exchange, r: &Recorded) -> Option<String> {
    if !e.method.eq_ignore_ascii_case(&r.method) || e.path != r.path() {
        return Some(format!(
            "expected {} {}, got {} {}",
            e.method, e.path, r.method, r.target
        ));
    }
    if let Some(q) = &e.query {
        if q != r.query() {
            return Some(format!(
                "{} {}: query \"{}\", expected \"{q}\"",
                r.method,
                r.path(),
                r.query()
            ));
        }
    }
    for (k, v) in &e.headers {
        if r.header(k) != Some(v.as_str()) {
            return Some(format!(
                "{} {}: header {k} is {:?}, expected {v:?}",
                r.method,
                r.path(),
                r.header(k)
            ));
        }
    }
    for k in &e.no_headers {
        if r.header(k).is_some() {
            return Some(format!(
                "{} {}: header {k} must not be sent",
                r.method,
                r.path()
            ));
        }
    }
    if let Some(j) = &e.json {
        let got = r.json();
        if !covers(j, &got) {
            return Some(format!(
                "{} {}: body {got}\n  does not hold {j}",
                r.method,
                r.path()
            ));
        }
    }
    for (k, v) in &e.form {
        if r.form_value(k).as_deref() != Some(v.as_str()) {
            return Some(format!(
                "{} {}: form {k} is {:?}, expected {v:?}",
                r.method,
                r.path(),
                r.form_value(k)
            ));
        }
    }
    let text = r.text();
    for c in &e.contains {
        if !text.contains(c.as_str()) {
            return Some(format!(
                "{} {}: body does not hold {c:?}:\n{text}",
                r.method,
                r.path()
            ));
        }
    }
    None
}

fn payload(p: &PayloadCase) -> Payload {
    let png = Attachment {
        name: "shot.png".into(),
        mime: "image/png".into(),
        data: vec![0x89, b'P', b'N', b'G'],
    };
    let (image, still) = if p.recording {
        (
            Some(Attachment {
                name: "recording.mp4".into(),
                mime: "video/mp4".into(),
                data: vec![0, 0, 0, 24],
            }),
            p.screenshot.then_some(png),
        )
    } else {
        (p.screenshot.then_some(png), None)
    };
    Payload {
        title: if p.title.is_empty() {
            "Editor".into()
        } else {
            p.title.clone()
        },
        image,
        still,
        files_zip: p.zip.then(|| Attachment {
            name: "files.zip".into(),
            mime: "application/zip".into(),
            data: vec![b'P'; p.zip_bytes.max(4)],
        }),
        prompt: (!p.prompt.is_empty()).then(|| p.prompt.clone()),
        fields: p
            .fields
            .iter()
            .map(|(k, v)| {
                let mut f = Field::text(k, v);
                f.update = p.update.get(k).and_then(|m| super::expr::update_mode(m));
                f
            })
            .collect(),
        vars: p.vars.clone(),
        ..Payload::default()
    }
}

fn free_port() -> String {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port().to_string())
        .unwrap_or_default()
}

fn run_case(m: &Arc<Manifest>, case: Case) -> Result<(), String> {
    let steps = Arc::new(case.exchange.clone());
    let errors: Arc<Mutex<Vec<String>>> = Arc::default();
    let n = Arc::new(Mutex::new(0usize));
    let server = {
        let (steps, errors, n) = (steps.clone(), errors.clone(), n.clone());
        MockServer::start(move |r| {
            let mut i = n.lock().unwrap();
            let Some(e) = steps.get(*i) else {
                errors
                    .lock()
                    .unwrap()
                    .push(format!("one request too many: {} {}", r.method, r.target));
                return MockResponse::new(599);
            };
            *i += 1;
            if let Some(m) = mismatch(e, r) {
                errors.lock().unwrap().push(m);
            }
            match (&e.answer, &e.answer_text) {
                (Some(a), _) => MockResponse::json(e.status, a.clone()),
                (None, Some(t)) => MockResponse::text(e.status, t),
                (None, None) => MockResponse::new(e.status),
            }
        })
    };
    let base = server.base();
    let fill = |v: &str| {
        v.replace("{{mock}}", &base)
            .replace("{{free_port}}", &free_port())
    };
    let mut values: BTreeMap<String, String> = case
        .settings
        .iter()
        .map(|(k, v)| (k.clone(), fill(v)))
        .collect();
    let mut w = World::new().timeout(Duration::from_secs(5));
    for (k, v) in &case.secrets {
        w = w.secret("c", k, v);
    }
    let borrowed = case.borrow.as_ref().map(|b| {
        w.secrets
            .set("jira-1/token", &b.token)
            .expect("an in-memory store");
        values.insert("jira".into(), "jira-1".into());
        super::Borrowed {
            connection_id: "jira-1".into(),
            kind: "jira".into(),
            site: base.clone(),
            values: [
                ("site".to_string(), base.clone()),
                ("email".to_string(), b.email.clone()),
            ]
            .into(),
        }
    });
    let mut c = PackConnector::new(m.clone(), values, borrowed).with_wait(Duration::from_secs(5));
    c.wait_every = Some(Duration::from_millis(1));
    for h in &case.mock_hosts {
        rewrite_to(&mut c, h, &base);
    }
    for (k, v) in &case.progress {
        w.progress.set(k, v);
    }
    let result: Result<(), String> = match case.call.as_str() {
        "send" => match w.with("c", |ctx| c.send(ctx, &payload(&case.payload))) {
            Ok(out) => {
                let mut problems = Vec::new();
                if case.expect.error.is_some() {
                    problems.push(format!("the share worked: {}", out.summary));
                }
                if let Some(s) = &case.expect.summary {
                    if &out.summary != s {
                        problems.push(format!("summary \"{}\", expected \"{s}\"", out.summary));
                    }
                }
                if case.expect.url != out.url && case.expect.url.is_some() {
                    problems.push(format!(
                        "link {:?}, expected {:?}",
                        out.url, case.expect.url
                    ));
                }
                if let Some(n) = case.expect.notes {
                    if out.notes.len() != n {
                        problems.push(format!("notes {:?}, expected {n}", out.notes));
                    }
                }
                if let Some(note) = &case.expect.note {
                    if !out.notes.iter().any(|x| x.contains(note.as_str())) {
                        problems.push(format!("no note holds \"{note}\": {:?}", out.notes));
                    }
                }
                if problems.is_empty() {
                    Ok(())
                } else {
                    Err(problems.join("; "))
                }
            }
            Err(e) => match &case.expect.error {
                Some(want) if e.message.contains(want.as_str()) => Ok(()),
                _ => Err(format!("the share failed: {}", e.message)),
            },
        },
        "test" | "connect" => {
            let browser = ApproveBrowser::new();
            let r = if case.call == "test" {
                w.with("c", |ctx| c.test(ctx))
            } else {
                w.with_browser("c", &browser, |ctx| c.connect(ctx))
            };
            match (r, &case.expect.says, &case.expect.error) {
                (Ok(s), Some(want), _) if &s == want => Ok(()),
                (Ok(s), None, None) => {
                    let _ = s;
                    Ok(())
                }
                (Err(e), _, Some(want)) if e.message.contains(want.as_str()) => Ok(()),
                (r, _, _) => Err(format!("got {r:?}")),
            }
        }
        list if list.starts_with("options:") => {
            match (
                w.with("c", |ctx| c.options(ctx, &list["options:".len()..])),
                &case.expect.options,
            ) {
                (Ok(got), Some(want)) => {
                    let got: Vec<(String, String)> =
                        got.into_iter().map(|o| (o.value, o.label)).collect();
                    if &got == want {
                        Ok(())
                    } else {
                        Err(format!("options {got:?}, expected {want:?}"))
                    }
                }
                (Err(e), _)
                    if case
                        .expect
                        .error
                        .as_ref()
                        .is_some_and(|w| e.message.contains(w.as_str())) =>
                {
                    Ok(())
                }
                (r, _) => Err(format!("got {r:?}")),
            }
        }
        other => Err(format!(
            "call \"{other}\" is not send, test, connect or options:<list>"
        )),
    };
    let mut problems: Vec<String> = errors.lock().unwrap().clone();
    let made = *n.lock().unwrap();
    if made < steps.len() && result.is_ok() && case.expect.error.is_none() {
        problems.push(format!(
            "only {made} of {} requests were made; next: {} {}",
            steps.len(),
            steps[made].method,
            steps[made].path
        ));
    }
    if let Err(e) = result {
        problems.insert(0, e);
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("\"{}\": {}", case.name, problems.join("\n    ")))
    }
}

#[test]
fn every_pack_in_the_repository_is_valid_translated_and_passes_its_tests() {
    let only = std::env::var("CF_PACK").ok();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root())
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.join("connector.toml").is_file())
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    let mut failures = Vec::new();
    let mut ran = 0;
    for dir in dirs {
        let mut m = match read_folder(&dir) {
            Ok(m) => m,
            Err(e) => {
                failures.push(e);
                continue;
            }
        };
        if only.as_deref().is_some_and(|o| o != m.id) {
            continue;
        }
        if dir.file_name().and_then(|n| n.to_str()) != Some(m.id.as_str()) {
            failures.push(format!("{}: the folder must be named like the id", m.id));
        }
        complete_translations(&mut m);
        for p in check(&m) {
            failures.push(format!("{}: {p}", m.id));
        }
        for p in untranslated(&m) {
            failures.push(format!("{}: not translated: {p}", m.id));
        }
        let m = Arc::new(m);
        let mut tests: Vec<PathBuf> = std::fs::read_dir(dir.join("tests"))
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                    .collect()
            })
            .unwrap_or_default();
        tests.sort();
        if tests.is_empty() {
            failures.push(format!("{}: no tests", m.id));
        }
        for t in tests {
            let case: Case = match std::fs::read_to_string(&t)
                .map_err(|e| e.to_string())
                .and_then(|s| toml::from_str(&s).map_err(|e| e.to_string()))
            {
                Ok(c) => c,
                Err(e) => {
                    failures.push(format!("{}: {e}", t.display()));
                    continue;
                }
            };
            ran += 1;
            if let Err(e) = run_case(&m, case) {
                failures.push(format!(
                    "{} ({}): {e}",
                    m.id,
                    t.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} pack test(s) failed:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
    eprintln!("{ran} pack tests passed");
}
