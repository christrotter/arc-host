//! Keycodes as text, and the numbers they stand for.

use crate::keycode_table::{FUNCTIONS, KEYCODES, MODS};

/// What a key does, as `layers.json` and `profiles.json` write it: a QMK keycode (`KC_A`), one of QMK's keycode functions
/// (`LGUI(LSFT(KC_P))`, `MO(_NAV)`, `LT(_NAV, KC_SPC)`), a named keycode of the setup or the keyboard, or a number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Keycode(pub String);

impl Keycode {
    /// Does nothing, and nothing else is done instead.
    pub fn nothing() -> Keycode {
        Keycode("KC_NO".into())
    }

    /// Whether this name is in it.
    pub fn has(&self, name: &str) -> bool {
        names_in(&self.0).any(|one| one == name)
    }
}

/// `KC_TRNS`: do what the layer below does.
pub const TRANSPARENT: u16 = 0x0001;

/// Whether it turns the computer's volume up or down, also with modifiers (which make macOS's steps smaller).
pub fn is_volume(number: u16) -> bool {
    // QMK's KC_KB_VOLUME_UP and _DOWN, and KC_VOLU and KC_VOLD
    number <= 0x1FFF && matches!(number as u8, 0x80 | 0x81 | 0xA9 | 0xAA)
}

/// What a keycode function's argument is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arg {
    Keycode,
    Layer,
    Mods,
    Number,
}

/// One of QMK's keycode functions: its value is `base | ((arg & mask) << shift)` over its arguments.
pub struct Function {
    pub name: &'static str,
    pub base: u16,
    pub args: &'static [(Arg, u16, u8)],
}

/// A keycode's number: a number, a function with its arguments, one of QMK's names, or one that `own` knows.
pub fn keycode_number(text: &str, own: &dyn Fn(&str) -> Option<u16>) -> Result<u16, String> {
    let text = text.trim();
    if let Some(n) = number(text) {
        return Ok(n);
    }
    let Some((name, args)) = text.strip_suffix(')').and_then(|t| t.split_once('(')) else {
        return find(KEYCODES, text).or_else(|| own(text)).ok_or_else(|| format!("there's no keycode {text}"));
    };
    let name = name.trim();
    let Ok(at) = FUNCTIONS.binary_search_by_key(&name, |f| f.name) else {
        return Err(format!("there's no keycode function {name} (in {text})"));
    };
    let Function { base, args: takes, .. } = &FUNCTIONS[at];
    let args = split_args(args);
    if args.len() != takes.len() {
        return Err(format!("{name}() takes {} argument(s), not {} (in {text})", takes.len(), args.len()));
    }
    let mut value = *base;
    for (arg, (kind, mask, shift)) in args.into_iter().zip(*takes) {
        let v = match kind {
            Arg::Keycode => keycode_number(arg, own)?,
            Arg::Mods => mods(arg)?,
            Arg::Layer => number(arg).ok_or_else(|| format!("there's no layer {arg} (in {text})"))?,
            Arg::Number => number(arg).ok_or_else(|| format!("{arg} isn't a number (in {text})"))?,
        };
        // a bit the function would drop is a mistake (LT(1, KC_TILD) can't shift), unless the function sets it itself
        // (LSFT(KC_TILD) is shifted anyway)
        let dropped = v & !mask & if *shift == 0 { !base } else { 0xFFFF };
        if dropped != 0 {
            return Err(format!("{arg} doesn't fit in {name}() (in {text})"));
        }
        value |= (v & mask) << shift;
    }
    Ok(value)
}

/// QMK's names for keycodes, with their numbers. Some have several.
pub fn keycode_names() -> impl Iterator<Item = (&'static str, u16)> {
    KEYCODES.iter().copied()
}

/// Whether QMK has something by this name: a keycode, a function or a modifier.
pub fn is_qmks_name(name: &str) -> bool {
    let is_function = FUNCTIONS.binary_search_by_key(&name, |function| function.name).is_ok();
    is_function || find(KEYCODES, name).or(find(MODS, name)).is_some()
}

/// `text` with each name that `with` knows replaced by what it gives.
pub fn replace_names(text: &str, with: &dyn Fn(&str) -> Option<String>) -> String {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = rest.find(|c| is_name(c) != is_name(first)).unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        match is_name(first).then(|| with(run)).flatten() {
            Some(new) => out.push_str(&new),
            None => out.push_str(run),
        }
        rest = after;
    }
    out
}

/// The names in a keycode's text, functions' included.
pub fn names_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|n| !n.is_empty())
}

fn number(text: &str) -> Option<u16> {
    let text = text.trim();
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u16::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// The mods OSM(), MT() and LM() take: `MOD_*` names or numbers, joined with `|`.
fn mods(text: &str) -> Result<u16, String> {
    text.split('|').map(str::trim).try_fold(0, |all, name| {
        let one = find(MODS, name).or_else(|| number(name)).ok_or_else(|| format!("there's no modifier {name}"))?;
        Ok(all | one)
    })
}

fn find(table: &[(&str, u16)], name: &str) -> Option<u16> {
    table.binary_search_by_key(&name, |(n, _)| n).ok().map(|i| table[i].1)
}

/// A function's arguments: split at the commas that aren't inside another call.
fn split_args(text: &str) -> Vec<&str> {
    let (mut args, mut depth, mut start) = (vec![], 0, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(text[start..].trim());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume() {
        let number = |text| keycode_number(text, &|_| None).unwrap();
        for text in ["KC_VOLU", "KC_VOLD", "KC_KB_VOLUME_UP", "KC_KB_VOLUME_DOWN", "LSFT(LALT(KC_VOLU))"] {
            assert!(is_volume(number(text)), "{text}");
        }
        for text in ["KC_NO", "KC_MUTE", "KC_KB_MUTE", "KC_BRIU", "LT(1, KC_VOLU)", "MO(1)"] {
            assert!(!is_volume(number(text)), "{text}");
        }
    }

    fn read(text: &str) -> Result<u16, String> {
        keycode_number(text, &|name| (name == "ALT_TAB").then_some(0x7E40))
    }

    #[test]
    fn numbers() {
        for (text, n) in [
            ("KC_A", 0x0004),
            ("_______", TRANSPARENT),
            ("XXXXXXX", 0),
            (" LGUI(LSFT(KC_P)) ", 0x0A13),
            ("MO(3)", 0x5223),
            ("LT(2, KC_SPC)", 0x422C),
            ("MT(MOD_LCTL | MOD_LSFT, KC_A)", 0x2304),
            ("OSM(MOD_LGUI)", 0x52A8),
            ("LSFT(KC_TILD)", 0x0235),
            ("ALT_TAB", 0x7E40),
            ("LGUI(ALT_TAB)", 0x7E40),
            ("0x7e01", 0x7E01),
            ("41", 41),
        ] {
            assert_eq!(read(text), Ok(n), "{text}");
        }
    }

    #[test]
    fn mistakes_say_why() {
        for (text, why) in [
            ("KC_NOPE", "there's no keycode KC_NOPE"),
            ("NOPE(KC_A)", "there's no keycode function NOPE (in NOPE(KC_A))"),
            ("LT(KC_A)", "LT() takes 2 argument(s), not 1 (in LT(KC_A))"),
            ("MO(_NAV)", "there's no layer _NAV (in MO(_NAV))"),
            ("LT(1, KC_TILD)", "KC_TILD doesn't fit in LT() (in LT(1, KC_TILD))"),
            ("OSM(MOD_CMD)", "there's no modifier MOD_CMD"),
            ("", "there's no keycode "),
        ] {
            assert_eq!(read(text), Err(why.to_string()), "{text}");
        }
    }

    #[test]
    fn the_tables_are_sorted() {
        assert!(KEYCODES.is_sorted_by(|a, b| a.0 < b.0));
        assert!(MODS.is_sorted_by(|a, b| a.0 < b.0));
        assert!(FUNCTIONS.is_sorted_by(|a, b| a.name < b.name));
    }

    #[test]
    fn names_are_replaced_whole() {
        let with = |n: &str| (n == "NAV").then(|| "4".to_string());
        assert_eq!(replace_names("LT(NAV, KC_NAV) | NAV", &with), "LT(4, KC_NAV) | 4");
        assert_eq!(names_in("LT(_NAV, KC_A)").collect::<Vec<_>>(), ["LT", "_NAV", "KC_A"]);
    }
}
