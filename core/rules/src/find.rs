//! Finding a value in a file: **picked** by selecting it in the file, in the lines with a text
//! (or every line), right after that text or from the start of the line, up to a stop (or the
//! end of the line), with more parts found after it. The settings window runs the same steps on
//! the file shown (`ui/src/settings/data/pick.ts`).
//!
//! [`all`] gives every place it finds; [`pick`] keeps the first, the last or all of them.

use crate::error::RuleError;
use crate::model::{Find, Next, Which};
use cargoframe_i18n::{t, tf};

/// Where one part of a picked value is on `line`, looking from byte `at`: its trimmed start and
/// end. `None` when the line does not have it there. Byte positions are only ever taken from
/// `find`, so every cut falls between characters.
fn part_in(
    line: &str,
    at: usize,
    lines_with: &str,
    from_line_start: bool,
    stop: Option<&str>,
) -> Option<(usize, usize)> {
    let stop = stop.filter(|s| !s.is_empty());
    let found = if lines_with.is_empty() {
        at
    } else {
        at + line[at..].find(lines_with)?
    };
    let mut from = if from_line_start {
        at
    } else {
        found + lines_with.len()
    };
    from += line[from..].len() - line[from..].trim_start_matches(' ').len();
    let to = match stop {
        None => line.len(),
        // the stop is looked for after the value's first character, so a value that starts
        // with the stop (a "[" up to the next "[") is not empty
        Some(s) => {
            let first = line[from..].chars().next().map_or(0, char::len_utf8);
            from + first + line[from + first..].find(s)?
        }
    };
    let part = &line[from..to];
    let start = from + (part.len() - part.trim_start().len());
    let end = to - (part.len() - part.trim_end().len());
    (end > start).then_some((start, end))
}

/// The value [`Find::Pick`] gives on each line it looks in: the first part there, and each of
/// `then` after the one before it (later on that line when it has a text to come after, else on
/// the lines below), joined.
pub fn picked(
    text: &str,
    lines_with: &str,
    from_line_start: bool,
    stop: Option<&str>,
    then: &[Next],
) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let Some((s, e)) = part_in(line, 0, lines_with, from_line_start, stop) else {
            continue;
        };
        let mut value = line[s..e].to_string();
        let (mut at_line, mut at) = (n, e);
        for next in then {
            // on the same line only after a text: "the next line" and "from the start of the
            // line" mean a line below
            let same_line = !next.lines_with.is_empty() && !next.from_line_start;
            let first = if same_line { at_line } else { at_line + 1 };
            let found = (first..lines.len()).find_map(|k| {
                let from = if k == at_line { at } else { 0 };
                let (s, e) = part_in(
                    lines[k],
                    from,
                    &next.lines_with,
                    next.from_line_start,
                    next.stop.as_deref(),
                )?;
                Some((k, s, e))
            });
            if let Some((k, s, e)) = found {
                value.push_str(&next.joined_by);
                value.push_str(&lines[k][s..e]);
                (at_line, at) = (k, e);
            }
        }
        out.push(value);
    }
    out
}

/// Every place `find` finds a value in `text`.
pub fn all(find: &Find, text: &str) -> Result<Vec<String>, RuleError> {
    Ok(match find {
        Find::Pick {
            lines_with,
            from_line_start,
            stop,
            then,
        } => picked(text, lines_with, *from_line_start, stop.as_deref(), then),
        Find::Retired { was } => return Err(RuleError::Retired(was.clone())),
        // made from other values, after the files are read (see `combine`)
        Find::Combine { .. } => Vec::new(),
    })
}

/// What a value found the way CargoFrame no longer finds values asks of the person.
pub fn retired(was: &str) -> String {
    tf(
        "made before CargoFrame 0.5.0 ({was}): select it again in the file",
        &[("was", &was)],
    )
}

/// Keep the first, the last or all of what was found.
pub fn pick(mut found: Vec<String>, which: Which) -> Result<String, RuleError> {
    if found.is_empty() {
        return Err(RuleError::NoValue);
    }
    Ok(match which {
        Which::First => found.swap_remove(0),
        Which::Last => found.pop().unwrap_or_default(),
        Which::All => found.join(", "),
    })
}

/// Check what a person wrote for one value.
pub fn check(find: &Find) -> Result<(), String> {
    match find {
        Find::Pick {
            lines_with,
            from_line_start: false,
            ..
        } if lines_with.is_empty() => Err(t("Choose the text it comes right after").into()),
        Find::Pick { then, .. }
            if then
                .iter()
                .any(|n| n.lines_with.is_empty() && !n.from_line_start) =>
        {
            Err(t("Choose the text each next part comes right after").into())
        }
        Find::Combine { choices } => crate::combine::check(choices),
        Find::Retired { was } => Err(retired(was)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(find: &Find, text: &str, which: Which) -> Option<String> {
        all(find, text).ok().and_then(|v| pick(v, which).ok())
    }

    const GAME_LOG: &str = "Log file open, 11/16/26 13:58:01\n\
        [2026.11.16-13.58.09:877][  0]LogLoad: LoadMap: /Game/Maps/MainMenu?listen\n\
        [2026.11.16-13.59.12:440][  0]LogLoad: LoadMap: /Game/Maps/Harbor_P?listen\n\
        [2026.11.16-13.59.19:251][  0]LogLoad: Took 6.81 seconds to LoadMap(/Game/Maps/Harbor_P)\n\
        [2026.11.16-13.59.28:300][  0]LogAI: Spawned 4 gulls on Harbor_P\n\
        [2026.11.16-13.59.31:090][  0]LogAI: Spawned 12 crew on Harbor_P\n";

    fn pick_find(lines_with: &str, from_line_start: bool, stop: Option<&str>) -> Find {
        Find::Pick {
            lines_with: lines_with.into(),
            from_line_start,
            stop: stop.map(str::to_string),
            then: vec![],
        }
    }

    // what ffmpeg writes about a file it made (issue #60)
    const FFMPEG: &str = "  Stream #0:0: Video: h264 (avc1 / 0x31637661), 1920x1080\n\
    \x20   Metadata:\n\
    \x20     encoder         : Lavc58.134.100 libopenh264\n\
    \x20 Stream #0:1: Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp (24 bit), 128 kb/s\n\
    \x20   Metadata:\n\
    \x20     encoder         : Lavc58.134.100 aac\n\
    frame=    1 fps=0.0\n";

    fn next(joined_by: &str, lines_with: &str) -> Next {
        Next {
            joined_by: joined_by.into(),
            lines_with: lines_with.into(),
            ..Next::default()
        }
    }

    #[test]
    fn a_value_of_two_parts_takes_the_next_one_found_after_the_first() {
        let audio = Find::Pick {
            lines_with: "Stream #0:1:".into(),
            from_line_start: false,
            stop: None,
            then: vec![next(" - ", "encoder         :")],
        };
        assert_eq!(
            run(&audio, FFMPEG, Which::Last).as_deref(),
            Some("Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp (24 bit), 128 kb/s - Lavc58.134.100 aac")
        );
        // the first stream's encoder is the one after it, not the audio's
        let video = Find::Pick {
            lines_with: "Stream #0:0:".into(),
            from_line_start: false,
            stop: Some(",".into()),
            then: vec![next("\n", "encoder         :")],
        };
        assert_eq!(
            run(&video, FFMPEG, Which::Last).as_deref(),
            Some("Video: h264 (avc1 / 0x31637661)\nLavc58.134.100 libopenh264")
        );
    }

    #[test]
    fn a_next_part_can_be_later_on_the_same_line_or_missing() {
        // after the first part on its own line: "fps=" after "frame="
        let p = Find::Pick {
            lines_with: "frame=".into(),
            from_line_start: false,
            stop: Some(" ".into()),
            then: vec![next(" at ", "fps="), next(", ", "speed=")],
        };
        // no speed anywhere after it: the parts found
        assert_eq!(run(&p, FFMPEG, Which::Last).as_deref(), Some("1 at 0.0"));
        // "the next line": the line below, whole
        let below = Find::Pick {
            lines_with: "Stream #0:1:".into(),
            from_line_start: false,
            stop: Some(":".into()),
            then: vec![Next {
                joined_by: " / ".into(),
                from_line_start: true,
                ..Next::default()
            }],
        };
        assert_eq!(
            run(&below, FFMPEG, Which::Last).as_deref(),
            Some("Audio / Metadata:")
        );
        assert!(check(&Find::Pick {
            lines_with: "a".into(),
            from_line_start: false,
            stop: None,
            then: vec![next(", ", "")],
        })
        .is_err());
    }

    #[test]
    fn a_value_picked_in_a_file_is_found_again_the_same_way() {
        // right after a text, up to the next sign; a line without the sign gives nothing
        let map = pick_find("Maps/", false, Some("?"));
        assert_eq!(
            picked(GAME_LOG, "Maps/", false, Some("?"), &[]),
            ["MainMenu", "Harbor_P"]
        );
        assert_eq!(
            run(&map, GAME_LOG, Which::Last).as_deref(),
            Some("Harbor_P")
        );
        assert_eq!(
            run(&map, GAME_LOG, Which::First).as_deref(),
            Some("MainMenu")
        );
        // right after a text, to the end of the line
        let spawned = pick_find("LogAI:", false, None);
        assert_eq!(
            run(&spawned, GAME_LOG, Which::Last).as_deref(),
            Some("Spawned 12 crew on Harbor_P")
        );
        // every line, from its start up to the next "[": the time stamp, its own "[" kept
        let stamp = pick_find("", true, Some("["));
        assert_eq!(
            run(&stamp, GAME_LOG, Which::Last).as_deref(),
            Some("[2026.11.16-13.59.31:090]")
        );
        // the whole line with a text
        assert_eq!(
            run(&pick_find("LogAI:", true, None), GAME_LOG, Which::First).as_deref(),
            Some("[2026.11.16-13.59.28:300][  0]LogAI: Spawned 4 gulls on Harbor_P")
        );
        // a value with letters of any script is cut between characters
        assert_eq!(
            picked("Carte: Hafen_é?x", "Carte:", false, Some("?"), &[]),
            ["Hafen_é"]
        );
        assert_eq!(
            run(&pick_find("Nowhere:", false, None), GAME_LOG, Which::Last),
            None
        );
    }

    #[test]
    fn a_value_found_the_old_way_asks_to_be_selected_again() {
        let old = Find::Retired {
            was: "“GPU”".into(),
        };
        assert!(matches!(all(&old, GAME_LOG), Err(RuleError::Retired(_))));
        assert!(check(&old).unwrap_err().contains("select it again"));
    }

    #[test]
    fn a_pick_needs_where_it_starts() {
        assert!(check(&pick_find("", false, None)).is_err());
        assert!(check(&pick_find("", true, Some("["))).is_ok());
        assert!(check(&pick_find("GPU:", false, None)).is_ok());
    }

    /// The cases the window runs too (`ui/src/settings/data/pick.test.ts`): the two read alike.
    #[test]
    fn the_cases_shared_with_the_window() {
        #[derive(serde::Deserialize)]
        struct Case {
            name: String,
            text: String,
            find: Find,
            values: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct Cases {
            cases: Vec<Case>,
        }
        let all: Cases = serde_json::from_str(include_str!("../tests/pick_cases.json")).unwrap();
        assert!(all.cases.len() >= 10);
        for c in all.cases {
            let Find::Pick {
                lines_with,
                from_line_start,
                stop,
                then,
            } = &c.find
            else {
                panic!("{}: not a pick", c.name);
            };
            assert_eq!(
                picked(&c.text, lines_with, *from_line_start, stop.as_deref(), then),
                c.values,
                "{}",
                c.name
            );
        }
    }
}
