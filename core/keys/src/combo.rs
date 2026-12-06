//! Shortcuts the system cannot hold: several keys at once ("Ctrl+A+S"), or a key its shortcut
//! service does not know (the `<>` key of European keyboards, the number pad on X11, the
//! browser keys). A thread looks at the few keys these shortcuts use, forty times a second, and
//! says when one is pressed and let go. It runs only while such a shortcut exists; the others
//! are held by the system, which costs nothing while waiting.
//!
//! The keys are named as browsers name them (`KeyA`, `IntlBackslash`, `NumpadAdd`): by where they
//! are on the keyboard, whatever its layout. Unlike a shortcut the system holds, the keys still
//! reach the program in use.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// How often the keys are looked at.
pub const COMBO_POLL: Duration = Duration::from_millis(25);

/// How a key is found on Windows: by its virtual-key code, or (for the keys that write, whose
/// code moves with the layout) by its place on the keyboard (scan code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinKey {
    Vk(u16),
    Scan(u16),
}

/// One key of [`CODES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    /// As browsers name it (`KeyA`, `IntlBackslash`, `NumpadAdd`).
    pub name: &'static str,
    pub evdev: u16,
    pub win: WinKey,
    /// What its keycap shows: `A`, `Esc`, `Num +`.
    pub label: &'static str,
    /// Its X keysym (`a`, `Page_Up`, `XF86Back`); empty when it has none.
    pub keysym: &'static str,
    /// Ctrl, Alt, Shift or the Windows key, one side.
    pub modifier: bool,
    /// May make a shortcut alone (F1 to F24, Pause, sound, music and browser keys).
    pub alone: bool,
    /// The system's shortcut service can hold it with modifiers; otherwise CargoFrame watches it.
    pub system: bool,
}

impl Code {
    const fn modifier(mut self) -> Self {
        self.modifier = true;
        self
    }
    const fn alone(mut self) -> Self {
        self.alone = true;
        self
    }
    const fn watched(mut self) -> Self {
        self.system = false;
        self
    }
    /// How a shortcut writes it: `A`, `1`, `F9`, `NumpadAdd`.
    pub fn short(&self) -> &'static str {
        self.name
            .strip_prefix("Key")
            .or_else(|| self.name.strip_prefix("Digit"))
            .filter(|s| s.len() == 1)
            .unwrap_or(self.name)
    }
}

const fn key(
    name: &'static str,
    evdev: u16,
    win: WinKey,
    label: &'static str,
    keysym: &'static str,
) -> Code {
    Code {
        name,
        evdev,
        win,
        label,
        keysym,
        modifier: false,
        alone: false,
        system: true,
    }
}
const fn vk(
    name: &'static str,
    evdev: u16,
    v: u16,
    label: &'static str,
    keysym: &'static str,
) -> Code {
    key(name, evdev, WinKey::Vk(v), label, keysym)
}
const fn sc(
    name: &'static str,
    evdev: u16,
    s: u16,
    label: &'static str,
    keysym: &'static str,
) -> Code {
    key(name, evdev, WinKey::Scan(s), label, keysym)
}

/// Every key a shortcut can use, the one list of them: its name (as browsers name it, by place on
/// the keyboard), its Linux (evdev) number, how Windows finds it, what its keycap shows, its X
/// keysym (the name Wayland desktops' shortcut settings use), and whether it may be a shortcut
/// alone and whether the system's shortcut service can hold it. The settings window gets it as
/// `ui/src/lib/generated/keys.json`.
pub const CODES: &[Code] = &[
    // the modifiers, each side
    vk("ControlLeft", 29, 0xA2, "Ctrl", "Control_L").modifier(),
    vk("ControlRight", 97, 0xA3, "Ctrl", "Control_R").modifier(),
    vk("AltLeft", 56, 0xA4, "Alt", "Alt_L").modifier(),
    vk("AltRight", 100, 0xA5, "Alt", "Alt_R").modifier(),
    vk("ShiftLeft", 42, 0xA0, "Shift", "Shift_L").modifier(),
    vk("ShiftRight", 54, 0xA1, "Shift", "Shift_R").modifier(),
    vk("MetaLeft", 125, 0x5B, "Win", "Super_L").modifier(),
    vk("MetaRight", 126, 0x5C, "Win", "Super_R").modifier(),
    // letters, by place
    sc("KeyA", 30, 0x1E, "A", "a"),
    sc("KeyB", 48, 0x30, "B", "b"),
    sc("KeyC", 46, 0x2E, "C", "c"),
    sc("KeyD", 32, 0x20, "D", "d"),
    sc("KeyE", 18, 0x12, "E", "e"),
    sc("KeyF", 33, 0x21, "F", "f"),
    sc("KeyG", 34, 0x22, "G", "g"),
    sc("KeyH", 35, 0x23, "H", "h"),
    sc("KeyI", 23, 0x17, "I", "i"),
    sc("KeyJ", 36, 0x24, "J", "j"),
    sc("KeyK", 37, 0x25, "K", "k"),
    sc("KeyL", 38, 0x26, "L", "l"),
    sc("KeyM", 50, 0x32, "M", "m"),
    sc("KeyN", 49, 0x31, "N", "n"),
    sc("KeyO", 24, 0x18, "O", "o"),
    sc("KeyP", 25, 0x19, "P", "p"),
    sc("KeyQ", 16, 0x10, "Q", "q"),
    sc("KeyR", 19, 0x13, "R", "r"),
    sc("KeyS", 31, 0x1F, "S", "s"),
    sc("KeyT", 20, 0x14, "T", "t"),
    sc("KeyU", 22, 0x16, "U", "u"),
    sc("KeyV", 47, 0x2F, "V", "v"),
    sc("KeyW", 17, 0x11, "W", "w"),
    sc("KeyX", 45, 0x2D, "X", "x"),
    sc("KeyY", 21, 0x15, "Y", "y"),
    sc("KeyZ", 44, 0x2C, "Z", "z"),
    // the row of numbers
    sc("Digit1", 2, 0x02, "1", "1"),
    sc("Digit2", 3, 0x03, "2", "2"),
    sc("Digit3", 4, 0x04, "3", "3"),
    sc("Digit4", 5, 0x05, "4", "4"),
    sc("Digit5", 6, 0x06, "5", "5"),
    sc("Digit6", 7, 0x07, "6", "6"),
    sc("Digit7", 8, 0x08, "7", "7"),
    sc("Digit8", 9, 0x09, "8", "8"),
    sc("Digit9", 10, 0x0A, "9", "9"),
    sc("Digit0", 11, 0x0B, "0", "0"),
    // signs, by place
    sc("Minus", 12, 0x0C, "-", "minus"),
    sc("Equal", 13, 0x0D, "=", "equal"),
    sc("BracketLeft", 26, 0x1A, "[", "bracketleft"),
    sc("BracketRight", 27, 0x1B, "]", "bracketright"),
    sc("Backslash", 43, 0x2B, "\\", "backslash"),
    sc("Semicolon", 39, 0x27, ";", "semicolon"),
    sc("Quote", 40, 0x28, "'", "apostrophe"),
    sc("Backquote", 41, 0x29, "`", "grave"),
    sc("Comma", 51, 0x33, ",", "comma"),
    sc("Period", 52, 0x34, ".", "period"),
    sc("Slash", 53, 0x35, "/", "slash"),
    sc("IntlBackslash", 86, 0x56, "<>", "less").watched(),
    sc("IntlRo", 89, 0x73, "Ro", "").watched(),
    sc("IntlYen", 124, 0x7D, "¥", "yen").watched(),
    // keys that do not write
    vk("Escape", 1, 0x1B, "Esc", "Escape"),
    vk("Enter", 28, 0x0D, "Enter", "Return"),
    vk("Tab", 15, 0x09, "Tab", "Tab"),
    vk("Space", 57, 0x20, "Space", "space"),
    vk("Backspace", 14, 0x08, "Backspace", "BackSpace"),
    vk("CapsLock", 58, 0x14, "Caps Lock", "Caps_Lock"),
    vk("Insert", 110, 0x2D, "Ins", "Insert"),
    vk("Delete", 111, 0x2E, "Del", "Delete"),
    vk("Home", 102, 0x24, "Home", "Home"),
    vk("End", 107, 0x23, "End", "End"),
    vk("PageUp", 104, 0x21, "PgUp", "Page_Up"),
    vk("PageDown", 109, 0x22, "PgDn", "Page_Down"),
    vk("ArrowUp", 103, 0x26, "↑", "Up"),
    vk("ArrowDown", 108, 0x28, "↓", "Down"),
    vk("ArrowLeft", 105, 0x25, "←", "Left"),
    vk("ArrowRight", 106, 0x27, "→", "Right"),
    vk("PrintScreen", 99, 0x2C, "PrtSc", "Print"),
    vk("ScrollLock", 70, 0x91, "Scroll Lock", "Scroll_Lock"),
    vk("Pause", 119, 0x13, "Pause", "Pause").alone(),
    vk("ContextMenu", 127, 0x5D, "Menu", "Menu").watched(),
    // F1 to F24
    vk("F1", 59, 0x70, "F1", "F1").alone(),
    vk("F2", 60, 0x71, "F2", "F2").alone(),
    vk("F3", 61, 0x72, "F3", "F3").alone(),
    vk("F4", 62, 0x73, "F4", "F4").alone(),
    vk("F5", 63, 0x74, "F5", "F5").alone(),
    vk("F6", 64, 0x75, "F6", "F6").alone(),
    vk("F7", 65, 0x76, "F7", "F7").alone(),
    vk("F8", 66, 0x77, "F8", "F8").alone(),
    vk("F9", 67, 0x78, "F9", "F9").alone(),
    vk("F10", 68, 0x79, "F10", "F10").alone(),
    vk("F11", 87, 0x7A, "F11", "F11").alone(),
    vk("F12", 88, 0x7B, "F12", "F12").alone(),
    vk("F13", 183, 0x7C, "F13", "F13").alone(),
    vk("F14", 184, 0x7D, "F14", "F14").alone(),
    vk("F15", 185, 0x7E, "F15", "F15").alone(),
    vk("F16", 186, 0x7F, "F16", "F16").alone(),
    vk("F17", 187, 0x80, "F17", "F17").alone(),
    vk("F18", 188, 0x81, "F18", "F18").alone(),
    vk("F19", 189, 0x82, "F19", "F19").alone(),
    vk("F20", 190, 0x83, "F20", "F20").alone(),
    vk("F21", 191, 0x84, "F21", "F21").alone(),
    vk("F22", 192, 0x85, "F22", "F22").alone(),
    vk("F23", 193, 0x86, "F23", "F23").alone(),
    vk("F24", 194, 0x87, "F24", "F24").alone(),
    // the number pad
    vk("NumLock", 69, 0x90, "Num Lock", "Num_Lock").watched(),
    vk("Numpad0", 82, 0x60, "Num 0", "KP_0"),
    vk("Numpad1", 79, 0x61, "Num 1", "KP_1"),
    vk("Numpad2", 80, 0x62, "Num 2", "KP_2"),
    vk("Numpad3", 81, 0x63, "Num 3", "KP_3"),
    vk("Numpad4", 75, 0x64, "Num 4", "KP_4"),
    vk("Numpad5", 76, 0x65, "Num 5", "KP_5"),
    vk("Numpad6", 77, 0x66, "Num 6", "KP_6"),
    vk("Numpad7", 71, 0x67, "Num 7", "KP_7"),
    vk("Numpad8", 72, 0x68, "Num 8", "KP_8"),
    vk("Numpad9", 73, 0x69, "Num 9", "KP_9"),
    vk("NumpadAdd", 78, 0x6B, "Num +", "KP_Add"),
    vk("NumpadSubtract", 74, 0x6D, "Num −", "KP_Subtract"),
    vk("NumpadMultiply", 55, 0x6A, "Num ×", "KP_Multiply"),
    vk("NumpadDivide", 98, 0x6F, "Num ÷", "KP_Divide"),
    vk("NumpadDecimal", 83, 0x6E, "Num .", "KP_Decimal"),
    vk("NumpadEnter", 96, 0x0D, "Num ⏎", "KP_Enter").watched(),
    // sound, music and browser keys
    vk("AudioVolumeMute", 113, 0xAD, "Mute", "XF86AudioMute").alone(),
    vk(
        "AudioVolumeDown",
        114,
        0xAE,
        "Vol −",
        "XF86AudioLowerVolume",
    )
    .alone(),
    vk("AudioVolumeUp", 115, 0xAF, "Vol +", "XF86AudioRaiseVolume").alone(),
    vk("MediaTrackNext", 163, 0xB0, "⏭", "XF86AudioNext").alone(),
    vk("MediaTrackPrevious", 165, 0xB1, "⏮", "XF86AudioPrev").alone(),
    vk("MediaStop", 166, 0xB2, "⏹", "XF86AudioStop").alone(),
    vk("MediaPlayPause", 164, 0xB3, "⏯", "XF86AudioPlay").alone(),
    vk("LaunchMail", 155, 0xB4, "Mail", "XF86Mail")
        .alone()
        .watched(),
    vk("LaunchApp2", 140, 0xB7, "Calc", "XF86Calculator")
        .alone()
        .watched(),
    vk("BrowserBack", 158, 0xA6, "Back", "XF86Back")
        .alone()
        .watched(),
    vk("BrowserForward", 159, 0xA7, "Forward", "XF86Forward")
        .alone()
        .watched(),
    vk("BrowserRefresh", 173, 0xA8, "Refresh", "XF86Reload")
        .alone()
        .watched(),
    vk("BrowserSearch", 217, 0xAA, "Search", "XF86Search")
        .alone()
        .watched(),
    vk("BrowserHome", 172, 0xAC, "Home page", "XF86HomePage")
        .alone()
        .watched(),
];

/// The key named `name`, as browsers name it (`KeyA`) or as a shortcut writes it (`A`).
pub fn code(name: &str) -> Option<&'static Code> {
    CODES
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name) || c.short().eq_ignore_ascii_case(name))
}

/// The keys a modifier is ("Ctrl" is either Control key).
pub fn modifier_codes(modifier: &str) -> Option<[&'static str; 2]> {
    match modifier {
        "Ctrl" => Some(["ControlLeft", "ControlRight"]),
        "Alt" => Some(["AltLeft", "AltRight"]),
        "Shift" => Some(["ShiftLeft", "ShiftRight"]),
        "Super" => Some(["MetaLeft", "MetaRight"]),
        _ => None,
    }
}

const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Super"];

/// A shortcut as keys to watch: each part is satisfied by any of its keys (a modifier's left or
/// right key), and the modifiers it leaves out must be up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub id: String,
    parts: Vec<Vec<usize>>,
    others: Vec<usize>,
}

impl Combo {
    /// A canonical shortcut (`Ctrl+KeyA+KeyS`, `IntlBackslash`) for `id`; `None` when a key is
    /// not one this module knows.
    pub fn new(id: &str, shortcut: &str) -> Option<Combo> {
        let index = |name: &str| CODES.iter().position(|c| c.name == name);
        let mut parts = Vec::new();
        let mut used = Vec::new();
        for token in shortcut.split('+').filter(|t| !t.is_empty()) {
            if let Some(sides) = modifier_codes(token) {
                used.push(token);
                parts.push(sides.iter().filter_map(|n| index(n)).collect());
            } else {
                parts.push(vec![index(code(token)?.name)?]);
            }
        }
        if parts.is_empty() {
            return None;
        }
        let others = MODIFIERS
            .iter()
            .filter(|m| !used.contains(m))
            .flat_map(|m| modifier_codes(m).unwrap_or_default())
            .filter_map(index)
            .collect();
        Some(Combo {
            id: id.to_string(),
            parts,
            others,
        })
    }

    /// The keys looked at for it.
    fn watched(&self) -> impl Iterator<Item = usize> + '_ {
        self.parts.iter().flatten().chain(&self.others).copied()
    }

    /// Is it held, given which keys are down (by index in [`CODES`])?
    pub fn held(&self, down: &dyn Fn(usize) -> bool) -> bool {
        self.parts.iter().all(|p| p.iter().any(|&k| down(k)))
            && !self.others.iter().any(|&k| down(k))
    }
}

/// Reads whether keys are down.
pub(crate) trait Board: Send {
    /// For each key of `keys` (by index in [`CODES`]), whether it is down now.
    fn down(&mut self, keys: &[usize]) -> Vec<bool>;
}

/// Which combos went down or came up between two looks.
#[derive(Debug, Default)]
pub(crate) struct Edges {
    held: Vec<bool>,
}

impl Edges {
    pub(crate) fn step(
        &mut self,
        combos: &[Combo],
        down: &dyn Fn(usize) -> bool,
    ) -> Vec<(usize, bool)> {
        self.held.resize(combos.len(), false);
        let mut out = Vec::new();
        for (i, c) in combos.iter().enumerate() {
            let now = c.held(down);
            if now != self.held[i] {
                self.held[i] = now;
                out.push((i, now));
            }
        }
        out
    }
}

fn board() -> Result<Box<dyn Board>, String> {
    #[cfg(windows)]
    {
        Ok(Box::new(crate::win::Board::new()))
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none() {
            return Err(crate::WAYLAND_SHORTCUTS.into());
        }
        crate::x11::Board::connect().map(|b| Box::new(b) as Box<dyn Board>)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("This system does not let CargoFrame see the keys pressed.".into())
    }
}

/// The combos watched, until dropped.
pub struct Combos {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Combos {
    /// Watch `combos`; `on(id, down)` is called when one is pressed (`true`) and let go.
    pub fn start(
        combos: Vec<Combo>,
        on: impl Fn(&str, bool) + Send + 'static,
    ) -> Result<Combos, String> {
        let board = board()?;
        Ok(Self::with(board, combos, on))
    }

    pub(crate) fn with(
        mut board: Box<dyn Board>,
        combos: Vec<Combo>,
        on: impl Fn(&str, bool) + Send + 'static,
    ) -> Combos {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("shortcut-keys".into())
            .spawn(move || {
                let mut keys: Vec<usize> = combos.iter().flat_map(Combo::watched).collect();
                keys.sort_unstable();
                keys.dedup();
                let mut edges = Edges::default();
                while !flag.load(Ordering::SeqCst) {
                    let read = board.down(&keys);
                    let down = |k: usize| keys.binary_search(&k).is_ok_and(|i| read[i]);
                    for (i, pressed) in edges.step(&combos, &down) {
                        on(&combos[i].id, pressed);
                    }
                    std::thread::sleep(COMBO_POLL);
                }
            })
            .map_err(|e| tracing::warn!("the shortcut keys could not be watched: {e}"))
            .ok();
        Combos { stop, thread }
    }
}

impl Drop for Combos {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn at(name: &str) -> usize {
        CODES.iter().position(|c| c.name == name).unwrap()
    }

    #[test]
    fn every_key_has_one_name_and_one_place() {
        let mut names: Vec<&str> = CODES.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), CODES.len());
        let mut evdev: Vec<u16> = CODES.iter().map(|c| c.evdev).collect();
        evdev.sort_unstable();
        evdev.dedup();
        assert_eq!(evdev.len(), CODES.len());
    }

    #[test]
    fn a_combo_is_held_with_its_keys_and_none_of_the_other_modifiers() {
        let c = Combo::new("t", "Ctrl+KeyA+KeyS").unwrap();
        let downs = |list: &[&str]| {
            let set: Vec<usize> = list.iter().map(|n| at(n)).collect();
            move |k: usize| set.contains(&k)
        };
        assert!(c.held(&downs(&["ControlRight", "KeyA", "KeyS"])));
        assert!(!c.held(&downs(&["ControlLeft", "KeyA"])));
        // Shift is not in it: Ctrl+Shift+A+S is another shortcut
        assert!(!c.held(&downs(&["ControlLeft", "ShiftLeft", "KeyA", "KeyS"])));
        // a key alone, a key no system shortcut knows
        let lone = Combo::new("t", "IntlBackslash").unwrap();
        assert!(lone.held(&downs(&["IntlBackslash"])));
        assert!(!lone.held(&downs(&["IntlBackslash", "AltLeft"])));
        assert!(Combo::new("t", "Ctrl+NoSuchKey").is_none());
    }

    struct Script(Vec<Vec<&'static str>>);

    impl Board for Script {
        fn down(&mut self, keys: &[usize]) -> Vec<bool> {
            let now = if self.0.len() > 1 {
                self.0.remove(0)
            } else {
                self.0[0].clone()
            };
            keys.iter()
                .map(|k| now.iter().any(|n| at(n) == *k))
                .collect()
        }
    }

    #[test]
    fn a_press_and_its_release_are_told_once_each() {
        let said: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
        let out = said.clone();
        let script = Script(vec![
            vec![],
            vec!["ControlLeft", "KeyA"],
            vec!["ControlLeft", "KeyA", "KeyS"],
            vec!["ControlLeft", "KeyA", "KeyS"],
            vec!["ControlLeft"],
            vec![],
        ]);
        let combos = vec![Combo::new("save", "Ctrl+KeyA+KeyS").unwrap()];
        let w = Combos::with(Box::new(script), combos, move |id, down| {
            out.lock().unwrap().push((id.to_string(), down));
        });
        std::thread::sleep(COMBO_POLL * 10);
        drop(w);
        assert_eq!(
            *said.lock().unwrap(),
            vec![("save".to_string(), true), ("save".to_string(), false)]
        );
    }
}
