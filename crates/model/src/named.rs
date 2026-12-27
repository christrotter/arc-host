//! Keycodes under a name of their own.

use std::collections::BTreeMap;

use crate::shortcuts::on_windows;
use crate::{Keycode, Led, Place, Problem};

/// A keycode under a name of its own, for any key on any layer to use.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedKeycode {
    pub does: Does,
    /// what it does instead on an OS other than macOS
    pub on: BTreeMap<Os, Does>,
    /// what the app sets the led of a key to when it's given this
    pub led: Option<Led>,
    pub detail: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
}

/// What a named keycode does. The first six are a QMK keycode ([`Does::expression`]). The keyboard runs the next three
/// itself ([`behaviours`]). The last two only describe a keycode that has its name already.
#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Combo {
        mods: Vec<Mod>,
        key: Keycode,
    },
    ModTap {
        mods: Vec<Mod>,
        tap: Keycode,
        hold_mode: Option<HoldMode>,
    },
    LayerTap {
        layer: String,
        tap: Keycode,
        hold_mode: Option<HoldMode>,
    },
    LayerKey {
        op: LayerOp,
        layer: String,
    },
    OneShot(OneShot),
    Alias(Keycode),
    Text(String),
    Macro(Vec<Step>),
    TapHold(TapHold),
    /// one of the keyboard's own
    Action,
    /// one of QMK's
    Qmk,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OneShot {
    Mods(Vec<Mod>),
    Layer(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TapHold {
    pub tap: Option<Keycode>,
    pub hold: Option<Keycode>,
    pub double_tap: Option<Keycode>,
    pub tap_then_hold: Option<Keycode>,
    /// how long until a tap is a hold, 0-5,000 ms; 0 or none is the keyboard's setting
    pub term: Option<u32>,
    pub hold_mode: Option<HoldMode>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Text(String),
    Tap(Keycode),
    Down(Keycode),
    Up(Keycode),
    /// 0-10,000 ms
    Wait(u32),
}

impl Step {
    fn keycode(&self) -> Option<&Keycode> {
        match self {
            Step::Tap(keycode) | Step::Down(keycode) | Step::Up(keycode) => Some(keycode),
            Step::Text(_) | Step::Wait(_) => None,
        }
    }

    fn keycode_mut(&mut self) -> Option<&mut Keycode> {
        match self {
            Step::Tap(keycode) | Step::Down(keycode) | Step::Up(keycode) => Some(keycode),
            Step::Text(_) | Step::Wait(_) => None,
        }
    }
}

/// How a key that's one thing tapped and another held decides which it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldMode {
    Vial = 1,
    Permissive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Cmd,
    Shift,
    Ctrl,
    Option,
    RCmd,
    RShift,
    RCtrl,
    ROption,
}

/// Whether a keycode can have this name. It's one word where a key's keycode is read, on the old host too.
pub fn is_keycode_name(name: &str) -> bool {
    let is_word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_word && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.len() <= 24
}

/// What a layer key does to its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerOp {
    /// on while it's held
    Mo,
    /// on or off
    Tg,
    /// on, with every other one off
    To,
    /// on while it's held, or on or off after a few taps
    Tt,
    /// the bottom layer from now on
    Df,
    /// on for one key
    Osl,
}

/// The most the keyboard holds of these (`CUSTOM_KEYCODES_*` in its `config.h`), and the most bytes their texts and
/// macros take there.
pub const MAX_BEHAVIOURS: usize = 64;
pub const MAX_STEP_BYTES: usize = 4096;

impl HoldMode {
    pub const ALL: [(&'static str, HoldMode); 2] = [("vial", HoldMode::Vial), ("permissive", HoldMode::Permissive)];
}

impl Mod {
    pub const ALL: [(&'static str, Mod); 8] = [
        ("cmd", Mod::Cmd),
        ("shift", Mod::Shift),
        ("ctrl", Mod::Ctrl),
        ("option", Mod::Option),
        ("rcmd", Mod::RCmd),
        ("rshift", Mod::RShift),
        ("rctrl", Mod::RCtrl),
        ("roption", Mod::ROption),
    ];

    /// QMK's function for it, and its `MOD_` name's end.
    fn qmk(self) -> &'static str {
        ["LGUI", "LSFT", "LCTL", "LALT", "RGUI", "RSFT", "RCTL", "RALT"][self as usize]
    }

    pub(crate) fn is_right(self) -> bool {
        self as usize >= Mod::RCmd as usize
    }
}

impl LayerOp {
    /// By QMK's functions' names.
    pub const ALL: [(&'static str, LayerOp); 6] = [
        ("MO", LayerOp::Mo),
        ("TG", LayerOp::Tg),
        ("TO", LayerOp::To),
        ("TT", LayerOp::Tt),
        ("DF", LayerOp::Df),
        ("OSL", LayerOp::Osl),
    ];

    fn qmk(self) -> &'static str {
        Self::ALL[self as usize].0
    }
}

/// `MOD_A | MOD_B`, as MT() and OSM() take them.
fn mask(mods: &[Mod]) -> Result<String, String> {
    if mods.is_empty() {
        return Err("it has no modifiers".into());
    }
    // QMK has one bit for "right", for all of them
    if mods.iter().any(|m| m.is_right() != mods[0].is_right()) {
        return Err("left and right modifiers can't be mixed here".into());
    }
    Ok(mods.iter().map(|m| format!("MOD_{}", m.qmk())).collect::<Vec<_>>().join(" | "))
}

impl NamedKeycode {
    /// What it does on an OS: what the setup has for that one, or else what a shortcut of the template's is there. `name`
    /// is its own.
    pub fn does_on(&self, name: &str, os: Os) -> &Does {
        let templates = || (os == Os::Windows).then(|| on_windows(name, &self.does)).flatten();
        self.on.get(&os).or_else(templates).unwrap_or(&self.does)
    }

    /// Every keycode that's in it, on any OS.
    pub fn keycodes(&self) -> impl Iterator<Item = &Keycode> {
        [&self.does].into_iter().chain(self.on.values()).flat_map(Does::keycodes)
    }

    pub fn keycodes_mut(&mut self) -> impl Iterator<Item = &mut Keycode> {
        [&mut self.does].into_iter().chain(self.on.values_mut()).flat_map(Does::keycodes_mut)
    }
}

impl Does {
    /// The QMK keycode it's a name for, layers by name; `None` for one the keyboard runs and for a description.
    pub fn expression(&self) -> Result<Option<String>, String> {
        Ok(Some(match self {
            Does::Combo { mods, key } => {
                mods.iter().rev().fold(key.0.clone(), |inner, m| format!("{}({inner})", m.qmk()))
            }
            Does::ModTap { mods, tap, .. } => format!("MT({}, {})", mask(mods)?, tap.0),
            Does::LayerTap { layer, tap, .. } => format!("LT({layer}, {})", tap.0),
            Does::LayerKey { op, layer } => format!("{}({layer})", op.qmk()),
            Does::OneShot(OneShot::Mods(mods)) => format!("OSM({})", mask(mods)?),
            Does::OneShot(OneShot::Layer(layer)) => format!("OSL({layer})"),
            Does::Alias(keycode) => keycode.0.clone(),
            Does::Text(_) | Does::Macro(_) | Does::TapHold(_) | Does::Action | Does::Qmk => return Ok(None),
        }))
    }

    fn keycodes(&self) -> Vec<&Keycode> {
        match self {
            Does::Combo { key: k, .. } | Does::ModTap { tap: k, .. } | Does::LayerTap { tap: k, .. } => vec![k],
            Does::Alias(keycode) => vec![keycode],
            Does::Macro(steps) => steps.iter().filter_map(Step::keycode).collect(),
            Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, .. }) => {
                [tap, hold, double_tap, tap_then_hold].into_iter().flatten().collect()
            }
            Does::LayerKey { .. } | Does::OneShot(_) | Does::Text(_) | Does::Action | Does::Qmk => vec![],
        }
    }

    fn keycodes_mut(&mut self) -> Vec<&mut Keycode> {
        match self {
            Does::Combo { key: k, .. } | Does::ModTap { tap: k, .. } | Does::LayerTap { tap: k, .. } => vec![k],
            Does::Alias(keycode) => vec![keycode],
            Does::Macro(steps) => steps.iter_mut().filter_map(Step::keycode_mut).collect(),
            Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, .. }) => {
                [tap, hold, double_tap, tap_then_hold].into_iter().flatten().collect()
            }
            Does::LayerKey { .. } | Does::OneShot(_) | Does::Text(_) | Does::Action | Does::Qmk => vec![],
        }
    }

    /// Whether the keyboard runs it, from a table of its own.
    pub fn is_behaviour(&self) -> bool {
        matches!(self, Does::Text(_) | Does::Macro(_) | Does::TapHold(_))
    }

    /// A mod-tap's or layer-tap's own hold mode.
    pub fn tap_hold_mode(&self) -> Option<HoldMode> {
        match self {
            Does::ModTap { hold_mode, .. } | Does::LayerTap { hold_mode, .. } => *hold_mode,
            _ => None,
        }
    }

    /// The bytes a behaviour's steps take on the keyboard, or what's wrong with it. A tap / hold can't be inside another
    /// or in a macro, as the keyboard runs one at a time.
    pub(crate) fn check(&self, is_tap_hold: impl Fn(&Keycode) -> bool) -> Result<usize, String> {
        let no_nesting = |what: &str, keycode: &Keycode| match is_tap_hold(keycode) {
            true => {
                Err(format!("its {what} is {}, and a tap / hold can't be inside another keycode", keycode.0.trim()))
            }
            false => Ok(()),
        };
        match self {
            Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, term, hold_mode: _ }) => {
                for (what, keycode) in
                    [("tap", tap), ("hold", hold), ("double tap", double_tap), ("tap, then hold", tap_then_hold)]
                {
                    keycode.iter().try_for_each(|k| no_nesting(what, k))?;
                }
                if tap.is_none() && hold.is_none() {
                    return Err("a tap / hold needs a tap or a hold".into());
                }
                match term {
                    Some(ms @ 5001..) => Err(format!("its term is 0-5,000 ms, not {ms}")),
                    _ => Ok(0),
                }
            }
            Does::Text(text) => text_bytes(text),
            Does::Macro(steps) if steps.is_empty() => Err("it has no steps".into()),
            Does::Macro(steps) => steps.iter().try_fold(0, |bytes, step| {
                Ok(bytes
                    + match step {
                        Step::Text(text) => text_bytes(text)?,
                        Step::Tap(k) | Step::Down(k) | Step::Up(k) => no_nesting("step", k).map(|()| 3)?,
                        Step::Wait(ms @ 10_001..) => return Err(format!("a wait is 0-10,000 ms, not {ms}")),
                        Step::Wait(_) => 3,
                    })
            }),
            _ => Ok(0),
        }
    }
}

/// A text with its tag and its end. The keyboard types it with QMK's `send_string`.
fn text_bytes(text: &str) -> Result<usize, String> {
    match text.chars().find(|c| !matches!(c, ' '..='~' | '\n' | '\t')) {
        _ if text.is_empty() => Err("it has no text".into()),
        Some(c) => Err(format!("the keyboard can't type {c:?}, only printable ASCII, tabs and new lines")),
        None => Ok(text.len() + 2),
    }
}

/// The keycodes the keyboard runs, in the order it numbers them: by name, without the ones that are wrong or don't fit.
pub fn behaviours(keycodes: &BTreeMap<String, NamedKeycode>, os: Os) -> (Vec<(&str, &Does)>, Vec<Problem>) {
    let (mut good, mut problems, mut bytes) = (Vec::new(), Vec::new(), 0);
    let is_tap_hold = |k: &Keycode| {
        keycodes.get(k.0.trim()).is_some_and(|named| matches!(named.does_on(k.0.trim(), os), Does::TapHold(_)))
    };
    for (name, named) in keycodes {
        let does = named.does_on(name, os);
        if !does.is_behaviour() {
            continue;
        }
        let why = match does.check(is_tap_hold) {
            Err(why) => why,
            Ok(_) if good.len() == MAX_BEHAVIOURS => format!("the keyboard holds {MAX_BEHAVIOURS} of these at most"),
            Ok(more) if bytes + more > MAX_STEP_BYTES => {
                format!("the texts and macros would take over {MAX_STEP_BYTES} bytes on the keyboard")
            }
            Ok(more) => {
                bytes += more;
                good.push((name.as_str(), does));
                continue;
            }
        };
        problems.push(Problem::new(Place::Keycode(name.clone()), why));
    }
    (good, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kc(text: &str) -> Keycode {
        Keycode(text.into())
    }
    fn named(all: impl IntoIterator<Item = (&'static str, Does)>) -> BTreeMap<String, NamedKeycode> {
        all.into_iter()
            .map(|(name, does)| (name.into(), NamedKeycode { does, on: BTreeMap::new(), led: None, detail: None }))
            .collect()
    }

    #[test]
    fn expressions() {
        let text = |does: Does| does.expression().map(|e| e.unwrap_or("none".into()));
        let good = |does, expected: &str| assert_eq!(text(does), Ok(expected.into()));
        good(Does::Combo { mods: vec![Mod::Shift, Mod::Option], key: kc("KC_C") }, "LSFT(LALT(KC_C))");
        good(Does::Combo { mods: vec![], key: kc("KC_C") }, "KC_C");
        good(Does::ModTap { mods: vec![Mod::Ctrl], tap: kc("KC_E"), hold_mode: None }, "MT(MOD_LCTL, KC_E)");
        good(
            Does::ModTap { mods: vec![Mod::RShift, Mod::RCmd], tap: kc("KC_J"), hold_mode: None },
            "MT(MOD_RSFT | MOD_RGUI, KC_J)",
        );
        good(Does::LayerTap { layer: "_NAV".into(), tap: kc("KC_SPC"), hold_mode: None }, "LT(_NAV, KC_SPC)");
        good(Does::LayerKey { op: LayerOp::To, layer: "_QWERTY".into() }, "TO(_QWERTY)");
        good(Does::OneShot(OneShot::Mods(vec![Mod::Cmd])), "OSM(MOD_LGUI)");
        good(Does::OneShot(OneShot::Layer("_RECT".into())), "OSL(_RECT)");
        good(Does::Alias(kc("KC_NO")), "KC_NO");
        good(Does::Text("hi".into()), "none");
        assert!(text(Does::ModTap { mods: vec![Mod::Shift, Mod::RCmd], tap: kc("KC_J"), hold_mode: None }).is_err());
        assert!(text(Does::OneShot(OneShot::Mods(vec![]))).is_err());
    }

    #[test]
    fn behaviours_are_in_order_of_name_and_a_bad_one_takes_no_number() {
        let all = named([
            ("YAY", Does::Text("\\o/".into())),
            ("HOLD", Does::TapHold(TapHold { tap: Some(kc("KC_N")), ..Default::default() })),
            ("COPY", Does::Combo { mods: vec![Mod::Cmd], key: kc("KC_C") }),
            ("BAD", Does::Text("é".into())),
            ("NEST", Does::TapHold(TapHold { tap: Some(kc("HOLD")), ..Default::default() })),
            ("NOTHING", Does::TapHold(TapHold { double_tap: Some(kc("KC_A")), ..Default::default() })),
            ("SLOW", Does::Macro(vec![Step::Wait(10_001)])),
        ]);
        let (good, problems) = behaviours(&all, Os::MacOs);
        assert_eq!(good.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["HOLD", "YAY"]);
        assert_eq!(
            problems.iter().map(Problem::to_string).collect::<Vec<_>>(),
            [
                "keycode BAD: the keyboard can't type 'é', only printable ASCII, tabs and new lines",
                "keycode NEST: its tap is HOLD, and a tap / hold can't be inside another keycode",
                "keycode NOTHING: a tap / hold needs a tap or a hold",
                "keycode SLOW: a wait is 0-10,000 ms, not 10001",
            ]
        );
    }

    #[test]
    fn the_keyboard_holds_so_many() {
        let many: Vec<String> = (0..70).map(|i| format!("T{i:02}")).collect();
        let text = |t: &str| NamedKeycode { does: Does::Text(t.into()), on: BTreeMap::new(), led: None, detail: None };
        let all = many.iter().map(|n| (n.clone(), text("x"))).collect();
        let (good, problems) = behaviours(&all, Os::MacOs);
        assert_eq!((good.len(), good.last().unwrap().0, problems.len()), (64, "T63", 6));

        let big = "x".repeat(2000);
        let all =
            [("A", big.as_str()), ("B", &big), ("C", &big), ("D", "d")].map(|(n, t)| (n.to_string(), text(t))).into();
        let (good, problems) = behaviours(&all, Os::MacOs);
        assert_eq!(good.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["A", "B", "D"], "C doesn't fit, D still does");
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn one_can_do_something_else_on_another_os() {
        let mut all = named([("BACK", Does::Combo { mods: vec![Mod::Cmd], key: kc("KC_LBRC") })]);
        let back = all.get_mut("BACK").unwrap();
        back.on.insert(Os::Windows, Does::Combo { mods: vec![Mod::Option], key: kc("KC_LEFT") });
        let on = |os| all["BACK"].does_on("BACK", os).expression().unwrap().unwrap();
        assert_eq!([Os::MacOs, Os::Windows, Os::Linux].map(on), ["LGUI(KC_LBRC)", "LALT(KC_LEFT)", "LGUI(KC_LBRC)"]);
    }
}
