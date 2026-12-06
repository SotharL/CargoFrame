# Connector packs

A connector pack is a service CargoFrame can send to, written as data instead of code: GitLab, Azure DevOps Boards,
Linear, Trello, Asana, monday.com, Confluence, Mattermost, Telegram, Mastodon, ClickUp, YouTrack, Zendesk and
Threads are packs. Each lives in its own folder of this repository, `connectors/<id>/`, and is published in a
signed catalog that CargoFrame downloads from when someone picks the service in *Connections, New connection*.

Anyone can add or fix a pack with a pull request: no Rust, no new release of CargoFrame. Jira, GitHub, Slack and
the other services that came first are still built into the program.

- [How it works](#how-it-works)
- [A pack's folder](#a-packs-folder)
- [connector.toml](#connectortoml)
- [Templates: `{{ … }}`](#templates)
- [Tests](#tests)
- [Translations](#translations)
- [Trying a pack in CargoFrame](#trying-a-pack-in-cargoframe)
- [Signing and publishing](#signing-and-publishing)
- [What a pack cannot do](#what-a-pack-cannot-do)

## How it works

```
connectors/gitlab/connector.toml ──► packtool check / cargo test ──► packtool build ──► catalog.json + catalog.sig
                                                                                          + gitlab-1.0.0.json
                                                     (the "Connectors catalog" workflow, run by hand from main)
                                                                         │
             CargoFrame: New connection (the list) ◄────────────────────────┘  the `connectors` pre-release
                         Download ─► signature, SHA-256 and the pack itself checked ─► <data>/packs/gitlab/
```

One engine in the signed program runs every pack (`core/connectors/src/pack/engine.rs`). A pack only describes
requests: which address, which body, what to keep from the answer. The engine adds the sign-in from the credential
store, sends through `core/net`, and refuses any address the pack did not declare. See
[decisions.md](decisions.md#connectors-as-data-downloaded-from-a-signed-catalog-6-dec-2026).

## A pack's folder

```
connectors/gitlab/
  connector.toml     what the pack says (below)
  i18n.toml          its texts in French, Spanish, Italian and German
  icon.svg           a small picture (no scripts, nothing loaded from elsewhere, 32 KB at most)
  tests/*.toml       its tests, each against a local server that plays the service
connectors/_common/i18n.toml   translations every pack may use
```

The folder is named like the pack's `id`.

The packs in this repository have a monogram in the service's colour as their `icon.svg`. A service's own logo can
take its place when its owner's brand or press kit allows it (most allow a logo to show that a tool connects to the
service, unchanged, without suggesting a partnership): take the file from there, not from elsewhere, and say so in
the pull request. The program's own services take theirs from `ui/src/assets/services/` (its README).

## connector.toml

The packs in `connectors/` are the best examples; GitLab is the simplest tracker, Linear shows GraphQL and a signed
upload, Mastodon a browser sign-in with registration, Confluence a borrowed sign-in.

| Part | What it says |
|------|--------------|
| `schema`, `id`, `name`, `version`, `min_app` | `schema = 1`; the id (`gitlab`: lower case, digits, `-`); the version (`1.0.0`: raise it for every change); the oldest CargoFrame it works with |
| `summary`, `category`, `website` | What a share makes there, in one sentence; "Issue tracker", "Team chat"…; the service's home page |
| `hosts` | Every origin a request may go to: `https://api.linear.app`, `https://*.trello.com`, or a setting that holds one: `{{settings.server}}` |
| `[[settings]]` | What the person fills on the card: `key`, `label`, `hint`, `kind` (`text`, `url`, `number`, `choice` with `options`, `connection` with `of = "jira"`), `default`, `required`, `with_auth` (shown only with those ways of signing in) |
| `[[auth]]` | One or more ways to sign in (the card offers a choice when there are several). `kind`: `token` (a key the person pastes, `secret = "token"`), `oauth2` (in the browser, with `[auth.oauth]`), `borrow` (a Jira connection's API token, `from_setting`), `none`. `headers` and `query` say where the key goes: `Authorization = "Bearer {{secret}}"`. `in_url = true` only when the service wants it in the address (Telegram) |
| `[auth.oauth]` | `auth_url`, `token_url`, `client_id`, `scopes`, `redirect` (`ip` or `localhost`), `port`; `[auth.oauth.register]` registers CargoFrame first (Mastodon) and keeps the answer as `{{registered.…}}` |
| `[test]` | A request that checks the sign-in, and what the person reads: `says = "Signed in as {{answer.username}}"` |
| `[[lists]]` | The dropdowns' contents: `id`, `label`, a `request` (or fixed `choices`), `items` (where the list is in the answer), `value` and `label_of` (templates over `{{item}}`), `search` (the service searches what is typed: `{{query}}`), `after` (fields chosen first; the first one's value is `{{param}}`), `filters` (fields whose values narrow it: `{{filter.labels}}`), `keep` (narrow it here when the service cannot), `more` (a second request when the answer holds only ids) |
| `[[fields]]` | What the layout's sharing button can fill: `key`, `label`, `hint`, `list`, `required`, `unless` |
| `[[send]]` | The share, step by step (below) |
| `[result]` | What the person reads, and the link: `summary`, `url`; `updated` with `update_field` when the share updated an item |
| `[capabilities]` | What the layout's table shows for text, dropdown, screenshot, video, files, link: `support` (`yes`, `limited`, `no`) and a `note` |
| `[[guide]]` | The card's *Guide*: `title`, `text` (120 characters at most), `link`, `target` (a setting, `secret`, `sign_in` or `test`) |
| `[[templates]]` | A layout to start from: `key`, `name`, `description`, `button`, `recording`, and its `blocks` on the right of the window, top to bottom: `field`, `kind` (`list`, `optional_list`, `tags`, `line`, `text`, `report`, `seen`, `environment`), `label`, `default`, `mode` (`append`, `add`, `skip`…), `rows`, `required` |

### A step of the share

```toml
[[send]]
id = "upload"                    # its saved values are {{steps.upload.<name>}}
for_each = "files"               # once per file: files, screenshot, recording, zip, or a template giving a list
when = "{{field.issue | not}}"   # done only when this comes out as something
max_bytes = 50000000             # a larger file is left out and said
optional = true                  # a failure is said, and the share goes on
request = { method = "POST", url = "{{settings.server}}/api/v4/projects/{{field.project | url}}/uploads",
            body = { multipart = { files = { file = "{{file}}" } } } }
save = { md = "markdown" }       # a path in the answer, or a template over {{answer}}
wait = { request = { url = "…/media/{{this.id}}" }, until = "{{answer.url}}", tries = 60 }
```

A request has `method`, `url`, `query` (empty values are left out), `headers`, `body` and:

- `body = { json = … }`: strings are templates; a string that is one `{{ … }}` keeps its value's type (a list, a
  number); a key whose value comes out empty is left out; `"$when"` in an object keeps it only when it comes out as
  something; `"$each"` repeats an object for each item (`{{each}}`); `{ "$json" = … }` is that value written as JSON
  text; a key may be a template too.
- `body = { form = … }`, `{ multipart = { fields, files } }`, `{ raw = "{{file}}" }`.
- `auth = false` for an address that carries its own key (a signed upload address).
- `error_if` and `error_message`: an answer that is an error with a success status (GraphQL's `errors`).
- `headers_from`: headers an earlier answer listed (`[{key, value}]`).
- `key = { secret = "host_key", header = "{{settings.host_header}}" }`: a second key, for a server of the person's own.

Every step is recorded as it is done, so a share that is tried again goes on where it stopped.

## Templates

Text with `{{ … }}` places. A place reads a value by its path and passes it through filters, left to right:
`{{ field.labels | list | join(',') }}`. A filter's argument that needs filters of its own goes in brackets:
`{{ field.text | place((steps.up | first | get('url')), '') }}`.

What a template can read:

| Name | What |
|------|------|
| `settings.<key>` | The connection's settings (`settings.auth`: the way of signing in) |
| `field.<key>`, `update_mode.<key>` | What the sharing button filled in, and how a field changes an item that is already there |
| `title`, `prompt`, `message`, `vars.<name>`, `react` | The window's title, the prompt text, the message, the capture's values |
| `files`, `screenshot`, `recording`, `zip`, `file`, `each` | The share's files (`name`, `mime`, `size`, `kind`), the one of this step, the item of this step |
| `steps.<id>.<name>`, `this`, `answer` | What earlier steps kept; this step's values; the answer being read |
| `query`, `param`, `filter.<field>`, `item`, `found` | In a list |
| `borrowed.site`, `borrowed.email`, `registered.<name>`, `redirect_uri`, `share`, `lang` | A borrowed Jira connection; a registration; this share's id; the language in use |
| `secret` | Only in the sign-in's own `headers` and `query` |

Filters: `url`, `json`, `base64`, `pair(b)`, the text formats `markdown`, `html`, `storage` (Confluence), `plain`,
`slack`, `jira`, `reddit`, `discord`, `escape_html`, `place(shot, recording)`, `attach(uploads, key)` (the uploads'
snippets where the text has a place for them, the rest below), `strip_media`, `list`, `split(sep)`, `join(sep)`,
`around(before, after, sep)`, `first`, `last`, `get(path)`, `map(path)`, `where(path, value)`,
`among(path, values)`, `numbers`, `or(other)`, `and(other)`, `not`, `eq(v)`, `ne(v)`, `lt(n)`, `gt(n)`,
`contains(t)`, `only_if(cond)`, `flag`, `int`, `digits`, `plus(n)`, `string`, `trim`, `lower`, `upper`, `size`,
`max(n)`, `wrap(before, after)`, `append(t)`, `replace(a, b)`, `merged(field, new)` (an old value changed the way
the field's update mode says).

## Tests

Each file in `tests/` is one case against a local server that plays the service:

```toml
name = "opens an issue with the screenshot in its description"
call = "send"                         # send, test, connect, or options:<list>[:<param>][?<typed>|?@field=a,b]
settings = { server = "{{mock}}" }    # {{mock}}: the local server; {{free_port}}: a free port
secrets = { token = "glpat-test" }
mock_hosts = ["https://api.linear.app"]   # fixed hosts that go to the local server in this test
borrow = { email = "a@b.c", token = "t" } # a Jira connection lent to this one
progress = { "pack.upload.0" = '{"md":"…"}' }  # what an earlier attempt already did

[payload]
screenshot = true                     # also recording, zip, zip_bytes
fields = { project = "42", title = "Crash on save" }
update = { description = "append" }

[[exchange]]                          # every request, in order, and the answer the service gives
method = "POST"
path = "/api/v4/projects/42/uploads"
query = "a=1&b=2"                     # the whole query, when it matters
headers = { "private-token" = "glpat-test" }
no_headers = ["authorization"]
json = { title = "Crash on save" }    # each key must be in the body with that value
form = { media_type = "IMAGE" }
contains = ['filename="shot.png"']
status = 201
answer = { markdown = "![shot](/uploads/a/shot.png)" }

[expect]
summary = "Opened #12"                # also url, notes, note, error, says, options
```

```sh
cargo run -p cargoframe-packtool -- check connectors          # every pack valid and translated
CF_PACK=gitlab cargo test -p cargoframe-connectors pack       # one pack's tests (all of them without CF_PACK)
```

## Translations

Every text a person reads is translated into French (*vous*), Spanish (*tú*), Italian (*tu*) and German (*Sie*), in
the pack's `i18n.toml`: `[fr]` then `"English text" = "texte"`. Texts CargoFrame or `_common/i18n.toml` already
translate are filled in when the pack is built, so a pack lists only its own. The check names what is missing.

## Trying a pack in CargoFrame

Turn on *Debug mode* (Settings, System), then *Connections, New connection, Load a connector from a folder* and pick
the pack's folder. It is used as it is, unsigned and marked so, while debug mode stays on.

## Signing and publishing

The catalog is signed with an Ed25519 key. Its private half is the repository secret `CONNECTORS_SIGNING_KEY`;
its public half is in `KEYS` in `core/connectors/src/pack/catalog.rs`, so every copy of CargoFrame knows it.

To make the key, once:

```sh
openssl genpkey -algorithm ed25519 -out cargoframe-connectors.pem
```

Windows has no `openssl` of its own; Git for Windows brings one. In PowerShell:

```powershell
& "C:\Program Files\Git\usr\bin\openssl.exe" genpkey -algorithm ed25519 -out cargoframe-connectors.pem
Get-Content cargoframe-connectors.pem -Raw | Set-Clipboard   # to paste it as the secret
```

Paste the file's whole content as the repository secret `CONNECTORS_SIGNING_KEY` (Settings, Secrets and variables,
Actions) and keep the file somewhere safe, outside the repository. Then add the public half to `KEYS`. The
*Connectors catalog* workflow prints it when the key is not there yet (it stops before publishing anything), as
does the pack tool where Rust is installed:

```sh
CONNECTORS_SIGNING_KEY="$(cat cargoframe-connectors.pem)" cargo run -p cargoframe-packtool -- pubkey
```

To publish, run the *Connectors catalog* workflow from `main`. It checks every pack, runs their tests, signs the
catalog and puts it, with the packs, in the `connectors` pre-release (never the "latest" release, so CargoFrame's
own updates are not affected). A catalog signed with a key CargoFrame does not trust is refused before anything is
published.

An organisation can host its own copy of the catalog and sign it with its own key: see the `connector_catalog` and
`catalog_keys` managed settings in [customizing.md](customizing.md#10-set-up-every-computer-at-once).

## Putting packs into a build

`CF_PACKS=gitlab,linear` (or `all`) when building puts those folders into the program (`app/build.rs` writes them
into `bundled_packs.rs`): they are installed from the first start, part of the signed program, and cannot be
uninstalled (a newer version downloaded later is loaded over one). They are checked as `packtool check` checks them
when CargoFrame starts, and one that fails is left out with the reason in the log. None by default: the official
builds start with no connector installed.

## What a pack cannot do

- Reach any address it did not declare, follow a redirect, or send the sign-in anywhere but its declared hosts (a
  borrowed Jira token goes to that Jira's site only).
- Read a secret in anything but its sign-in's own headers; a secret never shows in a message.
- Read or write files, run a program, or send anything without the person pressing a button.
- Be used if the catalog's signature, the pack's SHA-256 or the pack's own check fails, at download and at every start.
