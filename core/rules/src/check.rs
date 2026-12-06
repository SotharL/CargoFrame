//! Check a rule as it is saved, without reading any file. Returns what to change, in words.

use crate::model::Rule;
use cargoframe_i18n::{t, tf};

/// A variable name: letters, digits, `_` and `-`.
pub fn key_ok(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The rule has a name, a file it may read, and values (or files to add, or a time format), each
/// with a name, a variable name a text can use, and a way to find it.
pub fn check(rule: &Rule) -> Result<(), String> {
    if rule.name.trim().is_empty() {
        return Err(t("Give it a name").into());
    }
    if rule.log_time.chars().count() > 120 {
        return Err(t("The time format of its lines is too long").into());
    }
    // a rule whose values are all made from other values reads no file
    if !(rule.only_combines() && rule.file.trim().is_empty()) && !crate::run::pattern_ok(&rule.file)
    {
        return Err(
            t("Write the file's name or part of it (system_info, .log), or a path inside the project folder (config/*.toml)")
                .into(),
        );
    }
    if rule.values.is_empty() && !rule.add_to_files && rule.log_time.trim().is_empty() {
        return Err(
            t("Add a value to read, tick \u{201c}Add it to the files\u{201d}, or say how its lines write their time")
                .into(),
        );
    }
    let mut keys = std::collections::BTreeSet::new();
    for step in &rule.values {
        // a value from before 0.5.0 says first that it is to be selected again
        if let crate::Find::Retired { was } = &step.find {
            return Err(crate::find::retired(was));
        }
        let name = if step.name.trim().is_empty() {
            step.key.as_str()
        } else {
            step.name.trim()
        };
        if step.name.trim().is_empty() {
            return Err(t("Give each value a name").into());
        }
        if !key_ok(&step.key) {
            return Err(tf(
                "\u{201c}{name}\u{201d}: its variable name may only have letters, digits, _ and -",
                &[("name", &name)],
            ));
        }
        // `{key}` must read as a value in a text: not Jira's own `{code}`, not a number
        if !cargoframe_context::template::short_name_ok(&step.key) {
            return Err(tf(
                "\u{201c}{name}\u{201d}: pick another name, {var} is kept for Jira's formatting or is only digits",
                &[("name", &name), ("var", &format!("{{{}}}", step.key))],
            ));
        }
        if !keys.insert(step.key.as_str()) {
            return Err(tf(
                "Two values are called {var}",
                &[("var", &format!("{{{}}}", step.key))],
            ));
        }
        crate::find::check(&step.find).map_err(|e| format!("\u{201c}{name}\u{201d}: {e}"))?;
    }
    Ok(())
}
