//! QMK's keycodes in words. QMK has them only as names and numbers.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use model::keycode_names;

/// One of QMK's keycodes.
#[derive(Debug)]
pub struct Code {
    /// the name for it that the app writes
    pub name: &'static str,
    pub number: u16,
    /// its other names
    pub also: Vec<&'static str>,
    pub cap: String,
    /// what it does
    pub title: String,
    /// the key that types it, by the name that browsers have for keys
    key: &'static str,
}

impl Code {
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        [self.name].into_iter().chain(self.also.iter().copied())
    }
}

/// The keycodes in the groups that they're listed in: the name, the cap, what it does, and the key that types it. A cap or
/// title that's left out is made from the name.
#[rustfmt::skip]
#[allow(clippy::type_complexity)]
const GROUPS: &[(&str, &[(&str, &str, &str, &str)])] = &[
    ("Letters and numbers", &[
        ("KC_A", "", "", "KeyA"), ("KC_B", "", "", "KeyB"), ("KC_C", "", "", "KeyC"), ("KC_D", "", "", "KeyD"),
        ("KC_E", "", "", "KeyE"), ("KC_F", "", "", "KeyF"), ("KC_G", "", "", "KeyG"), ("KC_H", "", "", "KeyH"),
        ("KC_I", "", "", "KeyI"), ("KC_J", "", "", "KeyJ"), ("KC_K", "", "", "KeyK"), ("KC_L", "", "", "KeyL"),
        ("KC_M", "", "", "KeyM"), ("KC_N", "", "", "KeyN"), ("KC_O", "", "", "KeyO"), ("KC_P", "", "", "KeyP"),
        ("KC_Q", "", "", "KeyQ"), ("KC_R", "", "", "KeyR"), ("KC_S", "", "", "KeyS"), ("KC_T", "", "", "KeyT"),
        ("KC_U", "", "", "KeyU"), ("KC_V", "", "", "KeyV"), ("KC_W", "", "", "KeyW"), ("KC_X", "", "", "KeyX"),
        ("KC_Y", "", "", "KeyY"), ("KC_Z", "", "", "KeyZ"),
        ("KC_1", "", "", "Digit1"), ("KC_2", "", "", "Digit2"), ("KC_3", "", "", "Digit3"), ("KC_4", "", "", "Digit4"),
        ("KC_5", "", "", "Digit5"), ("KC_6", "", "", "Digit6"), ("KC_7", "", "", "Digit7"), ("KC_8", "", "", "Digit8"),
        ("KC_9", "", "", "Digit9"), ("KC_0", "", "", "Digit0"),
    ]),
    ("Editing and moving", &[
        ("KC_SPC", "␣", "Space", "Space"),
        ("KC_ENT", "⏎", "Return", "Enter"),
        ("KC_TAB", "⇥", "Tab", "Tab"),
        ("KC_ESC", "esc", "Escape", "Escape"),
        ("KC_BSPC", "⌫", "Backspace", "Backspace"),
        ("KC_DEL", "⌦", "Forward delete", "Delete"),
        ("KC_LEFT", "←", "Left arrow", "ArrowLeft"),
        ("KC_RGHT", "→", "Right arrow", "ArrowRight"),
        ("KC_UP", "↑", "Up arrow", "ArrowUp"),
        ("KC_DOWN", "↓", "Down arrow", "ArrowDown"),
        ("KC_HOME", "home", "Home", "Home"),
        ("KC_END", "end", "End", "End"),
        ("KC_PGUP", "PgUp", "Page up", "PageUp"),
        ("KC_PGDN", "PgDn", "Page down", "PageDown"),
        ("KC_INS", "ins", "Insert", "Insert"),
        ("KC_CAPS", "caps", "Caps lock", "CapsLock"),
        ("CW_TOGG", "caps word", "Capitals until the end of the word", ""),
        ("QK_REP", "repeat", "The last key again", ""),
        ("QK_AREP", "repeat back", "The opposite of the last key, such as left after right", ""),
        ("QK_LOCK", "lock key", "Holds down the next key that's pressed, until that one is pressed again", ""),
        ("KC_UNDO", "undo", "The Undo key that some keyboards have", ""),
        ("KC_CUT", "cut", "The Cut key that some keyboards have", ""),
        ("KC_COPY", "copy", "The Copy key that some keyboards have", ""),
        ("KC_PSTE", "paste", "The Paste key that some keyboards have", ""),
    ]),
    ("Modifiers", &[
        ("KC_LGUI", "⌘", "Left command", "MetaLeft"),
        ("KC_LSFT", "⇧", "Left shift", "ShiftLeft"),
        ("KC_LCTL", "⌃", "Left control", "ControlLeft"),
        ("KC_LALT", "⌥", "Left option", "AltLeft"),
        ("KC_RGUI", "⌘", "Right command", "MetaRight"),
        ("KC_RSFT", "⇧", "Right shift", "ShiftRight"),
        ("KC_RCTL", "⌃", "Right control", "ControlRight"),
        ("KC_RALT", "⌥", "Right option", "AltRight"),
        ("OS_LGUI", "OSM ⌘", "⌘ for the next key", ""),
        ("OS_LSFT", "OSM ⇧", "⇧ for the next key", ""),
        ("OS_LCTL", "OSM ⌃", "⌃ for the next key", ""),
        ("OS_LALT", "OSM ⌥", "⌥ for the next key", ""),
        ("KC_MEH", "⌃⌥⇧", "Meh: control, option and shift", ""),
        ("KC_HYPR", "⌃⌥⇧⌘", "Hyper: control, option, shift and command", ""),
    ]),
    ("Symbols", &[
        ("KC_MINS", "-", "Hyphen or minus", "Minus"),
        ("KC_EQL", "=", "Equals", "Equal"),
        ("KC_LBRC", "[", "Left square bracket", "BracketLeft"),
        ("KC_RBRC", "]", "Right square bracket", "BracketRight"),
        ("KC_BSLS", "\\", "Backslash", "Backslash"),
        ("KC_SCLN", ";", "Semicolon", "Semicolon"),
        ("KC_QUOT", "'", "Apostrophe", "Quote"),
        ("KC_GRV", "`", "Backtick", "Backquote"),
        ("KC_COMM", ",", "Comma", "Comma"),
        ("KC_DOT", ".", "Period", "Period"),
        ("KC_SLSH", "/", "Slash", "Slash"),
        ("KC_EXLM", "!", "Exclamation mark", ""),
        ("KC_AT", "@", "At sign", ""),
        ("KC_HASH", "#", "Hash or pound sign", ""),
        ("KC_DLR", "$", "Dollar sign", ""),
        ("KC_PERC", "%", "Percent sign", ""),
        ("KC_CIRC", "^", "Caret", ""),
        ("KC_AMPR", "&", "Ampersand", ""),
        ("KC_ASTR", "*", "Asterisk or star", ""),
        ("KC_LPRN", "(", "Left parenthesis", ""),
        ("KC_RPRN", ")", "Right parenthesis", ""),
        ("KC_UNDS", "_", "Underscore", ""),
        ("KC_PLUS", "+", "Plus", ""),
        ("KC_LCBR", "{", "Left curly brace", ""),
        ("KC_RCBR", "}", "Right curly brace", ""),
        ("KC_PIPE", "|", "Vertical bar", ""),
        ("KC_COLN", ":", "Colon", ""),
        ("KC_DQUO", "\"", "Quotation mark", ""),
        ("KC_TILD", "~", "Tilde", ""),
        ("KC_LABK", "<", "Less than", ""),
        ("KC_RABK", ">", "Greater than", ""),
        ("KC_QUES", "?", "Question mark", ""),
        ("KC_NUBS", "\\ iso", "The key next to the left shift on European keyboards", "IntlBackslash"),
        ("KC_NUHS", "# iso", "The key next to Return on European keyboards", ""),
    ]),
    ("Function keys", &[
        ("KC_F1", "", "", "F1"), ("KC_F2", "", "", "F2"), ("KC_F3", "", "", "F3"), ("KC_F4", "", "", "F4"),
        ("KC_F5", "", "", "F5"), ("KC_F6", "", "", "F6"), ("KC_F7", "", "", "F7"), ("KC_F8", "", "", "F8"),
        ("KC_F9", "", "", "F9"), ("KC_F10", "", "", "F10"), ("KC_F11", "", "", "F11"), ("KC_F12", "", "", "F12"),
        ("KC_F13", "", "", "F13"), ("KC_F14", "", "", "F14"), ("KC_F15", "", "", "F15"), ("KC_F16", "", "", "F16"),
        ("KC_F17", "", "", "F17"), ("KC_F18", "", "", "F18"), ("KC_F19", "", "", "F19"), ("KC_F20", "", "", "F20"),
        ("KC_F21", "", "", "F21"), ("KC_F22", "", "", "F22"), ("KC_F23", "", "", "F23"), ("KC_F24", "", "", "F24"),
    ]),
    ("Sound, media and screen", &[
        ("KC_VOLU", "vol+", "Volume up", ""),
        ("KC_VOLD", "vol−", "Volume down", ""),
        ("KC_MUTE", "mute", "Mute", ""),
        ("KC_MPLY", "⏯", "Play or pause", ""),
        ("KC_MNXT", "⏭", "Next track", ""),
        ("KC_MPRV", "⏮", "Previous track", ""),
        ("KC_MFFD", "⏩", "Fast forward", ""),
        ("KC_MRWD", "⏪", "Rewind", ""),
        ("KC_MSTP", "⏹", "Stops what's playing", ""),
        ("KC_EJCT", "⏏", "Eject", ""),
        ("KC_BRIU", "bright+", "Screen brightness up", ""),
        ("KC_BRID", "bright−", "Screen brightness down", ""),
        ("KC_MCTL", "mission", "Mission Control", ""),
        ("KC_LPAD", "launch", "Launchpad", ""),
        ("KC_ASST", "assist", "The computer's assistant, such as Siri", ""),
        ("KC_SLEP", "sleep", "Puts the computer to sleep", ""),
        ("KC_WAKE", "wake", "Wakes the computer up", ""),
        ("KC_PWR", "power", "The computer's power button", ""),
        ("KC_PSCR", "print", "Print screen", "PrintScreen"),
        ("KC_SCRL", "scroll lock", "Scroll lock, which a Mac takes as a darker screen", "ScrollLock"),
        ("KC_PAUS", "pause", "Pause, which a Mac takes as a brighter screen", "Pause"),
        ("KC_CALC", "calc", "The calculator", ""),
        ("KC_MAIL", "mail", "The mail app", ""),
        ("KC_APP", "menu", "The menu key, as a right click", "ContextMenu"),
    ]),
    ("Browser", &[
        ("KC_WBAK", "back", "Browser: back", ""),
        ("KC_WFWD", "forward", "Browser: forward", ""),
        ("KC_WREF", "reload", "Browser: reload", ""),
        ("KC_WSTP", "stop", "Browser: stop loading", ""),
        ("KC_WHOM", "homepage", "Browser: home page", ""),
        ("KC_WSCH", "search", "Browser: search", ""),
        ("KC_WFAV", "favourites", "Browser: favourites", ""),
    ]),
    ("Mouse", &[
        ("MS_BTN1", "click", "Left click", ""),
        ("MS_BTN2", "r click", "Right click", ""),
        ("MS_BTN3", "m click", "Middle click", ""),
        ("MS_BTN4", "back", "Mouse button 4, back in most apps", ""),
        ("MS_BTN5", "forward", "Mouse button 5, forward in most apps", ""),
        ("MS_BTN6", "btn 6", "Mouse button 6", ""),
        ("MS_BTN7", "btn 7", "Mouse button 7", ""),
        ("MS_BTN8", "btn 8", "Mouse button 8", ""),
        ("MS_WHLU", "scroll ↑", "Scrolls up", ""),
        ("MS_WHLD", "scroll ↓", "Scrolls down", ""),
        ("MS_WHLL", "scroll ←", "Scrolls left", ""),
        ("MS_WHLR", "scroll →", "Scrolls right", ""),
        ("MS_UP", "mouse ↑", "Moves the pointer up", ""),
        ("MS_DOWN", "mouse ↓", "Moves the pointer down", ""),
        ("MS_LEFT", "mouse ←", "Moves the pointer left", ""),
        ("MS_RGHT", "mouse →", "Moves the pointer right", ""),
        ("MS_ACL0", "mouse slow", "Slow pointer keys while it's held", ""),
        ("MS_ACL1", "mouse mid", "Medium pointer keys while it's held", ""),
        ("MS_ACL2", "mouse fast", "Fast pointer keys while it's held", ""),
    ]),
    ("Number pad", &[
        ("KC_P0", "0", "Number pad: 0", "Numpad0"), ("KC_P1", "1", "Number pad: 1", "Numpad1"),
        ("KC_P2", "2", "Number pad: 2", "Numpad2"), ("KC_P3", "3", "Number pad: 3", "Numpad3"),
        ("KC_P4", "4", "Number pad: 4", "Numpad4"), ("KC_P5", "5", "Number pad: 5", "Numpad5"),
        ("KC_P6", "6", "Number pad: 6", "Numpad6"), ("KC_P7", "7", "Number pad: 7", "Numpad7"),
        ("KC_P8", "8", "Number pad: 8", "Numpad8"), ("KC_P9", "9", "Number pad: 9", "Numpad9"),
        ("KC_PDOT", ".", "Number pad: period", "NumpadDecimal"),
        ("KC_PCMM", ",", "Number pad: comma", "NumpadComma"),
        ("KC_PPLS", "+", "Number pad: plus", "NumpadAdd"),
        ("KC_PMNS", "-", "Number pad: minus", "NumpadSubtract"),
        ("KC_PAST", "*", "Number pad: times", "NumpadMultiply"),
        ("KC_PSLS", "/", "Number pad: divided by", "NumpadDivide"),
        ("KC_PEQL", "=", "Number pad: equals", "NumpadEqual"),
        ("KC_PENT", "⏎", "Number pad: Enter", "NumpadEnter"),
        ("KC_NUM", "num", "Num lock, or Clear on a Mac", "NumLock"),
    ]),
    ("Leds and haptics", &[
        ("RM_TOGG", "leds", "The leds' base effect on or off", ""),
        ("RM_NEXT", "effect+", "The next base effect", ""),
        ("RM_PREV", "effect−", "The previous base effect", ""),
        ("RM_VALU", "leds+", "Led brightness up", ""),
        ("RM_VALD", "leds−", "Led brightness down", ""),
        ("RM_HUEU", "hue+", "The base effect's next hue", ""),
        ("RM_HUED", "hue−", "The base effect's previous hue", ""),
        ("RM_SATU", "sat+", "The base effect in a stronger colour", ""),
        ("RM_SATD", "sat−", "The base effect in a paler colour", ""),
        ("RM_SPDU", "speed+", "A faster base effect", ""),
        ("RM_SPDD", "speed−", "A slower base effect", ""),
        ("HF_TOGG", "haptics", "Haptics on or off", ""),
        ("HF_ON", "haptics on", "Haptics on", ""),
        ("HF_OFF", "haptics off", "Haptics off", ""),
    ]),
    ("The keyboard itself", &[
        ("QK_LLCK", "lock layer", "Keeps the layer that's held on, or lets go of it", ""),
        ("QK_RBT", "restart", "Restarts the keyboard", ""),
        ("QK_BOOT", "bootloader", "Restarts the keyboard into its bootloader, to be flashed", ""),
        ("EE_CLR", "clear", "Clears the settings that the keyboard keeps outside its files", ""),
        ("DB_TOGG", "debug", "Debug messages on or off", ""),
        ("NK_TOGG", "nkro", "Whether more than six keys at once can count", ""),
    ]),
];

/// Whether a tap / hold's hold keeps this down for as long as its key is. The firmware taps anything else once.
pub fn stays_down(number: u16, first_behaviour: u16) -> bool {
    match number {
        // a modifier, one or some with a layer or a key, a layer while it's held
        0xE0..=0xE7 | 0x2000..=0x51FF | 0x5220..=0x523F => true,
        // some without a key
        0x0100..=0x1FFF => number & 0xFF == 0,
        // the keyboard's own
        _ => (0x7E00..first_behaviour).contains(&number),
    }
}

/// What the user should know before a key gets one of these.
pub fn warning(number: u16) -> Option<&'static str> {
    match number {
        0x7C00 => Some("One press, and the keyboard stops until it's flashed or restarted."),
        0x7C03 => Some("One press, and the keyboard's own settings are gone."),
        _ => None,
    }
}

/// Names that aren't one key: where a range starts, and slots that a firmware fills in under its own names. And keys for
/// what this keyboard doesn't have: swapped hands, MIDI, a sequencer and steno.
fn is_no_key(number: u16) -> bool {
    matches!(
        number,
        0..=1 | 0x0100 | 0x0200 | 0x0400 | 0x0800 | 0x1100..=0x57FF | 0x7100..=0x73FF | 0x74C0..=0x757F | 0x77C0 | 0x7E00..
    )
}

fn words_of(name: &str) -> String {
    let start = ["KC_", "QK_", "RGB_"].into_iter().find_map(|start| name.strip_prefix(start)).unwrap_or(name);
    start.replace('_', " ").to_lowercase()
}

/// Every keycode with a name of its own, by group. The last group has what nobody wrote words for.
pub static CODES: LazyLock<Vec<(&'static str, Vec<Code>)>> = LazyLock::new(|| {
    let mut names = BTreeMap::<u16, Vec<&'static str>>::new();
    keycode_names().for_each(|(name, number)| names.entry(number).or_default().push(name));
    names.values_mut().for_each(|names| names.sort_by_key(|name| (name.len(), *name)));
    let mut number_of = BTreeMap::new();
    keycode_names().for_each(|(name, number)| _ = number_of.insert(name, number));
    let mut groups: Vec<_> = (GROUPS.iter())
        .map(|(group, codes)| {
            let code = |(name, cap, title, key): &(&'static str, &str, &str, &'static str)| {
                let number = number_of[name];
                let also = names.remove(&number).expect("each is listed once");
                let or_name =
                    |text: &str| if text.is_empty() { name.trim_start_matches("KC_") } else { text }.to_string();
                Code {
                    name,
                    number,
                    also: also.into_iter().filter(|other| other != name).collect(),
                    cap: or_name(cap),
                    title: or_name(title),
                    key,
                }
            };
            (*group, codes.iter().map(code).collect())
        })
        .collect();
    let rest = names.into_iter().filter(|(number, _)| !is_no_key(*number)).map(|(number, names)| {
        let longest = names.last().expect("each number has a name");
        Code {
            name: names[0],
            number,
            cap: words_of(names[0]).to_uppercase(),
            title: words_of(longest),
            also: names[1..].to_vec(),
            key: "",
        }
    });
    groups.push(("Everything else that QMK has", rest.collect()));
    groups
});

static BY_NUMBER: LazyLock<BTreeMap<u16, &'static Code>> =
    LazyLock::new(|| CODES.iter().flat_map(|(_, codes)| codes).map(|code| (code.number, code)).collect());

pub fn code(number: u16) -> Option<&'static Code> {
    BY_NUMBER.get(&number).copied()
}

/// The keycode of a key on a normal keyboard, by the name that browsers have for it.
pub fn typed(key: &str) -> Option<&'static Code> {
    CODES.iter().flat_map(|(_, codes)| codes).find(|code| code.key == key && !key.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_has_words() {
        let all: Vec<_> = CODES.iter().flat_map(|(_, codes)| codes).collect();
        assert_eq!(BY_NUMBER.len(), all.len(), "one is there twice");
        assert!(all.iter().all(|code| !code.cap.is_empty() && !code.title.is_empty()));
        let words = |number| code(number).map(|code| (code.name, code.cap.as_str(), code.title.as_str()));
        assert_eq!(words(0x0004), Some(("KC_A", "A", "A")));
        assert_eq!(words(0x0028), Some(("KC_ENT", "⏎", "Return")));
        assert_eq!(words(0x021E), Some(("KC_EXLM", "!", "Exclamation mark")));
        assert_eq!(words(0x7C52), Some(("CM_TOGG", "CM TOGG", "combo toggle")));
        assert_eq!(code(0x0028).unwrap().also, ["KC_ENTER"]);
        for no_key in [0x0000, 0x0001, 0x0100, 0x0200, 0x2000, 0x4000, 0x5220, 0x52A0, 0x56F0, 0x7110, 0x7E40, 0xC000] {
            assert!(code(no_key).is_none(), "{no_key:04X}");
        }
        for key in [0x0700, 0x0F00, 0x52A2, 0x7000, 0x7C00] {
            assert!(code(key).is_some(), "{key:04X}");
        }
    }

    #[test]
    fn keys_that_type_one() {
        assert_eq!(typed("KeyC").unwrap().name, "KC_C");
        assert_eq!(typed("NumpadEnter").unwrap().name, "KC_PENT");
        assert!(typed("").is_none() && typed("KeyÄ").is_none());
        let keys: Vec<_> = CODES.iter().flat_map(|(_, codes)| codes).map(|code| code.key).collect();
        let keys: Vec<_> = keys.into_iter().filter(|key| !key.is_empty()).collect();
        assert_eq!(keys.iter().collect::<std::collections::BTreeSet<_>>().len(), keys.len(), "a key types two");
    }
}
