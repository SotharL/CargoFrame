//! The address of the page a browser in focus shows (#84): `{app.url}`, and `{app.link}` the
//! window's title as a link to it.
//!
//! On Windows, through UI Automation (the accessibility interface screen readers use):
//! - a browser's own address bar, the first edit box of the window (Chrome, Edge, Firefox and the
//!   browsers built on them);
//! - for an app built on a web page (Discord, Slack and the other Electron or WebView2 apps), the
//!   address of that page, which its document says: `https://discord.com/channels/…/…` is the
//!   channel in focus. Only an `https://` or `http://` address is kept.
//!
//! Only when a layout uses the value, and never for longer than [`WAIT`]: an app that does not
//! answer leaves it empty. Teams' page is the same for every chat, so it says nothing: the chat's
//! own link is asked of a Teams connection instead (`app/src/session.rs`), from the window's
//! title and the names it marks as current ([`shown_names`]: the chat selected, the headings). Other systems give no
//! such interface to an ordinary program: empty there.

use std::ops::Not;
use std::path::Path;
use std::time::Duration;

/// How long a browser may take to say its address before the capture goes on without it.
pub const WAIT: Duration = Duration::from_millis(800);

/// The browsers whose address bar is read, by their program's name without `.exe`.
const BROWSERS: [&str; 8] = [
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
    "arc",
    "librewolf",
];

/// Is `exe` (a path or a file name) one of the browsers whose address is read?
pub fn is_browser(exe: &Path) -> bool {
    // a Windows path is read the same on every system (tests, a path from another program)
    let name = exe.to_string_lossy();
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = match name.len().checked_sub(4) {
        Some(n)
            if name
                .get(n..)
                .is_some_and(|e| e.eq_ignore_ascii_case(".exe")) =>
        {
            &name[..n]
        }
        _ => name,
    };
    BROWSERS.iter().any(|b| stem.eq_ignore_ascii_case(b))
}

/// Is `exe` the Teams app (new or classic)?
pub fn is_teams(exe: &Path) -> bool {
    let name = exe.to_string_lossy();
    let name = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let stem = name.strip_suffix(".exe").unwrap_or(&name);
    matches!(stem, "ms-teams" | "teams" | "teams-for-linux")
}

/// What an address bar holds, as a web address: Chrome hides `https://`, so a bare
/// `github.com/x` gets it back. A search being typed, a browser's own page (`about:`,
/// `chrome://`) or anything else that is not a web address gives nothing.
pub fn web_address(shown: &str) -> Option<String> {
    let s = shown.trim();
    if s.is_empty() || s.len() > 2048 || s.chars().any(char::is_whitespace) {
        return None;
    }
    if let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    {
        return (!rest.is_empty()).then(|| s.to_string());
    }
    if s.contains("://") || (s.contains(':') && !s.split('/').next().is_some_and(has_port)) {
        return None;
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    let named = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
    (named || host == "localhost").then(|| format!("https://{s}"))
}

/// `host:8080`: a colon that is a port, not a scheme such as `about:`.
fn has_port(host: &str) -> bool {
    host.rsplit_once(':').is_some_and(|(h, p)| {
        !h.is_empty() && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())
    })
}

/// What is read in a window: a browser's address bar, or the web page an app is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    AddressBar,
    Page,
}

/// The address the window `window` (with program `exe`) shows within [`WAIT`]: a browser's
/// address bar, or the page an app built on a web page shows.
pub fn page_address(window: u64, exe: &Path) -> Option<String> {
    let look = if is_browser(exe) {
        Look::AddressBar
    } else {
        Look::Page
    };
    let (tx, rx) = std::sync::mpsc::channel();
    // an app that hangs keeps this thread, not the capture
    std::thread::Builder::new()
        .name("cargoframe-address".into())
        .spawn(move || {
            let _ = tx.send(read(window, look));
        })
        .ok()?;
    let shown = rx.recv_timeout(WAIT).ok().flatten()?;
    match look {
        Look::AddressBar => web_address(&shown),
        Look::Page => app_address(&shown),
    }
}

/// The page an app is made of, as a link worth keeping: only a web address said in full, and
/// not one that is the same whatever is on screen (Teams' `teams.microsoft.com/v2/`).
pub fn app_address(shown: &str) -> Option<String> {
    let s = shown.trim();
    if !(s.starts_with("https://") || s.starts_with("http://")) {
        return None;
    }
    let url = web_address(s)?;
    says_nothing(&url).not().then_some(url)
}

/// An address that is the same for every chat or page of the app (its start page).
pub fn says_nothing(url: &str) -> bool {
    let rest = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_matches('/');
    match host.to_ascii_lowercase().as_str() {
        "teams.microsoft.com" | "teams.live.com" | "teams.cloud.microsoft" => {
            // a chat's or a channel's own link holds `/l/`; the app's page does not
            !path.starts_with("l/")
        }
        "discord.com" | "canary.discord.com" | "ptb.discord.com" => !path.starts_with("channels/"),
        _ => path.is_empty(),
    }
}

/// The names a window marks as current, in its order (0.9.4): the items selected in it (the chat
/// picked in Teams' list) first, then its headings (the conversation's name), a few at most.
/// For an app whose title does not say what it shows. Read within [`WAIT`] twice over, on this
/// computer only; empty on other systems.
pub fn shown_names(window: u64) -> Vec<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("cargoframe-shown".into())
        .spawn(move || {
            let _ = tx.send(marked(window));
        });
    if spawned.is_err() {
        return Vec::new();
    }
    rx.recv_timeout(WAIT * 2).unwrap_or_default()
}

/// The names of the selected items, then of the headings, without repeats or empty ones.
#[cfg_attr(not(windows), allow(dead_code))]
fn ordered(selected: Vec<String>, headings: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in selected.into_iter().chain(headings) {
        let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
        if !n.is_empty() && n.chars().count() <= 200 && !out.contains(&n) {
            out.push(n);
        }
        if out.len() == 8 {
            break;
        }
    }
    out
}

#[cfg(not(windows))]
fn marked(_window: u64) -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn marked(window: u64) -> Vec<String> {
    use std::mem::ManuallyDrop;
    use windows::core::Interface;
    use windows::Win32::Foundation::VARIANT_TRUE;
    use windows::Win32::System::Variant::{
        VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BOOL, VT_I4,
    };
    use windows::Win32::UI::Accessibility::{
        HeadingLevel_None, IUIAutomationElement8, TreeScope_Descendants,
        UIA_HeadingLevelPropertyId, UIA_NamePropertyId, UIA_SelectionItemIsSelectedPropertyId,
    };
    let variant = |vt, value: VARIANT_0_0_0| VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt,
                Anonymous: value,
                ..Default::default()
            }),
        },
    };
    with_root(window, 3, |automation, root| {
        // SAFETY: COM calls on the thread `with_root` started it on; the two VARIANTs hold a
        // boolean and a number, nothing to free.
        unsafe {
            let selected = automation
                .CreatePropertyCondition(
                    UIA_SelectionItemIsSelectedPropertyId,
                    &variant(
                        VT_BOOL,
                        VARIANT_0_0_0 {
                            boolVal: VARIANT_TRUE,
                        },
                    ),
                )
                .ok()?;
            let no_heading = automation
                .CreatePropertyCondition(
                    UIA_HeadingLevelPropertyId,
                    &variant(
                        VT_I4,
                        VARIANT_0_0_0 {
                            lVal: HeadingLevel_None.0,
                        },
                    ),
                )
                .ok()?;
            let heading = automation.CreateNotCondition(&no_heading).ok()?;
            let either = automation.CreateOrCondition(&selected, &heading).ok()?;
            // one walk of the window, the names and heading levels brought back with it: an app
            // with a long list answers each question about an element across processes
            let request = automation.CreateCacheRequest().ok()?;
            request.AddProperty(UIA_NamePropertyId).ok()?;
            request.AddProperty(UIA_HeadingLevelPropertyId).ok()?;
            let all = root
                .FindAllBuildCache(TreeScope_Descendants, &either, &request)
                .ok()?;
            let (mut picked, mut headings) = (Vec::new(), Vec::new());
            for i in 0..all.Length().unwrap_or(0).min(120) {
                let Ok(e) = all.GetElement(i) else { continue };
                let Ok(name) = e.CachedName() else { continue };
                let is_heading = e
                    .cast::<IUIAutomationElement8>()
                    .ok()
                    .and_then(|e| e.CachedHeadingLevel().ok())
                    .is_some_and(|l| l != HeadingLevel_None);
                let list = if is_heading {
                    &mut headings
                } else {
                    &mut picked
                };
                list.push(name.to_string());
            }
            // an app built on a web page shows its page to UI Automation only once asked
            (!picked.is_empty() || !headings.is_empty()).then(|| ordered(picked, headings))
        }
    })
    .unwrap_or_default()
}

/// Run `find` on the window's element in UI Automation, `tries` times at most, 150 ms apart
/// (an app built on a web page shows its page only once asked: Chromium turns it on then).
/// COM is started on this thread for this only.
#[cfg(windows)]
#[allow(unsafe_code)]
fn with_root<T>(
    window: u64,
    tries: usize,
    find: impl Fn(
        &windows::Win32::UI::Accessibility::IUIAutomation,
        &windows::Win32::UI::Accessibility::IUIAutomationElement,
    ) -> Option<T>,
) -> Option<T> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    // SAFETY: COM is started on this thread for these calls only; every call reports failure
    // as an error, and the window handle may be gone, which UI Automation also reports.
    unsafe {
        let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let found = (|| {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = automation
                .ElementFromHandle(HWND(window as usize as *mut std::ffi::c_void))
                .ok()?;
            for n in 0..tries {
                if n > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
                if let Some(v) = find(&automation, &root) {
                    return Some(v);
                }
            }
            None
        })();
        if started {
            CoUninitialize();
        }
        found
    }
}

#[cfg(not(windows))]
fn read(_window: u64, _look: Look) -> Option<String> {
    None
}

// Windows' accessibility interface is COM: the one place outside `win.rs` that needs `unsafe`.
#[cfg(windows)]
#[allow(unsafe_code)]
fn read(window: u64, look: Look) -> Option<String> {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationElement, IUIAutomationValuePattern, UIA_DocumentControlTypeId,
        UIA_EditControlTypeId, UIA_ValuePatternId,
    };
    /// The address bar sits a few levels down in the browser's own toolbar: a walk through the
    /// first elements finds it long before this many, and a web page's content is never reached.
    const MOST: usize = 600;
    let wanted = match look {
        Look::AddressBar => UIA_EditControlTypeId,
        Look::Page => UIA_DocumentControlTypeId,
    };
    // a browser's address bar is there at once; an app's page may need asking again
    let tries = if look == Look::AddressBar { 1 } else { 3 };
    with_root(window, tries, |automation, root| {
        // SAFETY: COM calls on the thread `with_root` started it on, each failure an error.
        unsafe {
            let walker = automation.ControlViewWalker().ok()?;
            // breadth first: the toolbar comes before the page, and the page's document before
            // what is in it
            let mut queue: std::collections::VecDeque<IUIAutomationElement> = [root.clone()].into();
            let mut seen = 0;
            while let Some(e) = queue.pop_front() {
                seen += 1;
                if seen > MOST {
                    return None;
                }
                if e.CurrentControlType().ok() == Some(wanted) {
                    let value: IUIAutomationValuePattern =
                        e.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
                    return value.CurrentValue().ok().map(|b| b.to_string());
                }
                let mut child = walker.GetFirstChildElement(&e).ok();
                while let Some(c) = child {
                    child = walker.GetNextSiblingElement(&c).ok();
                    queue.push_back(c);
                }
            }
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_a_window_marks_come_selected_first_once_each() {
        let names = ordered(
            vec!["Chat".into(), "Jane  Doe\nAvailable".into()],
            vec![
                "Jane Doe Available".into(),
                "".into(),
                "x".repeat(300),
                "Release plan".into(),
            ],
        );
        assert_eq!(names, ["Chat", "Jane Doe Available", "Release plan"]);
    }

    #[test]
    fn only_browsers_are_asked() {
        for b in [
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
            "msedge.exe",
            "/usr/bin/firefox",
        ] {
            assert!(is_browser(Path::new(b)), "{b}");
        }
        for other in ["ms-teams.exe", "Code.exe", "chromedriver.exe", ""] {
            assert!(!is_browser(Path::new(other)), "{other}");
        }
    }

    #[test]
    fn an_apps_page_is_kept_when_it_says_where() {
        assert_eq!(
            app_address("https://discord.com/channels/123/456").as_deref(),
            Some("https://discord.com/channels/123/456")
        );
        assert_eq!(
            app_address("https://app.slack.com/client/T1/C2").as_deref(),
            Some("https://app.slack.com/client/T1/C2")
        );
        // the same page for every chat, a local page, a bare name: nothing
        for not in [
            "https://teams.microsoft.com/v2/",
            "https://discord.com/app",
            "file:///C:/app/index.html",
            "vscode-file://vscode-app/x",
            "discord.com/channels/1/2",
        ] {
            assert_eq!(app_address(not), None, "{not}");
        }
        assert!(!says_nothing(
            "https://teams.microsoft.com/l/chat/19:abc@thread.v2/0"
        ));
    }

    #[test]
    fn what_the_address_bar_shows_becomes_a_web_address() {
        assert_eq!(
            web_address("https://github.com/x").as_deref(),
            Some("https://github.com/x")
        );
        // Chrome hides the scheme
        assert_eq!(
            web_address(" github.com/SotharL/CargoFrame/issues ").as_deref(),
            Some("https://github.com/SotharL/CargoFrame/issues")
        );
        assert_eq!(
            web_address("localhost:5173/app").as_deref(),
            Some("https://localhost:5173/app")
        );
        assert_eq!(
            web_address("intranet.example.com:8080").as_deref(),
            Some("https://intranet.example.com:8080")
        );
        // a search being typed, a browser's own page, another scheme
        for not in [
            "how to fix a crash",
            "chrome://settings",
            "about:blank",
            "edge://newtab",
            "file:///C:/x.html",
            "javascript:alert(1)",
            "",
            "word",
            "https://",
        ] {
            assert_eq!(web_address(not), None, "{not}");
        }
    }
}
