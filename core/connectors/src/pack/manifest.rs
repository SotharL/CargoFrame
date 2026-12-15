//! What a connector pack says: written as `connectors/<id>/connector.toml` in the repository,
//! published as JSON in the signed catalog, read here.
//!
//! A pack is data. It names the requests a service needs (sign in, test, lists, a share made of
//! steps) and how their answers are read; the engine in [`super::engine`] makes the requests
//! through `core/net`, adds the sign-in itself, and refuses any address the pack did not declare.
//! See `docs/connector-packs.md` for the format, with examples.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The format this build reads. A pack of a newer format is listed as "needs a newer CargoFrame".
pub const SCHEMA: u32 = 1;

/// The secrets a pack may keep, all under the connection's id in the credential store.
/// `token` and `client_secret` and `host_key` are typed by the person; `oauth` and `oauth_client`
/// are written by the sign-in.
pub const SECRETS: [&str; 5] = [
    "token",
    "client_secret",
    "host_key",
    "oauth",
    "oauth_client",
];
/// Of those, the ones a person types.
pub const TYPED_SECRETS: [&str; 3] = ["token", "client_secret", "host_key"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    /// `gitlab`, `azure-devops`: lower case letters, digits and `-`.
    pub id: String,
    pub name: String,
    /// `1.2.0`. A newer version in the catalog is offered as an update.
    pub version: String,
    /// The oldest CargoFrame that reads this pack (`0.8.3`).
    #[serde(default)]
    pub min_app: String,
    /// One sentence on what a share makes there.
    pub summary: String,
    /// "Issue tracker", "Team chat": shown under the name.
    #[serde(default)]
    pub category: String,
    /// The service's home page, for the person.
    #[serde(default)]
    pub website: String,
    /// An SVG picture (the repository's `icon.svg`, put in by the pack tool).
    #[serde(default)]
    pub icon: String,
    /// Where requests may go: origins (`https://api.linear.app`), origins with a wildcard
    /// subdomain (`https://*.trello.com`), or a setting that holds one (`{{settings.server}}`).
    pub hosts: Vec<String>,
    #[serde(default)]
    pub settings: Vec<SettingSpec>,
    /// One way to sign in, or several the person picks between (setting `auth`).
    pub auth: Vec<AuthSpec>,
    pub test: TestSpec,
    #[serde(default)]
    pub lists: Vec<ListDef>,
    pub fields: Vec<FieldDef>,
    pub send: Vec<Step>,
    pub result: ResultSpec,
    #[serde(default)]
    pub capabilities: CapsDef,
    #[serde(default)]
    pub guide: Vec<GuideStep>,
    #[serde(default)]
    pub templates: Vec<TemplateDef>,
    /// Translations: language → English text → translated text.
    #[serde(default)]
    pub i18n: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKind {
    #[default]
    Text,
    /// An address; must be https (or this computer, for tests).
    Url,
    Number,
    Choice,
    /// Another connection of this CargoFrame, of the kind `of` names (`jira`): its sign-in can
    /// be borrowed (see [`AuthKind::Borrow`]).
    Connection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub kind: SettingKind,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
    /// For a [`SettingKind::Connection`]: the kind of connection (`jira`).
    #[serde(default)]
    pub of: String,
    /// Shown only with these ways of signing in (ids of [`AuthSpec`]); empty: always.
    #[serde(default)]
    pub with_auth: Vec<String>,
    /// Who the person is or how they sign in (an e-mail, an API key): never written in an
    /// exported settings file, the import asks for it again (0.9.4).
    #[serde(default)]
    pub personal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthSpec {
    /// `token`, `oauth`: what the setting `auth` holds when there are several.
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    pub kind: AuthKind,
    /// Where the person makes the key (a page of the service).
    #[serde(default)]
    pub help_url: String,
    /// How the secret goes in a request: headers and query parameters whose values may use
    /// `{{secret}}` (`Authorization = "Bearer {{secret}}"`). For OAuth the secret is the
    /// access token.
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    /// The secret is also written in request addresses as `{{secret}}` (Telegram). It is taken
    /// out of every message the person may see.
    #[serde(default)]
    pub in_url: bool,
    /// Which secret the person types (`token` by default; `host_key` is for a file host).
    #[serde(default = "token_name")]
    pub secret: String,
    /// The label of the secret's box ("Personal access token").
    #[serde(default)]
    pub secret_label: String,
    #[serde(default)]
    pub oauth: Option<OAuthSpec>,
    /// For [`AuthKind::Borrow`]: the setting that names the other connection.
    #[serde(default)]
    pub from_setting: String,
}

fn token_name() -> String {
    "token".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    /// A key the person pastes.
    Token,
    /// The person signs in in the browser (authorization code with PKCE).
    Oauth2,
    /// The key of another connection (Confluence borrowing a Jira API token). Its values are
    /// read as `{{borrowed.<setting>}}`, its key as `{{secret}}`.
    Borrow,
    /// Nothing to sign in to.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OAuthSpec {
    pub auth_url: String,
    pub token_url: String,
    #[serde(default)]
    pub revoke_url: String,
    /// A template: a fixed id, `{{settings.client_id}}`, or `{{registered.client_id}}` after
    /// [`OAuthSpec::register`].
    #[serde(default)]
    pub client_id: String,
    /// Space separated.
    pub scopes: String,
    #[serde(default)]
    pub extra_params: BTreeMap<String, String>,
    /// `ip` (`http://127.0.0.1:<port>/callback`) or `localhost` (`http://localhost:<port>`, what
    /// Microsoft wants).
    #[serde(default)]
    pub redirect: RedirectKind,
    /// A fixed port the app registration allows (a template); empty picks a free one.
    #[serde(default)]
    pub port: String,
    /// `body` or `basic`: how the client secret goes to the token address.
    #[serde(default)]
    pub client_auth: ClientAuthKind,
    /// Before the first sign-in, register CargoFrame with the server (Mastodon's apps). The
    /// answer's values are kept and read as `{{registered.<name>}}`.
    #[serde(default)]
    pub register: Option<RegisterSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RedirectKind {
    #[default]
    Ip,
    Localhost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientAuthKind {
    #[default]
    Body,
    Basic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterSpec {
    pub request: RequestDef,
    /// Name → path in the answer (`client_id = "client_id"`).
    pub save: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestSpec {
    pub request: RequestDef,
    /// What the person reads ("Signed in as {{answer.username}}").
    pub says: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum MethodDef {
    #[default]
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestDef {
    #[serde(default)]
    pub method: MethodDef,
    /// A template; must land on a declared host.
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Values that come out empty are left out.
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    /// More headers, from a list of `{key, value}` an earlier answer gave (Linear's signed
    /// upload asks for its own).
    #[serde(default)]
    pub headers_from: String,
    #[serde(default)]
    pub body: BodyDef,
    /// Add the sign-in (default). A signed upload address that carries its own key says false.
    #[serde(default = "yes")]
    pub auth: bool,
    /// A template over `{{answer}}`: the answer is an error when it comes out as something
    /// (`{{answer.errors}}` for GraphQL, `{{answer.ok | not}}`), even with a success status.
    #[serde(default)]
    pub error_if: String,
    /// The error's words, a template over `{{answer}}` (`{{answer.errors.0.message}}`).
    #[serde(default)]
    pub error_message: String,
    /// A second key, for a request to another server (a picture host's key, kept as
    /// `host_key`): added only when it is stored and its header has a name.
    #[serde(default)]
    pub key: Option<KeyDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyDef {
    /// The secret's name (`host_key`).
    pub secret: String,
    /// The header that carries it, a template (`{{settings.host_header}}`).
    pub header: String,
    /// Its value, a template over `{{key}}` (default: the key as it is).
    #[serde(default)]
    pub value: String,
}

fn item_value() -> String {
    "{{item.value}}".into()
}
fn item_label() -> String {
    "{{item.label}}".into()
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BodyDef {
    #[default]
    None,
    /// A JSON value whose strings are templates. A string that is one `{{…}}` alone takes the
    /// value's own type (a list, a number); one that comes out empty is left out of its object.
    Json(Value),
    /// Form fields (values are templates; empty ones are left out).
    Form(BTreeMap<String, String>),
    /// Multipart form data: text fields and files (`"{{file}}"`, `"{{screenshot}}"`).
    Multipart {
        #[serde(default)]
        fields: BTreeMap<String, String>,
        #[serde(default)]
        files: BTreeMap<String, String>,
    },
    /// The file's bytes as they are (a signed upload address).
    Raw(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListDef {
    pub id: String,
    pub label: String,
    /// The list needs a value (`labels:<project>`), read as `{{param}}`.
    #[serde(default)]
    pub param: String,
    /// The service searches it for what is typed, read as `{{query}}`.
    #[serde(default)]
    pub search: bool,
    /// Fields to choose first, in order: the list waits for them; the first one's choice is
    /// the `param`.
    #[serde(default)]
    pub after: Vec<String>,
    /// Fields whose values narrow the list, read as `{{filter.<field>}}`.
    #[serde(default)]
    pub filters: Vec<String>,
    /// The request that fetches it; none for a fixed list ([`ListDef::choices`]).
    #[serde(default)]
    pub request: RequestDef,
    /// A fixed list (the service's issue types), instead of a request.
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// Path to the array of items in the answer (empty: the answer is the array).
    #[serde(default)]
    pub items: String,
    /// When the answer holds only ids (Azure DevOps' WIQL): a second request, over
    /// `{{found}}`, that reads the items.
    #[serde(default)]
    pub more: Option<MoreDef>,
    /// Keep only the items for which this comes out as something (a template over `{{item}}`,
    /// `{{query}}` and `{{filter}}`), for a service that cannot narrow the list itself.
    #[serde(default)]
    pub keep: String,
    /// Templates over `{{item}}` (a fixed list's items are `{{item.value}}`, `{{item.label}}`).
    #[serde(default = "item_value")]
    pub value: String,
    #[serde(default = "item_label")]
    pub label_of: String,
    #[serde(default)]
    pub group: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoreDef {
    pub request: RequestDef,
    #[serde(default)]
    pub items: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub list: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub unless: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Its answer's saved values are read as `{{steps.<id>.<name>}}` (a list of them for a
    /// step done for each file).
    pub id: String,
    /// Done only when this comes out as something (not empty, not false, not zero).
    #[serde(default)]
    pub when: String,
    /// Done once for each file of the share (`{{file}}` inside), or for each item of a list
    /// value (`{{each}}`): `files`, `screenshot`, `recording`, `zip`, or a template.
    #[serde(default)]
    pub for_each: String,
    pub request: RequestDef,
    /// Name → path in the answer (`data.id`), or a template over `{{answer}}`
    /// (`<img src="{{answer.url}}">`).
    #[serde(default)]
    pub save: BTreeMap<String, String>,
    /// Ask again until the answer has a value at `until` (Mastodon processing a video).
    #[serde(default)]
    pub wait: Option<WaitSpec>,
    /// A failure of this step is noted and the share goes on (an extra file, a comment).
    #[serde(default)]
    pub optional: bool,
    /// A file larger than this is left out, and the person is told (0: no limit here).
    #[serde(default)]
    pub max_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitSpec {
    pub request: RequestDef,
    pub until: String,
    #[serde(default = "every")]
    pub every_ms: u64,
    #[serde(default = "tries")]
    pub tries: u32,
    #[serde(default)]
    pub save: BTreeMap<String, String>,
}

fn every() -> u64 {
    1000
}
fn tries() -> u32 {
    30
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultSpec {
    pub summary: String,
    #[serde(default)]
    pub url: String,
    /// What the person reads when the share updated an item instead (the field
    /// `update_field` has a value).
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub update_field: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportDef {
    Yes,
    Limited,
    #[default]
    No,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapDef {
    #[serde(default)]
    pub support: SupportDef,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapsDef {
    #[serde(default)]
    pub text: CapDef,
    #[serde(default)]
    pub dropdown: CapDef,
    #[serde(default)]
    pub screenshot: CapDef,
    #[serde(default)]
    pub video: CapDef,
    #[serde(default)]
    pub files: CapDef,
    #[serde(default)]
    pub link: CapDef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideStep {
    pub title: String,
    pub text: String,
    /// A page of the service to open.
    #[serde(default)]
    pub link: String,
    /// What the step points at on the card: a setting's key, `secret`, `sign_in` or `test`.
    #[serde(default)]
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateDef {
    /// Unique inside the pack (`issue`); asked for as `pack:<id>:<key>` (and
    /// `pack:<id>:<key>:video` for its recording).
    pub key: String,
    pub name: String,
    pub description: String,
    /// The sharing button's label ("Send to GitLab").
    pub button: String,
    /// Also offered for a recording ("<name> with recording").
    #[serde(default)]
    pub recording: bool,
    /// The blocks on the right of the window, top to bottom; the capture and the logs are on
    /// the left.
    pub blocks: Vec<TemplateBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateBlock {
    /// The field it fills.
    pub field: String,
    /// `list`, `optional_list`, `tags`, `line`, `text`, `report` (a description that shows
    /// where it was seen and the pictures), `seen` (where it was seen, for a service that shows
    /// no pictures in its text) or `environment` (the computer's details).
    pub kind: String,
    pub label: String,
    /// The list it offers; the field's own list when empty.
    #[serde(default)]
    pub list: String,
    /// What a `line` or `text` starts with (`{app.title}`).
    #[serde(default)]
    pub default: String,
    /// What it does to an item that is already there: `replace`, `append`, `append_line`,
    /// `add`, `skip`.
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub rows: u32,
    #[serde(default)]
    pub required: bool,
}

impl Manifest {
    /// The way of signing in a connection uses: the one its `auth` setting names, else the first.
    pub fn auth_for(&self, values: &BTreeMap<String, String>) -> &AuthSpec {
        values
            .get("auth")
            .and_then(|id| self.auth.iter().find(|a| &a.id == id))
            .unwrap_or(&self.auth[0])
    }

    /// `text` in `lang`, if the pack has it; else as written.
    pub fn tr<'a>(&'a self, lang: &str, text: &'a str) -> &'a str {
        self.i18n
            .get(lang)
            .and_then(|m| m.get(text))
            .map(String::as_str)
            .unwrap_or(text)
    }

    /// The values a new connection starts with.
    pub fn defaults(&self) -> BTreeMap<String, String> {
        let mut v: BTreeMap<String, String> = self
            .settings
            .iter()
            .filter(|s| !s.default.is_empty())
            .map(|s| (s.key.clone(), s.default.clone()))
            .collect();
        if self.auth.len() > 1 {
            v.entry("auth".into())
                .or_insert_with(|| self.auth[0].id.clone());
        }
        v
    }

    /// Every English text a person reads, for translation checks.
    pub fn texts(&self) -> Vec<&str> {
        let mut out = vec![
            self.summary.as_str(),
            self.result.summary.as_str(),
            self.result.updated.as_str(),
        ];
        if !self.category.is_empty() {
            out.push(&self.category);
        }
        for s in &self.settings {
            out.push(&s.label);
            if !s.hint.is_empty() {
                out.push(&s.hint);
            }
            for o in &s.options {
                out.push(&o.label);
            }
        }
        for a in &self.auth {
            out.push(&a.label);
            for t in [&a.hint, &a.secret_label] {
                if !t.is_empty() {
                    out.push(t);
                }
            }
        }
        out.push(&self.test.says);
        for l in &self.lists {
            out.push(&l.label);
            for c in &l.choices {
                out.push(&c.label);
            }
        }
        for f in &self.fields {
            out.push(&f.label);
            if !f.hint.is_empty() {
                out.push(&f.hint);
            }
        }
        let c = &self.capabilities;
        for cap in [
            &c.text,
            &c.dropdown,
            &c.screenshot,
            &c.video,
            &c.files,
            &c.link,
        ] {
            if !cap.note.is_empty() {
                out.push(&cap.note);
            }
        }
        for g in &self.guide {
            out.push(&g.title);
            out.push(&g.text);
        }
        for t in &self.templates {
            out.push(&t.name);
            out.push(&t.description);
            out.push(&t.button);
            for b in &t.blocks {
                out.push(&b.label);
            }
        }
        // a text with no letters ("2") reads the same in every language
        out.retain(|t| t.chars().any(char::is_alphabetic));
        out.sort_unstable();
        out.dedup();
        out
    }
}
