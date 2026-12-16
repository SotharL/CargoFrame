//! The little template language of connector packs.
//!
//! A template is text with `{{ … }}` places. Inside, a value is read by its path
//! (`settings.server`, `field.title`, `steps.create.id`, `file.name`) or written as it is
//! (`'text'`, `3`, `true`), then passed through filters, left to right:
//! `{{ field.labels | list | join(',') }}`. A filter's arguments are values too, and one in
//! brackets may have filters of its own: `{{ field.text | place((steps.up | first | get('url')), '') }}`.
//!
//! A template that is one `{{ … }}` and nothing else gives the value with its own type (a list,
//! a number), which JSON bodies need; anything else gives text. Nothing here can reach the
//! network, the disk or a secret it was not handed: it only reads the scope it is given.

use crate::payload::{place_media, Update};
use crate::richtext::{render, Style};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use cargoframe_net::encode_component;
use serde_json::{Map, Value};

/// A mistake in a template, in words for whoever wrote the pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError(pub String);

impl std::fmt::Display for ExprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(m: impl Into<String>) -> Result<T, ExprError> {
    Err(ExprError(m.into()))
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Path(Vec<String>),
    Lit(Value),
    Pipe(Box<Expr>, String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Text(String),
    Expr(Expr),
}

/// A parsed template.
#[derive(Debug, Clone, PartialEq)]
pub struct Template(Vec<Part>);

/// The filters a template may use, for the pack checker.
pub const FILTERS: &[&str] = &[
    "among",
    "and",
    "append",
    "around",
    "attach",
    "base64",
    "contains",
    "digits",
    "flag",
    "only_if",
    "discord",
    "eq",
    "escape_html",
    "first",
    "get",
    "gt",
    "html",
    "int",
    "jira",
    "join",
    "json",
    "last",
    "list",
    "lower",
    "lt",
    "map",
    "markdown",
    "max",
    "merged",
    "ne",
    "numbers",
    "not",
    "or",
    "pair",
    "place",
    "plain",
    "plus",
    "reddit",
    "replace",
    "size",
    "slack",
    "split",
    "storage",
    "string",
    "strip_media",
    "trim",
    "upper",
    "url",
    "where",
    "wrap",
];

impl Template {
    pub fn parse(src: &str) -> Result<Template, ExprError> {
        let mut parts = Vec::new();
        let mut rest = src;
        while let Some(start) = rest.find("{{") {
            if start > 0 {
                parts.push(Part::Text(rest[..start].to_string()));
            }
            let after = &rest[start + 2..];
            let end = find_close(after)
                .ok_or_else(|| ExprError(format!("\"{{{{\" is never closed in \"{src}\"")))?;
            let mut p = Parser::new(&after[..end]);
            let e = p.expr()?;
            p.skip_ws();
            if !p.done() {
                return err(format!(
                    "unexpected \"{}\" in \"{{{{{}}}}}\"",
                    p.rest(),
                    &after[..end]
                ));
            }
            parts.push(Part::Expr(e));
            rest = &after[end + 2..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_string()));
        }
        Ok(Template(parts))
    }

    /// The paths it reads (`settings.server`), for the pack checker.
    pub fn paths(&self) -> Vec<String> {
        fn walk(e: &Expr, out: &mut Vec<String>) {
            match e {
                Expr::Path(p) => out.push(p.join(".")),
                Expr::Lit(_) => {}
                Expr::Pipe(inner, _, args) => {
                    walk(inner, out);
                    for a in args {
                        walk(a, out);
                    }
                }
            }
        }
        let mut out = Vec::new();
        for p in &self.0 {
            if let Part::Expr(e) = p {
                walk(e, &mut out);
            }
        }
        out
    }

    /// The filters it uses, for the pack checker.
    pub fn filters(&self) -> Vec<String> {
        fn walk(e: &Expr, out: &mut Vec<String>) {
            if let Expr::Pipe(inner, name, args) = e {
                out.push(name.clone());
                walk(inner, out);
                for a in args {
                    walk(a, out);
                }
            }
        }
        let mut out = Vec::new();
        for p in &self.0 {
            if let Part::Expr(e) = p {
                walk(e, &mut out);
            }
        }
        out
    }

    /// The value: typed for a lone `{{ … }}`, else text.
    pub fn eval(&self, scope: &Value) -> Result<Value, ExprError> {
        if let [Part::Expr(e)] = self.0.as_slice() {
            return eval(e, scope);
        }
        Ok(Value::String(self.text(scope)?))
    }

    pub fn text(&self, scope: &Value) -> Result<String, ExprError> {
        let mut out = String::new();
        for p in &self.0 {
            match p {
                Part::Text(t) => out.push_str(t),
                Part::Expr(e) => out.push_str(&to_text(&eval(e, scope)?)),
            }
        }
        Ok(out)
    }
}

/// Parse and evaluate in one go.
pub fn eval_str(src: &str, scope: &Value) -> Result<Value, ExprError> {
    Template::parse(src)?.eval(scope)
}

pub fn text_str(src: &str, scope: &Value) -> Result<String, ExprError> {
    Template::parse(src)?.text(scope)
}

/// The `}}` that closes a place, not counting one inside quotes.
fn find_close(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < b.len() {
        match (quote, b[i]) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), b'\\') => i += 1,
            (Some(_), _) => {}
            (None, b'\'' | b'"') => quote = Some(b[i]),
            (None, b'}') if b.get(i + 1) == Some(&b'}') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self { s, i: 0 }
    }
    fn rest(&self) -> &str {
        &self.s[self.i..]
    }
    fn done(&self) -> bool {
        self.i >= self.s.len()
    }
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }
    fn skip_ws(&mut self) {
        // a whole character at a time: a non-breaking space is two bytes
        while let Some(c) = self.peek().filter(|c| c.is_whitespace()) {
            self.i += c.len_utf8();
        }
    }
    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.i += c.len_utf8();
            true
        } else {
            false
        }
    }
    fn ident(&mut self) -> Option<String> {
        self.skip_ws();
        let start = self.i;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            self.i += 1;
        }
        (self.i > start).then(|| self.s[start..self.i].to_string())
    }

    fn expr(&mut self) -> Result<Expr, ExprError> {
        let mut e = self.operand()?;
        while self.eat('|') {
            let name = self
                .ident()
                .ok_or_else(|| ExprError(format!("a filter name is missing in \"{}\"", self.s)))?;
            if !FILTERS.contains(&name.as_str()) {
                return err(format!("there is no filter \"{name}\""));
            }
            let mut args = Vec::new();
            if self.eat('(') && !self.eat(')') {
                loop {
                    args.push(self.operand()?);
                    if self.eat(')') {
                        break;
                    }
                    if !self.eat(',') {
                        return err(format!("expected \",\" or \")\" in \"{}\"", self.s));
                    }
                }
            }
            e = Expr::Pipe(Box::new(e), name, args);
        }
        Ok(e)
    }

    fn operand(&mut self) -> Result<Expr, ExprError> {
        self.skip_ws();
        match self.peek() {
            Some('(') => {
                self.i += 1;
                let e = self.expr()?;
                if !self.eat(')') {
                    return err(format!("a \"(\" is never closed in \"{}\"", self.s));
                }
                Ok(e)
            }
            Some(q @ ('\'' | '"')) => {
                self.i += 1;
                let mut out = String::new();
                loop {
                    match self.peek() {
                        None => return err(format!("a quote is never closed in \"{}\"", self.s)),
                        Some(c) if c == q => {
                            self.i += 1;
                            break;
                        }
                        Some('\\') => {
                            self.i += 1;
                            let c = self.peek().unwrap_or('\\');
                            self.i += c.len_utf8();
                            out.push(match c {
                                'n' => '\n',
                                't' => '\t',
                                other => other,
                            });
                        }
                        Some(c) => {
                            self.i += c.len_utf8();
                            out.push(c);
                        }
                    }
                }
                Ok(Expr::Lit(Value::String(out)))
            }
            Some(c) if c.is_ascii_digit() || c == '-' => {
                let start = self.i;
                self.i += 1;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.i += 1;
                }
                let n: f64 = self.s[start..self.i]
                    .parse()
                    .map_err(|_| ExprError(format!("not a number in \"{}\"", self.s)))?;
                Ok(Expr::Lit(number(n)))
            }
            _ => {
                let mut path = vec![self
                    .ident()
                    .ok_or_else(|| ExprError(format!("a value is missing in \"{}\"", self.s)))?];
                match path[0].as_str() {
                    "true" => return Ok(Expr::Lit(Value::Bool(true))),
                    "false" => return Ok(Expr::Lit(Value::Bool(false))),
                    "null" => return Ok(Expr::Lit(Value::Null)),
                    _ => {}
                }
                while self.peek() == Some('.') {
                    self.i += 1;
                    path.push(self.ident().ok_or_else(|| {
                        ExprError(format!("a name is missing after \".\" in \"{}\"", self.s))
                    })?);
                }
                Ok(Expr::Path(path))
            }
        }
    }
}

fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        Value::from(n as i64)
    } else {
        serde_json::Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

/// Look a path up. At an object, a key may itself hold dots (`vars.app.title` finds the key
/// `app.title`): the longest key that matches wins.
pub fn lookup<'a>(v: &'a Value, path: &[String]) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(v);
    }
    match v {
        Value::Object(o) => {
            for n in (1..=path.len()).rev() {
                if let Some(next) = o.get(&path[..n].join(".")) {
                    if let Some(found) = lookup(next, &path[n..]) {
                        return Some(found);
                    }
                }
            }
            None
        }
        Value::Array(a) => {
            let i: usize = path[0].parse().ok()?;
            lookup(a.get(i)?, &path[1..])
        }
        _ => None,
    }
}

/// A dotted path into a value (`data.items.0.id`); empty is the value itself.
pub fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let segs: Vec<String> = path
        .split('.')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    lookup(v, &segs)
}

/// Whether a value counts as something.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// A value as text: lists joined with ", ", nothing as "".
pub fn to_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(to_text).collect::<Vec<_>>().join(", "),
        Value::Object(_) => v.to_string(),
    }
}

fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (to_f64(a), to_f64(b)) {
        (Some(x), Some(y)) if !matches!((a, b), (Value::String(_), Value::String(_))) => x == y,
        _ => to_text(a) == to_text(b),
    }
}

fn eval(e: &Expr, scope: &Value) -> Result<Value, ExprError> {
    match e {
        Expr::Lit(v) => Ok(v.clone()),
        Expr::Path(p) => Ok(lookup(scope, p).cloned().unwrap_or(Value::Null)),
        Expr::Pipe(inner, name, args) => {
            let input = eval(inner, scope)?;
            let args = args
                .iter()
                .map(|a| eval(a, scope))
                .collect::<Result<Vec<_>, _>>()?;
            filter(name, input, &args, scope)
        }
    }
}

fn arg<'a>(args: &'a [Value], i: usize, name: &str) -> Result<&'a Value, ExprError> {
    args.get(i)
        .ok_or_else(|| ExprError(format!("the filter \"{name}\" needs more values")))
}

fn styled(text: &str, style: Style) -> Value {
    Value::String(render(text, style))
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn list_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        Value::Null => Vec::new(),
        Value::String(s) => {
            let mut out: Vec<String> = Vec::new();
            for part in s.split([',', '\n']) {
                let p = part.trim();
                if !p.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(p)) {
                    out.push(p.to_string());
                }
            }
            out.into_iter().map(Value::String).collect()
        }
        other => vec![other.clone()],
    }
}

/// How a field's update mode changes a value that is already there.
pub fn update_mode(name: &str) -> Option<Update> {
    Some(match name {
        "replace" => Update::Replace,
        "append" => Update::Append,
        "append_line" => Update::AppendLine,
        "add" => Update::Add,
        "increment" => Update::Increment,
        "skip" => Update::Skip,
        "if_empty" => Update::IfEmpty,
        _ => return None,
    })
}

/// `old` changed by the share's value of `key` (or `new`, that value made ready for the
/// service), the way its mapping says (see `merged`).
fn merge(old: &Value, key: &str, new: Option<&Value>, scope: &Value) -> Value {
    let raw = lookup(scope, &["field".into(), key.into()])
        .cloned()
        .unwrap_or(Value::Null);
    if !truthy(&raw) {
        return old.clone();
    }
    let new = new.cloned().unwrap_or(raw);
    if !truthy(&new) {
        return old.clone();
    }
    let mode = lookup(scope, &["update_mode".into(), key.into()])
        .map(to_text)
        .and_then(|m| update_mode(&m))
        .unwrap_or(Update::Replace);
    let old_text = to_text(old);
    let new_text = to_text(&new);
    match mode {
        Update::Skip => old.clone(),
        Update::IfEmpty if truthy(old) => old.clone(),
        Update::Replace | Update::IfEmpty => new,
        Update::Append if old_text.trim().is_empty() => new,
        Update::Append => Value::String(format!("{}\n\n{}", old_text.trim_end(), new_text.trim())),
        Update::AppendLine => {
            let line = crate::payload::first_line(&new_text);
            if old_text.trim().is_empty() {
                Value::String(line.to_string())
            } else {
                Value::String(format!("{}\n{line}", old_text.trim_end()))
            }
        }
        Update::Add => {
            let mut all = list_of(old);
            for v in list_of(&new) {
                if !all.iter().any(|a| same(a, &v)) {
                    all.push(v);
                }
            }
            Value::Array(all)
        }
        Update::Increment => {
            let sum = to_f64(old).unwrap_or(0.0) + to_f64(&new).unwrap_or(0.0);
            number(sum)
        }
    }
}

fn filter(name: &str, input: Value, args: &[Value], scope: &Value) -> Result<Value, ExprError> {
    let text = || to_text(&input);
    Ok(match name {
        "json" => Value::String(input.to_string()),
        "url" => Value::String(encode_component(&text())),
        "base64" => Value::String(STANDARD.encode(text())),
        "pair" => Value::String(format!("{}:{}", text(), to_text(arg(args, 0, name)?))),
        "markdown" => styled(&text(), Style::Github),
        "html" => styled(&text(), Style::Html),
        "plain" => styled(&text(), Style::Plain),
        "slack" => styled(&text(), Style::Slack),
        "jira" => styled(&text(), Style::Jira),
        "reddit" => styled(&text(), Style::Reddit),
        "discord" => styled(&text(), Style::Discord),
        // Confluence's storage format: HTML written as XML
        "storage" => Value::String(
            render(&text(), Style::Html)
                .replace("<br>", "<br />")
                .replace("<hr>", "<hr />"),
        ),
        "plus" => {
            number(to_f64(&input).unwrap_or(0.0) + to_f64(arg(args, 0, name)?).unwrap_or(0.0))
        }
        "escape_html" => Value::String(escape_html(&text())),
        "place" => Value::String(place_media(
            &text(),
            &to_text(arg(args, 0, name)?),
            &to_text(args.get(1).unwrap_or(&Value::Null)),
        )),
        "strip_media" => Value::String(place_media(&text(), "", "")),
        "list" => Value::Array(list_of(&input)),
        "split" => {
            let sep = to_text(arg(args, 0, name)?);
            Value::Array(
                text()
                    .split(sep.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Value::String(s.into()))
                    .collect(),
            )
        }
        "join" => {
            let sep = to_text(arg(args, 0, name)?);
            Value::String(
                list_of(&input)
                    .iter()
                    .map(to_text)
                    .collect::<Vec<_>>()
                    .join(&sep),
            )
        }
        "first" => list_of(&input).into_iter().next().unwrap_or(Value::Null),
        "last" => list_of(&input).pop().unwrap_or(Value::Null),
        "get" => at(&input, &to_text(arg(args, 0, name)?))
            .cloned()
            .unwrap_or(Value::Null),
        "map" => {
            let key = to_text(arg(args, 0, name)?);
            Value::Array(
                list_of(&input)
                    .iter()
                    .map(|i| at(i, &key).cloned().unwrap_or(Value::Null))
                    .filter(truthy)
                    .collect(),
            )
        }
        "where" => {
            let key = to_text(arg(args, 0, name)?);
            let want = arg(args, 1, name)?;
            Value::Array(
                list_of(&input)
                    .into_iter()
                    .filter(|i| at(i, &key).is_some_and(|v| same(v, want)))
                    .collect(),
            )
        }
        "or" => {
            if truthy(&input) {
                input
            } else {
                arg(args, 0, name)?.clone()
            }
        }
        "and" => Value::Bool(truthy(&input) && truthy(arg(args, 0, name)?)),
        "not" => Value::Bool(!truthy(&input)),
        "eq" => Value::Bool(same(&input, arg(args, 0, name)?)),
        "ne" => Value::Bool(!same(&input, arg(args, 0, name)?)),
        "lt" | "gt" => {
            let (a, b) = (
                to_f64(&input).unwrap_or(0.0),
                to_f64(arg(args, 0, name)?).unwrap_or(0.0),
            );
            Value::Bool(if name == "lt" { a < b } else { a > b })
        }
        "int" => to_f64(&input)
            .map(|n| number(n.trunc()))
            .unwrap_or(Value::Null),
        "string" => Value::String(text()),
        "trim" => Value::String(text().trim().to_string()),
        "lower" => Value::String(text().to_lowercase()),
        "upper" => Value::String(text().to_uppercase()),
        "size" => Value::from(match &input {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            other => to_text(other).chars().count(),
        }),
        "max" => {
            let n = to_f64(arg(args, 0, name)?).unwrap_or(0.0).max(1.0) as usize;
            let t = text();
            if t.chars().count() <= n {
                Value::String(t)
            } else {
                let mut cut: String = t.chars().take(n.saturating_sub(1)).collect();
                cut.push('…');
                Value::String(cut)
            }
        }
        "wrap" => {
            if truthy(&input) {
                Value::String(format!(
                    "{}{}{}",
                    to_text(arg(args, 0, name)?),
                    text(),
                    to_text(args.get(1).unwrap_or(&Value::Null))
                ))
            } else {
                Value::String(String::new())
            }
        }
        "append" => Value::String(format!("{}{}", text(), to_text(arg(args, 0, name)?))),
        "merged" => merge(&input, &to_text(arg(args, 0, name)?), args.get(1), scope),
        "numbers" => Value::Array(
            list_of(&input)
                .iter()
                .map(|v| to_f64(v).map(number).unwrap_or_else(|| v.clone()))
                .collect(),
        ),
        "among" => {
            // the items whose `key` is one of the values (names to ids: labels picked by name)
            let key = to_text(arg(args, 0, name)?);
            let wanted: Vec<String> = list_of(arg(args, 1, name)?)
                .iter()
                .map(|v| to_text(v).to_lowercase())
                .collect();
            Value::Array(
                list_of(&input)
                    .into_iter()
                    .filter(|i| {
                        at(i, &key).is_some_and(|v| wanted.contains(&to_text(v).to_lowercase()))
                    })
                    .collect(),
            )
        }
        "contains" => Value::Bool(
            text()
                .to_lowercase()
                .contains(&to_text(arg(args, 0, name)?).to_lowercase()),
        ),
        "around" => {
            // each item with a text before and after it, joined (`'a' AND 'b'`)
            let (before, after) = (
                to_text(arg(args, 0, name)?),
                to_text(args.get(1).unwrap_or(&Value::Null)),
            );
            let sep = to_text(args.get(2).unwrap_or(&Value::Null));
            Value::String(
                list_of(&input)
                    .iter()
                    .map(|v| format!("{before}{}{after}", to_text(v)))
                    .collect::<Vec<_>>()
                    .join(&sep),
            )
        }
        "replace" => Value::String(text().replace(
            &to_text(arg(args, 0, name)?),
            &to_text(args.get(1).unwrap_or(&Value::Null)),
        )),
        "only_if" => {
            if truthy(arg(args, 0, name)?) {
                input
            } else {
                Value::Null
            }
        }
        "flag" => Value::Bool(matches!(
            text().trim().to_lowercase().as_str(),
            "yes" | "true" | "1" | "on" | "y" | "x" | "✓"
        )),
        "digits" => Value::String(
            text()
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(char::is_ascii_digit)
                .collect(),
        ),
        "attach" => {
            // the uploads' snippets where the text has a place for them, the rest below it
            let uploads = list_of(arg(args, 0, name)?);
            let key = to_text(arg(args, 1, name)?);
            let snippet = |kind: &str| {
                uploads
                    .iter()
                    .find(|u| u.get("kind").map(to_text).as_deref() == Some(kind))
                    .and_then(|u| at(u, &key))
                    .map(to_text)
                    .unwrap_or_default()
            };
            let t = text();
            let (has_shot, has_rec) = crate::payload::media_places(&t);
            let mut out = place_media(&t, &snippet("screenshot"), &snippet("recording"));
            for u in &uploads {
                let kind = u.get("kind").map(to_text).unwrap_or_default();
                if (kind == "screenshot" && has_shot) || (kind == "recording" && has_rec) {
                    continue;
                }
                let s = at(u, &key).map(to_text).unwrap_or_default();
                if s.trim().is_empty() {
                    continue;
                }
                if !out.trim().is_empty() {
                    out.push_str("\n\n");
                }
                out.push_str(&s);
            }
            Value::String(out)
        }
        other => return err(format!("there is no filter \"{other}\"")),
    })
}

/// Fill a JSON body: every string is a template. A lone `{{ … }}` keeps its value's type; a key
/// whose value comes out empty is left out; an object in a list with `"$when"` is kept only when
/// that comes out as something (and loses the key).
pub fn fill_json(v: &Value, scope: &Value) -> Result<Value, ExprError> {
    Ok(match v {
        Value::String(s) => eval_str(s, scope)?,
        Value::Array(items) => {
            let mut out = Vec::new();
            for item in items {
                if let Value::Object(o) = item {
                    if let Some(Value::String(each)) = o.get("$each") {
                        // the object once for each item of a list, read as `{{each}}`
                        let mut o = o.clone();
                        o.remove("$each");
                        let list = match eval_str(each, scope)? {
                            Value::Array(a) => a,
                            Value::Null => Vec::new(),
                            v => vec![v],
                        };
                        for e in list {
                            let mut s = scope.clone();
                            s["each"] = e;
                            out.push(fill_json(&Value::Object(o.clone()), &s)?);
                        }
                        continue;
                    }
                    if let Some(w) = o.get("$when") {
                        let keep = match w {
                            Value::String(s) => truthy(&eval_str(s, scope)?),
                            other => truthy(other),
                        };
                        if !keep {
                            continue;
                        }
                        let mut o = o.clone();
                        o.remove("$when");
                        out.push(fill_json(&Value::Object(o), scope)?);
                        continue;
                    }
                }
                out.push(fill_json(item, scope)?);
            }
            Value::Array(out)
        }
        Value::Object(o) => {
            // `{"$json": …}` is that value written as JSON text (monday.com's column values)
            if let (1, Some(inner)) = (o.len(), o.get("$json")) {
                return Ok(Value::String(fill_json(inner, scope)?.to_string()));
            }
            let mut out = Map::new();
            for (k, item) in o {
                if k == "$when" {
                    continue;
                }
                // a key may be a template too (a column's id read from an earlier answer)
                let k = if k.contains("{{") {
                    let key = text_str(k, scope)?;
                    if key.trim().is_empty() {
                        continue;
                    }
                    key
                } else {
                    k.clone()
                };
                // an object with its own "$when" is left out when that comes out as nothing
                if let Value::Object(inner) = item {
                    if let Some(Value::String(w)) = inner.get("$when") {
                        if !truthy(&eval_str(w, scope)?) {
                            continue;
                        }
                    }
                }
                let filled = fill_json(item, scope)?;
                let from_template = matches!(item, Value::String(s) if s.contains("{{"));
                let empty = match &filled {
                    Value::Null => true,
                    Value::String(s) => s.is_empty(),
                    Value::Array(a) => a.is_empty(),
                    _ => false,
                };
                if from_template && empty {
                    continue;
                }
                out.insert(k, filled);
            }
            Value::Object(out)
        }
        other => other.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scope() -> Value {
        json!({
            "settings": {"server": "https://gitlab.example"},
            "field": {"title": "Crash *now*", "labels": "a, b, A", "empty": "  ", "count": "2"},
            "update_mode": {"labels": "add", "count": "increment", "title": "append"},
            "vars": {"app.title": "Editor"},
            "steps": {"up": [{"kind":"screenshot","markdown":"![s](/u/1)"},{"kind":"zip","markdown":"[z](/u/2)"}]},
            "text": "Look: {{capture.screenshot}}"
        })
    }

    #[test]
    fn text_and_typed_values() {
        let s = scope();
        assert_eq!(
            text_str("{{settings.server}}/api/v4", &s).unwrap(),
            "https://gitlab.example/api/v4"
        );
        assert_eq!(
            eval_str("{{field.labels | list}}", &s).unwrap(),
            json!(["a", "b"])
        );
        assert_eq!(
            text_str("{{ field.labels | list | join(';') }}", &s).unwrap(),
            "a;b"
        );
        assert_eq!(eval_str("{{ 3 }}", &s).unwrap(), json!(3));
        assert_eq!(text_str("x{{nothing.here}}y", &s).unwrap(), "xy");
        assert_eq!(text_str("{{vars.app.title}}", &s).unwrap(), "Editor");
        assert_eq!(
            text_str("{{field.title | url}}", &s).unwrap(),
            "Crash%20%2Anow%2A"
        );
        assert_eq!(
            text_str("{{field.title | json}}", &s).unwrap(),
            "\"Crash *now*\""
        );
        assert_eq!(
            text_str("{{field.title | plain}}", &s).unwrap(),
            "Crash now"
        );
        assert_eq!(
            text_str("{{field.title | html}}", &s).unwrap(),
            "<p>Crash <i>now</i></p>"
        );
        assert_eq!(
            text_str("{{ 'u' | pair('p') | base64 }}", &s).unwrap(),
            STANDARD.encode("u:p")
        );
    }

    #[test]
    fn choices_lists_and_media_places() {
        let s = scope();
        assert_eq!(
            text_str(
                "{{ text | place((steps.up | where('kind', 'screenshot') | first | get('markdown')), '') }}",
                &s
            )
            .unwrap(),
            "Look: ![s](/u/1)"
        );
        assert_eq!(
            text_str("{{ steps.up | map('markdown') | join('\\n') }}", &s).unwrap(),
            "![s](/u/1)\n[z](/u/2)"
        );
        assert_eq!(
            eval_str("{{ field.empty | or('none') }}", &s).unwrap(),
            json!("none")
        );
        assert_eq!(
            eval_str("{{ field.title | eq('Crash *now*') }}", &s).unwrap(),
            json!(true)
        );
        assert_eq!(
            eval_str("{{ field.count | gt(1) }}", &s).unwrap(),
            json!(true)
        );
        assert_eq!(
            eval_str("{{ field.empty | not }}", &s).unwrap(),
            json!(true)
        );
        assert_eq!(
            text_str("{{ field.empty | wrap('<', '>') }}", &s).unwrap(),
            ""
        );
        assert_eq!(
            text_str("{{ field.count | wrap('<', '>') }}", &s).unwrap(),
            "<2>"
        );
        assert_eq!(text_str("{{ 'abcdef' | max(4) }}", &s).unwrap(), "abc…");
    }

    #[test]
    fn attach_places_uploads_and_lists_the_rest() {
        let s = scope();
        assert_eq!(
            text_str("{{ text | attach(steps.up, 'markdown') }}", &s).unwrap(),
            "Look: ![s](/u/1)\n\n[z](/u/2)"
        );
        assert_eq!(
            text_str("{{ 'Plain' | attach(steps.up, 'markdown') }}", &s).unwrap(),
            "Plain\n\n![s](/u/1)\n\n[z](/u/2)"
        );
        assert_eq!(
            text_str("{{ '' | attach(steps.up, 'markdown') }}", &s).unwrap(),
            "![s](/u/1)\n\n[z](/u/2)"
        );
    }

    #[test]
    fn merged_follows_the_update_mode() {
        let s = scope();
        assert_eq!(
            eval_str("{{ 'b, c' | merged('labels') }}", &s).unwrap(),
            json!(["b", "c", "a"])
        );
        assert_eq!(eval_str("{{ 5 | merged('count') }}", &s).unwrap(), json!(7));
        assert_eq!(
            eval_str("{{ 'Old' | merged('title') }}", &s).unwrap(),
            json!("Old\n\nCrash *now*")
        );
        // nothing new: the old value stays
        assert_eq!(
            eval_str("{{ 'Old' | merged('empty') }}", &s).unwrap(),
            json!("Old")
        );
        // the new value made ready for the service
        assert_eq!(
            eval_str("{{ 'Old' | merged('title', (field.title | plain)) }}", &s).unwrap(),
            json!("Old\n\nCrash now")
        );
        // filled only if empty (#126)
        let mut only = s.clone();
        only["update_mode"]["title"] = json!("if_empty");
        assert_eq!(
            eval_str("{{ 'Old' | merged('title') }}", &only).unwrap(),
            json!("Old")
        );
        assert_eq!(
            eval_str("{{ '' | merged('title') }}", &only).unwrap(),
            json!("Crash *now*")
        );
        assert_eq!(text_str("{{ '#12 x' | digits }}", &s).unwrap(), "12");
        assert_eq!(eval_str("{{ 'Yes' | flag }}", &s).unwrap(), json!(true));
        assert_eq!(eval_str("{{ 'no' | flag }}", &s).unwrap(), json!(false));
        assert_eq!(
            eval_str("{{ 'a' | only_if(false) }}", &s).unwrap(),
            json!(null)
        );
        assert_eq!(eval_str("{{ 4 | plus(1) }}", &s).unwrap(), json!(5));
        assert_eq!(
            text_str("{{ 'a\nb' | storage }}", &s).unwrap(),
            "<p>a<br />b</p>"
        );
        assert_eq!(
            text_str(
                "{{ field.labels | list | around(\" AND T CONTAINS '\", \"'\") }}",
                &s
            )
            .unwrap(),
            " AND T CONTAINS 'a' AND T CONTAINS 'b'"
        );
        assert_eq!(
            text_str("{{ \"it's\" | replace(\"'\", \"''\") }}", &s).unwrap(),
            "it''s"
        );
        assert_eq!(
            eval_str(
                "{{ steps.up | among('kind', 'ZIP, x') | map('markdown') }}",
                &s
            )
            .unwrap(),
            json!(["[z](/u/2)"])
        );
        assert_eq!(
            fill_json(&json!({"a": {"$when": "{{field.empty}}", "b": 1}, "c": {"$when": "{{field.title}}", "d": 2}}), &s).unwrap(),
            json!({"c": {"d": 2}})
        );
        assert_eq!(
            fill_json(&json!({"v": {"$json": {"{{field.count}}": {"label": "{{field.title}}"}, "{{field.empty | trim}}": 1}}}), &s).unwrap(),
            json!({"v": "{\"2\":{\"label\":\"Crash *now*\"}}"})
        );
        let each = json!([{"$each": "{{steps.up}}", "op": "add", "url": "{{each.markdown}}"}]);
        assert_eq!(
            fill_json(&each, &s).unwrap(),
            json!([{"op": "add", "url": "![s](/u/1)"}, {"op": "add", "url": "[z](/u/2)"}])
        );
    }

    #[test]
    fn json_bodies_keep_types_and_drop_what_is_empty() {
        let s = scope();
        let body = json!({
            "title": "{{field.title}}",
            "labels": "{{field.labels | list}}",
            "gone": "{{field.empty | trim}}",
            "kept": "",
            "ops": [
                {"$when": "{{field.empty | trim}}", "op": "add"},
                {"$when": "{{field.title}}", "op": "add", "value": "{{field.title}}"}
            ]
        });
        assert_eq!(
            fill_json(&body, &s).unwrap(),
            json!({
                "title": "Crash *now*",
                "labels": ["a", "b"],
                "kept": "",
                "ops": [{"op": "add", "value": "Crash *now*"}]
            })
        );
    }

    #[test]
    fn a_space_of_several_bytes_is_skipped_whole() {
        // a non-breaking space after `{{` used to cut a character in two and panic
        let _ = Template::parse("{{\u{a0}answer.name}}");
        let _ = Template::parse("{{ answer.name\u{3000}}}");
    }

    #[test]
    fn mistakes_are_named() {
        for bad in [
            "{{ x | nope }}",
            "{{ x ",
            "{{ 'open }}",
            "{{ x | join( }}",
            "{{ (x }}",
            "{{ x y }}",
        ] {
            assert!(Template::parse(bad).is_err(), "{bad}");
        }
        // a filter missing its value fails when it runs
        assert!(text_str("{{ x | join }}", &scope()).is_err());
        let t = Template::parse("{{a.b | where('k', c.d)}} {{e}}").unwrap();
        assert_eq!(t.paths(), vec!["a.b", "c.d", "e"]);
        assert_eq!(t.filters(), vec!["where"]);
        // braces inside quotes do not close the place
        assert_eq!(text_str("{{ '}}' }}", &scope()).unwrap(), "}}");
    }
}
