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

use WinKey::{Scan, Vk};

/// Every key a shortcut can use, the one list of them: its name (as browsers name it, by place on
/// the keyboard), its Linux (evdev) number, how Windows finds it, what its keycap shows, its X
/// keysym (the name Wayland desktops' shortcut settings use), and whether it may be a shortcut
/// alone and whether the system's shortcut service can hold it. The settings window gets it as
/// `ui/src/lib/generated/keys.json`.
#[rustfmt::skip]
pub const CODES: &[Code] = &[
    //  name                  Linux Windows    keycap         X keysym
    // the modifiers, each side
    key("ControlLeft",        29,  Vk(0xA2),   "Ctrl",        "Control_L").modifier(),
    key("ControlRight",       97,  Vk(0xA3),   "Ctrl",        "Control_R").modifier(),
    key("AltLeft",            56,  Vk(0xA4),   "Alt",         "Alt_L").modifier(),
    key("AltRight",           100, Vk(0xA5),   "Alt",         "Alt_R").modifier(),
    key("ShiftLeft",          42,  Vk(0xA0),   "Shift",       "Shift_L").modifier(),
    key("ShiftRight",         54,  Vk(0xA1),   "Shift",       "Shift_R").modifier(),
    key("MetaLeft",           125, Vk(0x5B),   "Win",         "Super_L").modifier(),
    key("MetaRight",          126, Vk(0x5C),   "Win",         "Super_R").modifier(),
    // letters, by place
    key("KeyA",               30,  Scan(0x1E), "A",           "a"),
    key("KeyB",               48,  Scan(0x30), "B",           "b"),
    key("KeyC",               46,  Scan(0x2E), "C",           "c"),
    key("KeyD",               32,  Scan(0x20), "D",           "d"),
    key("KeyE",               18,  Scan(0x12), "E",           "e"),
    key("KeyF",               33,  Scan(0x21), "F",           "f"),
    key("KeyG",               34,  Scan(0x22), "G",           "g"),
    key("KeyH",               35,  Scan(0x23), "H",           "h"),
    key("KeyI",               23,  Scan(0x17), "I",           "i"),
    key("KeyJ",               36,  Scan(0x24), "J",           "j"),
    key("KeyK",               37,  Scan(0x25), "K",           "k"),
    key("KeyL",               38,  Scan(0x26), "L",           "l"),
    key("KeyM",               50,  Scan(0x32), "M",           "m"),
    key("KeyN",               49,  Scan(0x31), "N",           "n"),
    key("KeyO",               24,  Scan(0x18), "O",           "o"),
    key("KeyP",               25,  Scan(0x19), "P",           "p"),
    key("KeyQ",               16,  Scan(0x10), "Q",           "q"),
    key("KeyR",               19,  Scan(0x13), "R",           "r"),
    key("KeyS",               31,  Scan(0x1F), "S",           "s"),
    key("KeyT",               20,  Scan(0x14), "T",           "t"),
    key("KeyU",               22,  Scan(0x16), "U",           "u"),
    key("KeyV",               47,  Scan(0x2F), "V",           "v"),
    key("KeyW",               17,  Scan(0x11), "W",           "w"),
    key("KeyX",               45,  Scan(0x2D), "X",           "x"),
    key("KeyY",               21,  Scan(0x15), "Y",           "y"),
    key("KeyZ",               44,  Scan(0x2C), "Z",           "z"),
    // the row of numbers
    key("Digit1",             2,   Scan(0x02), "1",           "1"),
    key("Digit2",             3,   Scan(0x03), "2",           "2"),
    key("Digit3",             4,   Scan(0x04), "3",           "3"),
    key("Digit4",             5,   Scan(0x05), "4",           "4"),
    key("Digit5",             6,   Scan(0x06), "5",           "5"),
    key("Digit6",             7,   Scan(0x07), "6",           "6"),
    key("Digit7",             8,   Scan(0x08), "7",           "7"),
    key("Digit8",             9,   Scan(0x09), "8",           "8"),
    key("Digit9",             10,  Scan(0x0A), "9",           "9"),
    key("Digit0",             11,  Scan(0x0B), "0",           "0"),
    // signs, by place
    key("Minus",              12,  Scan(0x0C), "-",           "minus"),
    key("Equal",              13,  Scan(0x0D), "=",           "equal"),
    key("BracketLeft",        26,  Scan(0x1A), "[",           "bracketleft"),
    key("BracketRight",       27,  Scan(0x1B), "]",           "bracketright"),
    key("Backslash",          43,  Scan(0x2B), "\\",          "backslash"),
    key("Semicolon",          39,  Scan(0x27), ";",           "semicolon"),
    key("Quote",              40,  Scan(0x28), "'",           "apostrophe"),
    key("Backquote",          41,  Scan(0x29), "`",           "grave"),
    key("Comma",              51,  Scan(0x33), ",",           "comma"),
    key("Period",             52,  Scan(0x34), ".",           "period"),
    key("Slash",              53,  Scan(0x35), "/",           "slash"),
    key("IntlBackslash",      86,  Scan(0x56), "<>",          "less").watched(),
    key("IntlRo",             89,  Scan(0x73), "Ro",          "").watched(),
    key("IntlYen",            124, Scan(0x7D), "¥",           "yen").watched(),
    // keys that do not write
    key("Escape",             1,   Vk(0x1B),   "Esc",         "Escape"),
    key("Enter",              28,  Vk(0x0D),   "Enter",       "Return"),
    key("Tab",                15,  Vk(0x09),   "Tab",         "Tab"),
    key("Space",              57,  Vk(0x20),   "Space",       "space"),
    key("Backspace",          14,  Vk(0x08),   "Backspace",   "BackSpace"),
    key("CapsLock",           58,  Vk(0x14),   "Caps Lock",   "Caps_Lock"),
    key("Insert",             110, Vk(0x2D),   "Ins",         "Insert"),
    key("Delete",             111, Vk(0x2E),   "Del",         "Delete"),
    key("Home",               102, Vk(0x24),   "Home",        "Home"),
    key("End",                107, Vk(0x23),   "End",         "End"),
    key("PageUp",             104, Vk(0x21),   "PgUp",        "Page_Up"),
    key("PageDown",           109, Vk(0x22),   "PgDn",        "Page_Down"),
    key("ArrowUp",            103, Vk(0x26),   "↑",           "Up"),
    key("ArrowDown",          108, Vk(0x28),   "↓",           "Down"),
    key("ArrowLeft",          105, Vk(0x25),   "←",           "Left"),
    key("ArrowRight",         106, Vk(0x27),   "→",           "Right"),
    key("PrintScreen",        99,  Vk(0x2C),   "PrtSc",       "Print"),
    key("ScrollLock",         70,  Vk(0x91),   "Scroll Lock", "Scroll_Lock"),
    key("Pause",              119, Vk(0x13),   "Pause",       "Pause").alone(),
    key("ContextMenu",        127, Vk(0x5D),   "Menu",        "Menu").watched(),
    // F1 to F24
    key("F1",                 59,  Vk(0x70),   "F1",          "F1").alone(),
    key("F2",                 60,  Vk(0x71),   "F2",          "F2").alone(),
    key("F3",                 61,  Vk(0x72),   "F3",          "F3").alone(),
    key("F4",                 62,  Vk(0x73),   "F4",          "F4").alone(),
    key("F5",                 63,  Vk(0x74),   "F5",          "F5").alone(),
    key("F6",                 64,  Vk(0x75),   "F6",          "F6").alone(),
    key("F7",                 65,  Vk(0x76),   "F7",          "F7").alone(),
    key("F8",                 66,  Vk(0x77),   "F8",          "F8").alone(),
    key("F9",                 67,  Vk(0x78),   "F9",          "F9").alone(),
    key("F10",                68,  Vk(0x79),   "F10",         "F10").alone(),
    key("F11",                87,  Vk(0x7A),   "F11",         "F11").alone(),
    key("F12",                88,  Vk(0x7B),   "F12",         "F12").alone(),
    key("F13",                183, Vk(0x7C),   "F13",         "F13").alone(),
    key("F14",                184, Vk(0x7D),   "F14",         "F14").alone(),
    key("F15",                185, Vk(0x7E),   "F15",         "F15").alone(),
    key("F16",                186, Vk(0x7F),   "F16",         "F16").alone(),
    key("F17",                187, Vk(0x80),   "F17",         "F17").alone(),
    key("F18",                188, Vk(0x81),   "F18",         "F18").alone(),
    key("F19",                189, Vk(0x82),   "F19",         "F19").alone(),
    key("F20",                190, Vk(0x83),   "F20",         "F20").alone(),
    key("F21",                191, Vk(0x84),   "F21",         "F21").alone(),
    key("F22",                192, Vk(0x85),   "F22",         "F22").alone(),
    key("F23",                193, Vk(0x86),   "F23",         "F23").alone(),
    key("F24",                194, Vk(0x87),   "F24",         "F24").alone(),
    // the number pad
    key("NumLock",            69,  Vk(0x90),   "Num Lock",    "Num_Lock").watched(),
    key("Numpad0",            82,  Vk(0x60),   "Num 0",       "KP_0"),
    key("Numpad1",            79,  Vk(0x61),   "Num 1",       "KP_1"),
    key("Numpad2",            80,  Vk(0x62),   "Num 2",       "KP_2"),
    key("Numpad3",            81,  Vk(0x63),   "Num 3",       "KP_3"),
    key("Numpad4",            75,  Vk(0x64),   "Num 4",       "KP_4"),
    key("Numpad5",            76,  Vk(0x65),   "Num 5",       "KP_5"),
    key("Numpad6",            77,  Vk(0x66),   "Num 6",       "KP_6"),
    key("Numpad7",            71,  Vk(0x67),   "Num 7",       "KP_7"),
    key("Numpad8",            72,  Vk(0x68),   "Num 8",       "KP_8"),
    key("Numpad9",            73,  Vk(0x69),   "Num 9",       "KP_9"),
    key("NumpadAdd",          78,  Vk(0x6B),   "Num +",       "KP_Add"),
    key("NumpadSubtract",     74,  Vk(0x6D),   "Num −",       "KP_Subtract"),
    key("NumpadMultiply",     55,  Vk(0x6A),   "Num ×",       "KP_Multiply"),
    key("NumpadDivide",       98,  Vk(0x6F),   "Num ÷",       "KP_Divide"),
    key("NumpadDecimal",      83,  Vk(0x6E),   "Num .",       "KP_Decimal"),
    key("NumpadEnter",        96,  Vk(0x0D),   "Num ⏎",       "KP_Enter").watched(),
    // sound, music and browser keys
    key("AudioVolumeMute",    113, Vk(0xAD),   "Mute",        "XF86AudioMute").alone(),
    key("AudioVolumeDown",    114, Vk(0xAE),   "Vol −",       "XF86AudioLowerVolume").alone(),
    key("AudioVolumeUp",      115, Vk(0xAF),   "Vol +",       "XF86AudioRaiseVolume").alone(),
    key("MediaTrackNext",     163, Vk(0xB0),   "⏭",           "XF86AudioNext").alone(),
    key("MediaTrackPrevious", 165, Vk(0xB1),   "⏮",           "XF86AudioPrev").alone(),
    key("MediaStop",          166, Vk(0xB2),   "⏹",           "XF86AudioStop").alone(),
    key("MediaPlayPause",     164, Vk(0xB3),   "⏯",           "XF86AudioPlay").alone(),
    key("LaunchMail",         155, Vk(0xB4),   "Mail",        "XF86Mail").alone().watched(),
    key("LaunchApp2",         140, Vk(0xB7),   "Calc",        "XF86Calculator").alone().watched(),
    key("BrowserBack",        158, Vk(0xA6),   "Back",        "XF86Back").alone().watched(),
    key("BrowserForward",     159, Vk(0xA7),   "Forward",     "XF86Forward").alone().watched(),
    key("BrowserRefresh",     173, Vk(0xA8),   "Refresh",     "XF86Reload").alone().watched(),
    key("BrowserSearch",      217, Vk(0xAA),   "Search",      "XF86Search").alone().watched(),
    key("BrowserHome",        172, Vk(0xAC),   "Home page",   "XF86HomePage").alone().watched(),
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
