use serde::{Deserialize, Serialize};

/// Files bigger than this are not read unless the rule raises its own limit.
pub const DEFAULT_MAX_BYTES: u64 = 1024 * 1024;
/// No rule may read more than this, whatever it says.
pub const HARD_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Which part of a file a rule reads when the file is bigger than its size limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadMode {
    /// The first lines. A log read from the top.
    Head,
    /// The last lines. A log read from the bottom, where the latest entries are.
    Tail,
}

fn default_max_bytes() -> u64 {
    DEFAULT_MAX_BYTES
}

/// When several files match a rule's file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Several {
    /// The one changed last (the latest log).
    #[default]
    Newest,
    /// All of them: values are joined, and every one is added to the files.
    All,
}

/// Which of the places a value is found in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    #[default]
    First,
    Last,
    /// Every one, joined with ", ".
    All,
}

/// How a value is found. A file is read as text, whatever its kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", from = "FindFile")]
pub enum Find {
    /// Chosen by selecting the value in a file: in each line that has `lines_with` (every line
    /// when it is empty), from right after that text, or from the start of the line with
    /// `from_line_start`, up to `stop` (the end of the line when there is none). A line where
    /// `stop` does not come after the start gives nothing. Case counts, as selected. `then`: more
    /// parts, each found after the one before it and joined to it, such as ffmpeg's
    /// `Stream #0:1: Audio: aac…` and the `encoder : Lavc58…` a few lines below.
    Pick {
        #[serde(default)]
        lines_with: String,
        #[serde(default, skip_serializing_if = "is_false")]
        from_line_start: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stop: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Next>,
    },
    /// Made from other values, not read from a file: the first choice that fits gives the value,
    /// such as `{stream}_{change}_{shelf}_{config}` when a shelf is found, else
    /// `{stream}_{change}_{config}`. See [`crate::combine`].
    Combine { choices: Vec<Choice> },
    /// A way of finding a value that CargoFrame dropped in 0.9.0 (a key of a JSON file, the text
    /// after a name…): it finds nothing until the value is selected again. `was` says what it was.
    Retired { was: String },
}

/// Every way a value was ever found, as written in a file, made into a [`Find`] when read.
/// Before 0.5.0 a value was found after a name (`value_of`), between two texts (`between`), as
/// the line holding a text (`line_with`), or by a rule's own format and query (`advanced`).
/// The two that a selection can say become one; the others are [`Find::Retired`].
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FindFile {
    Pick {
        #[serde(default)]
        lines_with: String,
        #[serde(default)]
        from_line_start: bool,
        #[serde(default)]
        stop: Option<String>,
        #[serde(default)]
        then: Vec<Next>,
    },
    Combine {
        choices: Vec<Choice>,
    },
    Retired {
        was: String,
    },
    ValueOf {
        name: String,
    },
    Between {
        start: String,
        end: Option<String>,
    },
    LineWith {
        text: String,
    },
    Advanced,
}

impl From<FindFile> for Find {
    fn from(f: FindFile) -> Self {
        match f {
            FindFile::Pick {
                lines_with,
                from_line_start,
                stop,
                then,
            } => Find::Pick {
                lines_with,
                from_line_start,
                stop,
                then,
            },
            FindFile::Combine { choices } => Find::Combine { choices },
            FindFile::Retired { was } => Find::Retired { was },
            FindFile::Between { start, end } => Find::Pick {
                lines_with: start,
                from_line_start: false,
                stop: end.filter(|e| !e.is_empty()),
                then: Vec::new(),
            },
            FindFile::LineWith { text } => Find::Pick {
                lines_with: text,
                from_line_start: true,
                stop: None,
                then: Vec::new(),
            },
            FindFile::ValueOf { name } => Find::Retired {
                was: format!("“{name}”"),
            },
            // the rule's own query, put in by [`RuleFile`]
            FindFile::Advanced => Find::Retired { was: String::new() },
        }
    }
}

/// A further part of a picked value: looked for after the part before it, later on the same
/// line (when it has a text to come after) or on the lines below, the first place it is found.
/// When it is not found, the value is the parts found before it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Next {
    /// What goes between the part before and this one: " - ", ", ", a new line…
    pub joined_by: String,
    pub lines_with: String,
    #[serde(skip_serializing_if = "is_false")]
    pub from_line_start: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<String>,
}

/// One way to make a combined value. With no conditions it fits when every value its text names
/// is found; with conditions, when all of them hold (and the text is not empty).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Cond>,
    /// May use any `{variable}`: values from files, the program, the project, the capture.
    pub text: String,
}

/// "{shelf} is found": `value` is a variable's name (`shelf`, `rule.shelf`, braces allowed).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cond {
    pub value: String,
    pub test: CondTest,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CondTest {
    /// Has a value.
    #[default]
    Found,
    /// Has no value.
    Missing,
    /// Is this text (case does not matter).
    Is,
    IsNot,
    /// Has this text in it (case does not matter).
    Contains,
}

impl Find {
    pub fn is_combine(&self) -> bool {
        matches!(self, Find::Combine { .. })
    }
}

/// When several files have the same value (the same key read in several rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Across {
    /// The one in the file changed last.
    #[default]
    Newest,
    /// Every different value, the newest file's first.
    All,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// One value a rule reads, used in text as `{<key>}` (or `{{rule.<key>}}`). The same key may be
/// read in several rules, one per file: `across` says which file wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueStep {
    /// The variable's name: `{<key>}`. Letters, digits, `_` and `-`.
    pub key: String,
    /// What the person calls it ("GPU").
    pub name: String,
    pub find: Find,
    #[serde(default)]
    pub which: Which,
    /// Used when the file or the value is missing.
    #[serde(default)]
    pub fallback: Option<String>,
    /// When several files have this value. Every step of the same key says the same.
    #[serde(default, skip_serializing_if = "is_default")]
    pub across: Across,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// "If this file is found: read these values (and add it to the files)", `rules/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RuleFile")]
pub struct Rule {
    /// What the person calls it ("Machine config").
    pub name: String,
    /// The file to look for: its name or part of it (`system_info`, `.log`), found anywhere in the
    /// project folder; or a path with patterns (`logs/*.log`, `**/app.toml`).
    pub file: String,
    /// When several files match.
    #[serde(skip_serializing_if = "is_default")]
    pub several: Several,
    /// Tick the file (or files) in the window's Files blocks.
    #[serde(skip_serializing_if = "is_default")]
    pub add_to_files: bool,
    /// The values read from the file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ValueStep>,
    /// How the lines of the file write their time (`[YYYY-MM-DD HH:mm:ss]`), so a log viewer that
    /// shows it searches by time with it, with nothing for the person to set. Empty: the viewer
    /// finds the time by itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub log_time: String,
    pub max_bytes: u64,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            name: String::new(),
            file: String::new(),
            several: Several::default(),
            add_to_files: false,
            values: Vec::new(),
            log_time: String::new(),
            max_bytes: DEFAULT_MAX_BYTES,
        }
    }
}

/// A rule as written in a file, of any version. Before 0.3.0 a rule read one value with its own
/// `format` and `query` (a JSON path, a regular expression, a detail of the file…), named by the
/// rule's id; that value is kept, [`Find::Retired`], so it can be selected again.
#[derive(Deserialize)]
#[serde(default)]
struct RuleFile {
    name: String,
    file: String,
    several: Several,
    add_to_files: bool,
    values: Vec<ValueStep>,
    log_time: String,
    #[serde(default = "default_max_bytes")]
    max_bytes: u64,
    format: Option<String>,
    query: String,
    fallback: Option<String>,
}

impl Default for RuleFile {
    fn default() -> Self {
        Self {
            name: String::new(),
            file: String::new(),
            several: Several::default(),
            add_to_files: false,
            values: Vec::new(),
            log_time: String::new(),
            max_bytes: DEFAULT_MAX_BYTES,
            format: None,
            query: String::new(),
            fallback: None,
        }
    }
}

/// The key a rule from before 0.3.0 gives its one value until [`Rule::named`] says its id.
pub const OLD_RULE_KEY: &str = "\u{0}rule";

impl From<RuleFile> for Rule {
    fn from(f: RuleFile) -> Self {
        let mut values = f.values;
        for v in &mut values {
            // a step written `advanced` read the rule's own query
            if matches!(&v.find, Find::Retired { was } if was.is_empty()) {
                v.find = Find::Retired {
                    was: old_query(f.format.as_deref(), &f.query),
                };
            }
        }
        if values.is_empty() && !f.query.trim().is_empty() {
            values.push(ValueStep {
                key: OLD_RULE_KEY.to_string(),
                name: f.name.clone(),
                find: Find::Retired {
                    was: old_query(f.format.as_deref(), &f.query),
                },
                which: Which::First,
                fallback: f.fallback,
                across: Across::Newest,
            });
        }
        Rule {
            name: f.name,
            file: f.file,
            several: f.several,
            add_to_files: f.add_to_files,
            values,
            log_time: f.log_time,
            max_bytes: f.max_bytes,
        }
    }
}

fn old_query(format: Option<&str>, query: &str) -> String {
    format!(
        "{} {}",
        format.unwrap_or("json").to_uppercase(),
        query.trim()
    )
}

impl Rule {
    /// The rule read from `rules/<id>.json`: a value from before 0.3.0 takes the rule's id as
    /// its key, as it always did.
    pub fn named(mut self, id: &str) -> Self {
        for v in &mut self.values {
            if v.key == OLD_RULE_KEY {
                v.key = id.to_string();
            }
        }
        self
    }

    /// A rule that reads no file: every value it has is made from other values.
    pub fn only_combines(&self) -> bool {
        !self.values.is_empty() && self.values.iter().all(|v| v.find.is_combine())
    }

    /// The size limit actually applied.
    pub fn byte_limit(&self) -> u64 {
        self.max_bytes.clamp(1, HARD_MAX_BYTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Rule {
        serde_json::from_str::<Rule>(json).unwrap().named("version")
    }

    #[test]
    fn values_found_before_0_5_0_become_a_selection_or_are_kept_to_select_again() {
        let r = read(
            r#"{"name":"Machine","file":"system_info.txt","values":[
              {"key":"gpu","name":"GPU","find":{"type":"between","start":"GPU:","end":null}},
              {"key":"line","name":"Line","find":{"type":"line_with","text":"error"}},
              {"key":"ver","name":"Version","find":{"type":"value_of","name":"version"}}]}"#,
        );
        assert_eq!(
            r.values[0].find,
            Find::Pick {
                lines_with: "GPU:".into(),
                from_line_start: false,
                stop: None,
                then: vec![]
            }
        );
        assert!(matches!(
            &r.values[1].find,
            Find::Pick {
                from_line_start: true,
                ..
            }
        ));
        assert_eq!(
            r.values[2].find,
            Find::Retired {
                was: "“version”".into()
            }
        );
        // written again, only today's shapes are in it
        let text = serde_json::to_string(&r).unwrap();
        assert!(
            !text.contains("between") && !text.contains("value_of"),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<Rule>(&text).unwrap(), r);
    }

    #[test]
    fn a_rule_from_before_0_3_0_keeps_its_value_named_by_its_id_to_select_again() {
        let r = read(
            r#"{"name":"Version","file":"package.json","format":"json","query":"version","fallback":"?"}"#,
        );
        assert_eq!(r.values.len(), 1);
        assert_eq!(r.values[0].key, "version");
        assert_eq!(r.values[0].fallback.as_deref(), Some("?"));
        assert_eq!(
            r.values[0].find,
            Find::Retired {
                was: "JSON version".into()
            }
        );
        let text = serde_json::to_string(&r).unwrap();
        assert!(
            !text.contains("query") && !text.contains("format"),
            "{text}"
        );
    }
}
