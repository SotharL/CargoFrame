//! Find a rule's file safely and run every rule.

use crate::error::RuleError;
use crate::find;
use crate::model::{Across, ReadMode, Rule, Several, Which};
use cargoframe_context::glob;
use cargoframe_i18n::t;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Reading the project's files, behind a trait so tests (and the app, if it ever needs a
/// different source) can stand in.
pub trait ProjectFiles {
    /// The text of the first file under `root` that matches `pattern`, reading at most
    /// `limit` bytes: of a file over the limit, its first or last whole lines that fit.
    fn read(
        &self,
        root: &Path,
        pattern: &str,
        limit: u64,
        mode: ReadMode,
    ) -> Result<String, RuleError>;

    /// The path (relative to `root`) of the file `pattern` means. A source that cannot look
    /// takes the pattern for the file.
    fn locate(&self, _root: &Path, pattern: &str) -> Result<String, RuleError> {
        Ok(pattern.trim().to_string())
    }

    /// Every file `pattern` means, relative to `root`, the newest first.
    fn locate_all(&self, root: &Path, pattern: &str) -> Result<Vec<String>, RuleError> {
        self.locate(root, pattern).map(|f| vec![f])
    }

    /// When the file at `rel` (relative to `root`) was last changed, for "the newest file has
    /// it". A source that cannot tell says nothing, and the rules' order decides.
    fn modified(&self, _root: &Path, _rel: &str) -> Option<std::time::SystemTime> {
        None
    }
}

/// The real file system.
pub struct FsFiles;

const MAX_DEPTH: usize = 8;
const MAX_VISITED: usize = 50_000;
const SKIPPED_DIRS: [&str; 2] = [".git", "node_modules"];

pub(crate) fn pattern_ok(p: &str) -> bool {
    let p = p.trim();
    !p.is_empty()
        && !p.contains('\0')
        && !p.starts_with(['/', '\\'])
        && !p.contains(':')
        && !p.split(['/', '\\']).any(|part| part == "..")
}

fn has_wildcard(p: &str) -> bool {
    p.contains(['*', '?'])
}

fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    pattern: &str,
    visited: &mut usize,
    out: &mut Vec<String>,
) {
    if depth > MAX_DEPTH || *visited >= MAX_VISITED {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        *visited += 1;
        if *visited >= MAX_VISITED {
            return;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        let path = entry.path();
        if kind.is_dir() {
            if SKIPPED_DIRS.iter().any(|s| name == *s) {
                continue;
            }
            walk(root, &path, depth + 1, pattern, visited, out);
        } else if kind.is_file() || kind.is_symlink() {
            if let Ok(rel) = path.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if glob::matches(pattern, &rel, cfg!(windows)) {
                    out.push(rel);
                }
            }
        }
    }
}

/// Every file under `dir` whose name (not its folder) passes `keep`.
fn walk_names(
    root: &Path,
    dir: &Path,
    depth: usize,
    keep: &dyn Fn(&str) -> bool,
    visited: &mut usize,
    out: &mut Vec<String>,
) {
    if depth > MAX_DEPTH || *visited >= MAX_VISITED {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        *visited += 1;
        if *visited >= MAX_VISITED {
            return;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        let path = entry.path();
        if kind.is_dir() {
            if SKIPPED_DIRS.iter().any(|s| name == *s) {
                continue;
            }
            walk_names(root, &path, depth + 1, keep, visited, out);
        } else if (kind.is_file() || kind.is_symlink()) && keep(&name.to_string_lossy()) {
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

/// When a file was last changed, for "the newest".
fn modified(root: &Path, rel: &str) -> std::time::SystemTime {
    fs::metadata(root.join(rel))
        .and_then(|m| m.modified())
        .unwrap_or(std::time::UNIX_EPOCH)
}

/// Every file a rule's `file` means, relative to `root`, the newest first:
///
/// * a path with `*`, `**` or `?` is a pattern (`logs/*.log`); a pattern without a folder
///   (`*.log`) is a name looked for in every folder;
/// * a path with a folder (`config/app.toml`), or a name of a file at the top, is that file;
/// * any other text is a file name, or part of one, looked for in every folder (`system_info`
///   finds `logs/system_info.txt`); names that are exactly it come before names that hold it.
fn find_all(root: &Path, pattern: &str) -> Result<Vec<String>, RuleError> {
    let pattern = pattern.trim();
    if !pattern_ok(pattern) {
        return Err(RuleError::BadFile);
    }
    let mut found = Vec::new();
    let mut visited = 0;
    if has_wildcard(pattern) && !pattern.contains(['/', '\\']) {
        // `*.log`: a name, in every folder
        let insensitive = cfg!(windows);
        walk_names(
            root,
            root,
            0,
            &|n| glob::matches(pattern, n, insensitive),
            &mut visited,
            &mut found,
        );
    } else if has_wildcard(pattern) {
        walk(root, root, 0, pattern, &mut visited, &mut found);
    } else if pattern.contains(['/', '\\']) || root.join(pattern).is_file() {
        if root.join(pattern).exists() {
            found.push(pattern.replace('\\', "/"));
        }
    } else {
        let wanted = pattern.to_lowercase();
        walk_names(
            root,
            root,
            0,
            &|n| n.to_lowercase() == wanted,
            &mut visited,
            &mut found,
        );
        if found.is_empty() {
            visited = 0;
            walk_names(
                root,
                root,
                0,
                &|n| n.to_lowercase().contains(&wanted),
                &mut visited,
                &mut found,
            );
        }
    }
    if found.is_empty() {
        return Err(RuleError::FileNotFound(pattern.to_string()));
    }
    // the newest first; the same age in alphabetical order
    found.sort();
    // each file's time asked once, not at every comparison
    found.sort_by_cached_key(|rel| std::cmp::Reverse(modified(root, rel)));
    Ok(found)
}

/// The file a pattern means, relative to `root`: the first match in alphabetical order for a
/// pattern (as before 0.3.0), the newest for a name.
fn find(root: &Path, pattern: &str) -> Result<String, RuleError> {
    let mut all = find_all(root, pattern)?;
    if has_wildcard(pattern.trim()) {
        all.sort();
    }
    Ok(all.swap_remove(0))
}

impl ProjectFiles for FsFiles {
    fn read(
        &self,
        root: &Path,
        pattern: &str,
        limit: u64,
        mode: ReadMode,
    ) -> Result<String, RuleError> {
        // a file already found (its name may hold a `:`, as a log named by its time does) is
        // read as it is; `read_inside` still keeps it inside the folder
        let at = root.join(pattern);
        if at.is_file() {
            return read_inside(root, &at, limit, mode);
        }
        let rel = find(root, pattern)?;
        read_inside(root, &root.join(&rel), limit, mode)
    }

    fn locate(&self, root: &Path, pattern: &str) -> Result<String, RuleError> {
        find(root, pattern)
    }

    fn locate_all(&self, root: &Path, pattern: &str) -> Result<Vec<String>, RuleError> {
        find_all(root, pattern)
    }

    fn modified(&self, root: &Path, rel: &str) -> Option<std::time::SystemTime> {
        fs::metadata(root.join(rel)).and_then(|m| m.modified()).ok()
    }
}

/// `file`, once links are followed, if it is a regular file inside `root`; and what the file
/// system says about it.
fn resolve_inside(root: &Path, file: &Path) -> Result<(PathBuf, fs::Metadata), RuleError> {
    let unreadable = |e: std::io::Error| RuleError::Unreadable(e.to_string());
    let root: PathBuf = root.canonicalize().map_err(unreadable)?;
    let real = file.canonicalize().map_err(unreadable)?;
    if !real.starts_with(&root) {
        return Err(RuleError::Unreadable(
            t("the file is a link that leads outside the project folder").into(),
        ));
    }
    let meta = fs::metadata(&real).map_err(unreadable)?;
    if !meta.is_file() {
        return Err(RuleError::Unreadable(t("not a regular file").into()));
    }
    Ok((real, meta))
}

/// Read `file` only if, once links are followed, it is a regular file inside `root`.
fn read_inside(root: &Path, file: &Path, limit: u64, mode: ReadMode) -> Result<String, RuleError> {
    let unreadable = |e: std::io::Error| RuleError::Unreadable(e.to_string());
    let (real, meta) = resolve_inside(root, file)?;
    let too_big = meta.len() > limit;
    let mut handle = fs::File::open(&real).map_err(unreadable)?;
    let mut bytes = Vec::new();
    if too_big && mode == ReadMode::Tail {
        // The last `limit` bytes, from the first whole line in them.
        handle
            .seek(SeekFrom::Start(meta.len() - limit))
            .map_err(unreadable)?;
        handle
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        if let Some(newline) = bytes.iter().position(|b| *b == b'\n') {
            bytes.drain(..=newline);
        }
    } else {
        handle
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        if bytes.len() as u64 > limit {
            // The first `limit` bytes, to the end of the last whole line in them.
            bytes.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            if let Some(newline) = bytes.iter().rposition(|b| *b == b'\n') {
                bytes.truncate(newline + 1);
            }
        }
    }
    if bytes.contains(&0) {
        return Err(RuleError::Unreadable(
            t("it looks like a binary file").into(),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

/// What one rule gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The value to use for `{{rule.<id>}}`, if there is one (including a fallback).
    pub value: Option<String>,
    /// Why the rule found nothing, if it did not. Present even when a fallback was used.
    pub problem: Option<String>,
    pub used_fallback: bool,
}

/// What running the rules gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// By value key (`{{rule.<key>}}`).
    pub values: BTreeMap<String, Outcome>,
    /// The rule each value belongs to.
    pub owners: BTreeMap<String, String>,
    /// The files to tick in the window's Files blocks, relative to the project folder.
    pub files: Vec<String>,
    /// The files each rule found, by rule id.
    pub found: BTreeMap<String, Vec<String>>,
    /// The file each value was read from, by value key, when it was read from one.
    pub sources: BTreeMap<String, String>,
}

/// What one rule found for one value, before the files that have the same value are compared.
struct Candidate {
    rule: String,
    file: Option<String>,
    modified: Option<std::time::SystemTime>,
    result: Result<String, RuleError>,
    fallback: Option<String>,
    across: Across,
}

/// The value of a key read in several rules: the newest file's, or every different value. One
/// that no file has gives the first problem met, and the first fallback.
fn settle(key: &str, found: Vec<Candidate>, report: &mut Report) {
    let fallback = found.iter().find_map(|c| c.fallback.clone());
    let across = found.first().map_or(Across::Newest, |c| c.across);
    let mut ok: Vec<&Candidate> = found.iter().filter(|c| c.result.is_ok()).collect();
    // the newest first; files the source cannot date keep the rules' order, after the dated ones
    ok.sort_by_key(|c| std::cmp::Reverse(c.modified));
    let Some(winner) = ok.first() else {
        let first = found.into_iter().next();
        if let Some(c) = first {
            report.owners.insert(key.to_string(), c.rule.clone());
            report
                .values
                .insert(key.to_string(), outcome(c.result, &fallback));
        }
        return;
    };
    let value = match across {
        Across::Newest => winner.result.clone().unwrap_or_default(),
        Across::All => {
            let mut seen: Vec<String> = Vec::new();
            for c in &ok {
                if let Ok(v) = &c.result {
                    if !seen.contains(v) {
                        seen.push(v.clone());
                    }
                }
            }
            seen.join(", ")
        }
    };
    report.owners.insert(key.to_string(), winner.rule.clone());
    if let Some(f) = &winner.file {
        report.sources.insert(key.to_string(), f.clone());
    }
    report
        .values
        .insert(key.to_string(), outcome(Ok(value), &None));
}

fn outcome(result: Result<String, RuleError>, fallback: &Option<String>) -> Outcome {
    match result {
        Ok(value) => Outcome {
            value: Some(value),
            problem: None,
            used_fallback: false,
        },
        Err(e) => Outcome {
            value: fallback.clone(),
            problem: Some(e.to_string()),
            used_fallback: fallback.is_some(),
        },
    }
}

/// Run every rule against the project folder: find its file (or files), read each of its values,
/// and note the files to add. One failing rule or value never stops the others.
pub fn run_rules<'a>(
    rules: impl IntoIterator<Item = (&'a str, &'a Rule)>,
    project: Option<&Path>,
    files: &dyn ProjectFiles,
) -> Report {
    let mut report = Report::default();
    // what each rule found for each value, in the rules' order, compared once all are read
    let mut candidates: Vec<(String, Vec<Candidate>)> = Vec::new();
    // Rules that read the same part of the same file share one read.
    let mut cache: BTreeMap<(String, u64, u8), Result<String, RuleError>> = BTreeMap::new();
    for (id, rule) in rules {
        // values made from other values are made afterwards, by `combine_values`
        let steps: Vec<_> = rule
            .values
            .iter()
            .filter(|s| !s.find.is_combine())
            .collect();
        if rule.only_combines() && rule.file.trim().is_empty() {
            continue;
        }
        let located = match project {
            None => Err(RuleError::NoProject),
            Some(root) => files.locate_all(root, &rule.file),
        };
        let chosen: Vec<String> = match &located {
            Ok(all) => match rule.several {
                Several::Newest => all.iter().take(1).cloned().collect(),
                Several::All => all.iter().take(MAX_FILES).cloned().collect(),
            },
            Err(_) => Vec::new(),
        };
        report.found.insert(id.to_string(), chosen.clone());
        if rule.add_to_files {
            for f in &chosen {
                if !report.files.contains(f) {
                    report.files.push(f.clone());
                }
            }
        }
        // each file is read once, from the end when only the last value is wanted
        let wants_tail = !steps.is_empty() && steps.iter().all(|s| s.which == Which::Last);
        let mode = if wants_tail {
            ReadMode::Tail
        } else {
            ReadMode::Head
        };
        let texts: Vec<(String, Result<String, RuleError>)> = match project {
            Some(root) if !steps.is_empty() => chosen
                .iter()
                .map(|f| {
                    let key = (f.clone(), rule.byte_limit(), mode as u8);
                    let text = cache
                        .entry(key)
                        .or_insert_with(|| files.read(root, f, rule.byte_limit(), mode))
                        .clone();
                    (f.clone(), text)
                })
                .collect(),
            _ => Vec::new(),
        };
        for step in steps {
            let result = match (&located, texts.is_empty()) {
                (Err(e), _) => Err(e.clone()),
                (Ok(_), true) => Err(RuleError::NoProject),
                (Ok(_), false) => {
                    let mut all = Vec::new();
                    let mut problem = None;
                    for (_, text) in &texts {
                        match text {
                            Ok(t) => match find::all(&step.find, t) {
                                Ok(mut v) => all.append(&mut v),
                                Err(e) => problem = Some(e),
                            },
                            Err(e) => problem = Some(e.clone()),
                        }
                    }
                    match (all.is_empty(), problem) {
                        (true, Some(e)) => Err(e),
                        _ => find::pick(all, step.which),
                    }
                }
            };
            let file = chosen.first().cloned();
            let modified = match (project, &file) {
                (Some(root), Some(f)) => files.modified(root, f),
                _ => None,
            };
            let candidate = Candidate {
                rule: id.to_string(),
                file,
                modified,
                result,
                fallback: step.fallback.clone(),
                across: step.across,
            };
            match candidates.iter_mut().find(|(k, _)| *k == step.key) {
                Some((_, list)) => list.push(candidate),
                None => candidates.push((step.key.clone(), vec![candidate])),
            }
        }
    }
    for (key, found) in candidates {
        settle(&key, found, &mut report);
    }
    report
}

/// The most files one rule reads or adds.
const MAX_FILES: usize = 20;

/// Run every rule and give each value. See [`run_rules`] for the files to add.
pub fn run_all<'a>(
    rules: impl IntoIterator<Item = (&'a str, &'a Rule)>,
    project: Option<&Path>,
    files: &dyn ProjectFiles,
) -> BTreeMap<String, Outcome> {
    run_rules(rules, project, files).values
}

/// Which file a rule reads and the start of it, so the settings window can show the person what
/// the rule is looking at while they write it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peek {
    /// The file the rule's pattern means, relative to the project folder.
    pub file: Option<String>,
    /// The first lines of it, if it is text.
    pub excerpt: Option<String>,
}

const PEEK_BYTES: u64 = 4096;
const PEEK_LINES: usize = 12;
const PEEK_LINE_CHARS: usize = 200;

pub fn peek(rule: &Rule, root: &Path, files: &dyn ProjectFiles) -> Peek {
    // the file the rule reads: the newest of its matches
    let located = files
        .locate_all(root, &rule.file)
        .and_then(|all| all.into_iter().next().ok_or(RuleError::NoValue));
    let Ok(file) = located else {
        return Peek::default();
    };
    let excerpt = files
        .read(root, &file, PEEK_BYTES, ReadMode::Head)
        .ok()
        .map(|text| {
            text.lines()
                .take(PEEK_LINES)
                .map(|l| l.chars().take(PEEK_LINE_CHARS).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .filter(|t| !t.trim().is_empty());
    Peek {
        file: Some(file),
        excerpt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Across, Find, ValueStep};
    use std::cell::Cell;

    /// A rule reading one value: the text right after `after` on a line, to its end.
    fn rule(file: &str, after: &str) -> Rule {
        Rule {
            name: "r".into(),
            file: file.into(),
            values: vec![step("v", pick(after), Which::First)],
            ..Rule::default()
        }
    }

    fn pick(after: &str) -> Find {
        Find::Pick {
            lines_with: after.into(),
            from_line_start: false,
            stop: None,
            then: vec![],
        }
    }

    fn value(rules: &[(&str, &Rule)], project: Option<&Path>) -> BTreeMap<String, Outcome> {
        run_all(rules.iter().map(|(id, r)| (*id, *r)), project, &FsFiles)
    }

    #[cfg(unix)]
    #[test]
    fn a_file_found_with_a_colon_in_its_name_is_read_and_one_outside_is_not() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("logs")).unwrap();
        std::fs::write(dir.path().join("logs/crash-10:00:00.log"), "boom").unwrap();
        let read = |p: &str| FsFiles.read(dir.path(), p, 1000, ReadMode::Head);
        assert_eq!(read("logs/crash-10:00:00.log").unwrap(), "boom");
        assert!(read("/etc/hostname").is_err());
        assert!(read("../../etc/hostname").is_err());
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        fs::create_dir_all(p.join("config/deep")).unwrap();
        fs::create_dir_all(p.join(".git")).unwrap();
        fs::write(p.join("system_info.txt"), "GPU: RTX 4070\nRAM: 32 GB\n").unwrap();
        fs::write(p.join(".git/config.txt"), "GPU: hidden\n").unwrap();
        fs::write(p.join("bom.txt"), "\u{feff}GPU: first").unwrap();
        fs::write(p.join("bin.dat"), [0u8, 1, 2]).unwrap();
        dir
    }

    #[test]
    fn a_byte_order_mark_is_ignored() {
        let d = project();
        let r = Rule {
            values: vec![step(
                "v",
                Find::Pick {
                    lines_with: String::new(),
                    from_line_start: true,
                    stop: Some(":".into()),
                    then: vec![],
                },
                Which::First,
            )],
            ..rule("bom.txt", "")
        };
        assert_eq!(
            value(&[("r", &r)], Some(d.path()))["v"].value.as_deref(),
            Some("GPU")
        );
    }

    #[test]
    fn problems_are_reported_per_value_and_fallbacks_fill_in() {
        let d = project();
        let mut with_fallback = rule("missing.txt", "x");
        with_fallback.values[0].key = "fb".into();
        with_fallback.values[0].fallback = Some("unknown".into());
        let mut gone = rule("missing.txt", "x");
        gone.values[0].key = "gone".into();
        let mut bin = rule("bin.dat", "x");
        bin.values[0].key = "bin".into();
        let mut ok = rule("system_info", "GPU:");
        ok.values[0].key = "ok".into();
        let out = value(
            &[
                ("gone", &gone),
                ("fb", &with_fallback),
                ("bin", &bin),
                ("ok", &ok),
            ],
            Some(d.path()),
        );
        assert_eq!(out["gone"].value, None);
        assert!(out["gone"]
            .problem
            .as_deref()
            .unwrap()
            .contains("no file matches"));
        assert_eq!(out["fb"].value.as_deref(), Some("unknown"));
        assert!(out["fb"].used_fallback && out["fb"].problem.is_some());
        assert!(out["bin"].problem.as_deref().unwrap().contains("binary"));
        // `.git` is never entered
        assert_eq!(out["ok"].value.as_deref(), Some("RTX 4070"));
    }

    #[test]
    fn without_a_project_folder_every_value_says_so() {
        let out = value(&[("a", &rule("system_info.txt", "GPU:"))], None);
        assert_eq!(out["v"].value, None);
        assert!(out["v"]
            .problem
            .as_deref()
            .unwrap()
            .contains("no project folder"));
    }

    #[test]
    fn paths_that_leave_the_project_are_refused() {
        let d = project();
        for bad in [
            "../secret.txt",
            "/etc/passwd",
            "C:\\Windows\\win.ini",
            "a/../../b",
            "",
        ] {
            let out = value(&[("x", &rule(bad, "a"))], Some(d.path()));
            assert!(out["v"].problem.is_some(), "{bad:?} must not be read");
            assert_eq!(out["v"].value, None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_points_outside_is_not_followed() {
        let d = project();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.txt"), "key: s3cret\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.txt"), d.path().join("link.txt"))
            .unwrap();
        let out = value(&[("k", &rule("link.txt", "key:"))], Some(d.path()));
        assert_eq!(out["v"].value, None);
        assert!(out["v"]
            .problem
            .as_deref()
            .unwrap()
            .contains("outside the project"));
    }

    fn big_log(dir: &Path) {
        // 3000 numbered lines, far over the 1000-byte limit used below.
        let text: String = (1..=3000).map(|i| format!("line {i} INFO ok\n")).collect();
        fs::write(dir.join("app.log"), text).unwrap();
    }

    #[test]
    fn a_big_log_is_read_from_its_end_for_the_last_value_and_from_its_start_otherwise() {
        let d = project();
        big_log(d.path());
        let mut last = rule("app.log", "line ");
        last.max_bytes = 1000;
        last.values[0].which = Which::Last;
        assert_eq!(
            value(&[("t", &last)], Some(d.path()))["v"].value.as_deref(),
            Some("3000 INFO ok")
        );
        let mut first = rule("app.log", "line ");
        first.max_bytes = 1000;
        assert_eq!(
            value(&[("h", &first)], Some(d.path()))["v"]
                .value
                .as_deref(),
            Some("1 INFO ok")
        );
    }

    #[test]
    fn the_part_read_of_a_big_file_starts_on_a_whole_line() {
        let d = project();
        big_log(d.path());
        let mut r = rule("app.log", "");
        r.values[0].find = Find::Pick {
            lines_with: String::new(),
            from_line_start: true,
            stop: None,
            then: vec![],
        };
        r.values[0].which = Which::Last;
        r.max_bytes = 1000;
        let all = {
            let mut every = r.clone();
            every.values[0].which = Which::All;
            value(&[("t", &every)], Some(d.path()))["v"]
                .value
                .clone()
                .unwrap()
        };
        let first = all.split(", ").next().unwrap();
        assert!(
            first.starts_with("line ") && first.ends_with("INFO ok"),
            "{first:?}"
        );
    }

    struct Counting(Cell<usize>);
    impl ProjectFiles for Counting {
        fn read(&self, _: &Path, _: &str, _: u64, _: ReadMode) -> Result<String, RuleError> {
            self.0.set(self.0.get() + 1);
            Ok("a: 1\nb: 2\n".into())
        }
    }

    #[test]
    fn rules_on_the_same_file_share_one_read() {
        let files = Counting(Cell::new(0));
        let mut b = rule("same.txt", "b:");
        b.values[0].key = "b".into();
        let mut a = rule("same.txt", "a:");
        a.values[0].key = "a".into();
        let out = run_all([("a", &a), ("b", &b)], Some(Path::new(".")), &files);
        assert_eq!(files.0.get(), 1);
        assert_eq!(out["a"].value.as_deref(), Some("1"));
        assert_eq!(out["b"].value.as_deref(), Some("2"));
    }

    #[test]
    fn a_value_from_before_0_5_0_finds_nothing_and_says_to_select_it_again() {
        let d = project();
        let mut r = rule("system_info.txt", "");
        r.values[0].find = Find::Retired {
            was: "“GPU”".into(),
        };
        let out = value(&[("r", &r)], Some(d.path()));
        assert_eq!(out["v"].value, None);
        assert!(out["v"]
            .problem
            .as_deref()
            .unwrap()
            .contains("select it again"));
    }

    #[test]
    fn a_peek_names_the_file_and_shows_its_first_lines() {
        let d = tempfile::tempdir().unwrap();
        let body: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        fs::write(d.path().join("run.log"), &body).unwrap();
        fs::write(d.path().join("blob.bin"), [0u8, 1, 2]).unwrap();
        let p = peek(&rule("*.log", "x"), d.path(), &FsFiles);
        assert_eq!(p.file.as_deref(), Some("run.log"));
        let excerpt = p.excerpt.unwrap();
        assert_eq!(excerpt.lines().count(), 12);
        assert!(excerpt.starts_with("line 1\nline 2"));
        // A file that is not text still names itself, with nothing to show.
        let bin = peek(&rule("blob.bin", "x"), d.path(), &FsFiles);
        assert_eq!(bin.file.as_deref(), Some("blob.bin"));
        assert_eq!(bin.excerpt, None);
        // No such file: nothing.
        assert_eq!(
            peek(&rule("nope", "x"), d.path(), &FsFiles),
            Peek::default()
        );
    }

    // ----- 0.3.0: a file found by its name, values read from it, files added -----

    fn step(key: &str, find: Find, which: Which) -> ValueStep {
        ValueStep {
            key: key.into(),
            name: key.into(),
            find,
            which,
            fallback: None,
            across: Default::default(),
        }
    }

    fn machine() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        fs::create_dir_all(p.join("logs/old")).unwrap();
        fs::write(
            p.join("logs/old/system_info.txt"),
            "GPU: GTX 970\nOS Name: Windows 10\n",
        )
        .unwrap();
        // the newer one, written a moment later
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(
            p.join("logs/system_info.txt"),
            "Host: DEV-07\nGPU: RTX 4070\nGPU: UHD 770\nOS Name: Windows 11\n",
        )
        .unwrap();
        fs::write(p.join("package.json"), r#"{"version":"3.1.4"}"#).unwrap();
        dir
    }

    fn config(several: Several, add: bool) -> Rule {
        Rule {
            name: "Machine".into(),
            file: "system_info".into(),
            several,
            add_to_files: add,
            values: vec![
                step("gpu", pick("GPU:"), Which::All),
                step("os", pick("OS Name:"), Which::First),
            ],
            ..Rule::default()
        }
    }

    #[test]
    fn a_file_named_by_part_of_its_name_is_found_anywhere_and_the_newest_is_read() {
        let d = machine();
        let r = config(Several::Newest, true);
        let report = run_rules([("machine", &r)], Some(d.path()), &FsFiles);
        assert_eq!(
            report.values["gpu"].value.as_deref(),
            Some("RTX 4070, UHD 770")
        );
        assert_eq!(report.values["os"].value.as_deref(), Some("Windows 11"));
        assert_eq!(report.owners["gpu"], "machine");
        assert_eq!(report.files, vec!["logs/system_info.txt".to_string()]);
        assert_eq!(
            report.found["machine"],
            vec!["logs/system_info.txt".to_string()]
        );
    }

    #[test]
    fn all_the_files_can_be_read_and_added() {
        let d = machine();
        let r = config(Several::All, true);
        let report = run_rules([("machine", &r)], Some(d.path()), &FsFiles);
        assert_eq!(
            report.values["gpu"].value.as_deref(),
            Some("RTX 4070, UHD 770, GTX 970")
        );
        assert_eq!(report.files.len(), 2);
        // without the tick, nothing is added
        let quiet = config(Several::All, false);
        assert!(run_rules([("machine", &quiet)], Some(d.path()), &FsFiles)
            .files
            .is_empty());
    }

    #[test]
    fn a_rule_that_only_adds_files_reads_nothing() {
        let d = machine();
        let r = Rule {
            name: "Logs".into(),
            file: "*.txt".into(),
            several: Several::All,
            add_to_files: true,
            ..Rule::default()
        };
        crate::check(&r).unwrap();
        let report = run_rules([("logs", &r)], Some(d.path()), &FsFiles);
        assert!(report.values.is_empty());
        assert_eq!(report.files.len(), 2);
    }

    #[test]
    fn a_missing_file_or_value_gives_the_fallback_and_says_why() {
        let d = machine();
        let mut r = config(Several::Newest, false);
        r.values[0].find = pick("CPU:");
        r.values[0].fallback = Some("unknown".into());
        let report = run_rules([("machine", &r)], Some(d.path()), &FsFiles);
        assert_eq!(report.values["gpu"].value.as_deref(), Some("unknown"));
        assert!(report.values["gpu"].used_fallback);
        let mut gone = config(Several::Newest, true);
        gone.file = "nowhere".into();
        let report = run_rules([("machine", &gone)], Some(d.path()), &FsFiles);
        assert!(report.values["os"]
            .problem
            .as_deref()
            .unwrap()
            .contains("nowhere"));
        assert!(report.files.is_empty());
    }

    #[test]
    fn a_rule_from_before_0_3_0_keeps_its_name_to_be_selected_again() {
        let d = machine();
        let old: Rule = serde_json::from_str(
            r#"{"name":"Version","file":"package.json","format":"json","query":"version"}"#,
        )
        .unwrap();
        let old = old.named("version");
        let report = run_rules([("version", &old)], Some(d.path()), &FsFiles);
        assert_eq!(report.owners["version"], "version");
        assert!(report.values["version"]
            .problem
            .as_deref()
            .unwrap()
            .contains("select it again"));
    }

    #[test]
    fn two_values_with_one_name_are_refused() {
        let mut r = config(Several::Newest, false);
        r.values[1].key = "gpu".into();
        assert!(crate::check(&r).unwrap_err().contains("{gpu}"));
        let mut jira = config(Several::Newest, false);
        jira.values[0].key = "code".into();
        assert!(crate::check(&jira).unwrap_err().contains("{code}"));
        let mut bad = config(Several::Newest, false);
        bad.values[0].key = "g p u".into();
        assert!(crate::check(&bad).is_err());
        let empty = Rule {
            name: "x".into(),
            file: "a.txt".into(),
            ..Rule::default()
        };
        assert!(crate::check(&empty).unwrap_err().contains("Add a value"));
    }

    fn at_time(path: &Path, secs: u64) {
        let f = fs::File::options().write(true).open(path).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
            .unwrap();
    }

    /// Game.log and Editor.log both say which map was loaded; Editor.log was changed last.
    fn two_logs() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        fs::create_dir_all(p.join("Saved/Logs")).unwrap();
        fs::write(
            p.join("Saved/Logs/Game.log"),
            "LoadMap: /Game/Maps/Harbor_P?listen\n",
        )
        .unwrap();
        fs::write(
            p.join("Saved/Logs/Editor.log"),
            "LoadMap: /Game/Maps/Harbor_Night_P?listen\n",
        )
        .unwrap();
        at_time(&p.join("Saved/Logs/Game.log"), 1_000_000);
        at_time(&p.join("Saved/Logs/Editor.log"), 2_000_000);
        dir
    }

    fn map_rule(file: &str, across: Across) -> Rule {
        let mut s = step(
            "map",
            Find::Pick {
                lines_with: "Maps/".into(),
                from_line_start: false,
                stop: Some("?".into()),
                then: vec![],
            },
            Which::Last,
        );
        s.across = across;
        Rule {
            name: file.into(),
            file: file.into(),
            values: vec![s],
            ..Rule::default()
        }
    }

    #[test]
    fn a_value_read_in_several_files_is_the_newest_files_by_default() {
        let d = two_logs();
        let (game, editor) = (
            map_rule("Game.log", Across::Newest),
            map_rule("Editor.log", Across::Newest),
        );
        let report = run_rules(
            [("game", &game), ("editor", &editor)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(
            report.values["map"].value.as_deref(),
            Some("Harbor_Night_P")
        );
        assert_eq!(report.owners["map"], "editor");
        assert_eq!(report.sources["map"], "Saved/Logs/Editor.log");
        // the order of the rules does not matter
        let report = run_rules(
            [("editor", &editor), ("game", &game)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(
            report.values["map"].value.as_deref(),
            Some("Harbor_Night_P")
        );
    }

    #[test]
    fn a_value_read_in_several_files_can_keep_every_different_value() {
        let d = two_logs();
        let (game, editor) = (
            map_rule("Game.log", Across::All),
            map_rule("Editor.log", Across::All),
        );
        let report = run_rules(
            [("game", &game), ("editor", &editor)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(
            report.values["map"].value.as_deref(),
            Some("Harbor_Night_P, Harbor_P")
        );
        // the same value twice is said once
        fs::write(
            d.path().join("Saved/Logs/Game.log"),
            "LoadMap: /Game/Maps/Harbor_Night_P?x\n",
        )
        .unwrap();
        let report = run_rules(
            [("game", &game), ("editor", &editor)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(
            report.values["map"].value.as_deref(),
            Some("Harbor_Night_P")
        );
    }

    #[test]
    fn a_value_no_file_has_is_empty_unless_it_says_what_to_write() {
        let d = two_logs();
        let (mut crash, mut other) = (
            map_rule("Crash.log", Across::Newest),
            map_rule("nothing.txt", Across::Newest),
        );
        let report = run_rules(
            [("crash", &crash), ("other", &other)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(report.values["map"].value, None);
        assert!(report.values["map"]
            .problem
            .as_deref()
            .unwrap()
            .contains("Crash.log"));
        other.values[0].fallback = Some("Unknown map".into());
        crash.values[0].fallback = None;
        let report = run_rules(
            [("crash", &crash), ("other", &other)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(report.values["map"].value.as_deref(), Some("Unknown map"));
        assert!(report.values["map"].used_fallback);
        // one file that has it is enough: the other's problem is not reported
        let game = map_rule("Game.log", Across::Newest);
        let report = run_rules(
            [("crash", &crash), ("game", &game)],
            Some(d.path()),
            &FsFiles,
        );
        assert_eq!(report.values["map"].value.as_deref(), Some("Harbor_P"));
        assert_eq!(report.values["map"].problem, None);
    }
}
