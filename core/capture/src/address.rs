//! The address of the page a browser in focus shows (#84): `{app.url}`, and `{app.link}` the
//! window's title as a link to it.
//!
//! On Windows, the browser's own address bar is read through UI Automation (the accessibility
//! interface screen readers use): the first edit box of the window, which is the address bar in
//! Chrome, Edge, Firefox and the browsers built on them. Only those browsers are asked, only when
//! a layout uses the value, and never for longer than [`WAIT`]: a browser that does not answer
//! leaves it empty. Other systems give no such interface to an ordinary program: empty there.
//! An app that is not a browser (the Teams app) shows no address at all.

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

/// The address the browser window `window` (with program `exe`) shows, if it is a browser and
/// says so within [`WAIT`].
pub fn page_address(window: u64, exe: &Path) -> Option<String> {
    if !is_browser(exe) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    // a browser that hangs keeps this thread, not the capture
    std::thread::Builder::new()
        .name("cargoframe-address".into())
        .spawn(move || {
            let _ = tx.send(read(window));
        })
        .ok()?;
    rx.recv_timeout(WAIT)
        .ok()
        .flatten()
        .and_then(|s| web_address(&s))
}

#[cfg(not(windows))]
fn read(_window: u64) -> Option<String> {
    None
}

// Windows' accessibility interface is COM: the one place outside `win.rs` that needs `unsafe`.
#[cfg(windows)]
#[allow(unsafe_code)]
fn read(window: u64) -> Option<String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationValuePattern,
        UIA_EditControlTypeId, UIA_ValuePatternId,
    };
    /// The address bar sits a few levels down in the browser's own toolbar: a walk through the
    /// first elements finds it long before this many, and a web page's content is never reached.
    const MOST: usize = 600;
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
            let walker = automation.ControlViewWalker().ok()?;
            // breadth first: the toolbar comes before the page
            let mut queue: std::collections::VecDeque<IUIAutomationElement> = [root].into();
            let mut seen = 0;
            while let Some(e) = queue.pop_front() {
                seen += 1;
                if seen > MOST {
                    return None;
                }
                if e.CurrentControlType().ok() == Some(UIA_EditControlTypeId) {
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
        })();
        if started {
            CoUninitialize();
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
