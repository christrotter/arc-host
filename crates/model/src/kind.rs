//! The sorts of keycode that somebody can make, and turning one into another.

use crate::{Device, Does, Keycode, LayerOp, Lookup, Mod, OneShot, Step, TapHold};

/// The two that only describe a keycode ([`Does::Action`] and [`Does::Qmk`]) aren't among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Combo,
    ModTap,
    LayerTap,
    Layer,
    OneShot,
    Alias,
    Text,
    Macro,
    TapHold,
}

impl Kind {
    /// In the order that they're offered in.
    pub const ALL: [(&'static str, Kind); 9] = [
        ("combo", Kind::Combo),
        ("modTap", Kind::ModTap),
        ("layerTap", Kind::LayerTap),
        ("layer", Kind::Layer),
        ("oneShot", Kind::OneShot),
        ("alias", Kind::Alias),
        ("text", Kind::Text),
        ("macro", Kind::Macro),
        ("tapHold", Kind::TapHold),
    ];
}

impl Does {
    pub fn kind(&self) -> Option<Kind> {
        Some(match self {
            Does::Combo { .. } => Kind::Combo,
            Does::ModTap { .. } => Kind::ModTap,
            Does::LayerTap { .. } => Kind::LayerTap,
            Does::LayerKey { .. } => Kind::Layer,
            Does::OneShot(_) => Kind::OneShot,
            Does::Alias(_) => Kind::Alias,
            Does::Text(_) => Kind::Text,
            Does::Macro(_) => Kind::Macro,
            Does::TapHold(_) => Kind::TapHold,
            Does::Action | Does::Qmk => return None,
        })
    }
}

/// The modifiers that can go together: QMK has one bit for "right", for all of them.
fn on_one_side(mut mods: Vec<Mod>) -> Vec<Mod> {
    let first = *mods.first().unwrap_or(&Mod::Cmd);
    mods.retain(|one| one.is_right() == first.is_right());
    if mods.is_empty() { vec![first] } else { mods }
}

/// Some modifiers and no key, which a tap / hold holds for as long as its key is.
fn held(mods: Vec<Mod>) -> Option<Keycode> {
    Does::Combo { mods, key: Keycode::nothing() }.expression().ok().flatten().map(Keycode)
}

impl Lookup<'_> {
    /// Whether a mod-tap or a layer-tap can do this when it's tapped: there's only room for a plain key in one.
    pub fn is_plain_key(&self, keycode: &Keycode) -> bool {
        matches!(self.keycode(keycode, Device::Keyboard), Ok(0 | 2..=0xFF))
    }

    /// The same as another kind, as far as there is such a thing: it keeps the modifiers, the key, the layer or the text.
    /// What it can't know is one that does nothing yet, or that the keyboard says is missing.
    pub fn as_kind(&self, does: &Does, kind: Kind) -> Does {
        if does.kind() == Some(kind) {
            return does.clone();
        }
        let mods = match does {
            Does::Combo { mods, .. } | Does::ModTap { mods, .. } | Does::OneShot(OneShot::Mods(mods)) => mods.clone(),
            _ => vec![],
        };
        let layer = match does {
            Does::LayerTap { layer, .. } | Does::LayerKey { layer, .. } | Does::OneShot(OneShot::Layer(layer)) => {
                layer.clone()
            }
            _ => {
                // the first that isn't the bottom one
                let others = self.board.layers.iter().skip(1).filter(|layer| !layer.is_app_place);
                others.map(|layer| layer.name.clone()).next().unwrap_or_default()
            }
        };
        let key = match does {
            Does::Combo { key: k, .. } | Does::ModTap { tap: k, .. } | Does::LayerTap { tap: k, .. } => Some(k.clone()),
            Does::Alias(keycode) => Some(keycode.clone()),
            Does::TapHold(TapHold { tap, hold, .. }) => tap.clone().or(hold.clone()),
            Does::Macro(steps) => steps.iter().find_map(|step| match step {
                Step::Tap(keycode) => Some(keycode.clone()),
                _ => None,
            }),
            _ => None,
        };
        let hold_mode = match does {
            Does::TapHold(TapHold { hold_mode, .. }) => *hold_mode,
            _ => does.tap_hold_mode(),
        };
        let any_key = || key.clone().unwrap_or(Keycode::nothing());
        let plain_key = || key.clone().filter(|key| self.is_plain_key(key)).unwrap_or(Keycode::nothing());
        // all that it does, in one keycode
        let whole = || does.expression().ok().flatten().map(Keycode).or(key.clone());
        match kind {
            Kind::Combo => Does::Combo { mods: on_one_side(mods), key: any_key() },
            Kind::ModTap => Does::ModTap { mods: on_one_side(mods), tap: plain_key(), hold_mode },
            Kind::LayerTap => Does::LayerTap { layer, tap: plain_key(), hold_mode },
            Kind::Layer => Does::LayerKey { op: LayerOp::Mo, layer },
            Kind::OneShot => Does::OneShot(OneShot::Mods(on_one_side(mods))),
            Kind::Alias => Does::Alias(whole().unwrap_or(Keycode::nothing())),
            Kind::Text => {
                let texts = match does {
                    Does::Macro(steps) => steps.as_slice(),
                    _ => &[],
                };
                Does::Text(
                    texts
                        .iter()
                        .filter_map(|step| if let Step::Text(text) = step { Some(&**text) } else { None })
                        .collect(),
                )
            }
            Kind::Macro => Does::Macro(match does {
                Does::Text(text) if !text.is_empty() => vec![Step::Text(text.clone())],
                Does::ModTap { .. } | Does::LayerTap { .. } => key.into_iter().map(Step::Tap).collect(),
                _ => whole().into_iter().map(Step::Tap).collect(),
            }),
            Kind::TapHold => {
                let (tap, hold) = match does {
                    Does::ModTap { .. } => (key, held(mods)),
                    Does::LayerTap { .. } => (key, Some(Keycode(format!("MO({layer})")))),
                    Does::LayerKey { op: LayerOp::Mo, .. } => (None, whole()),
                    _ => (whole(), None),
                };
                Does::TapHold(TapHold { tap, hold, hold_mode, ..Default::default() })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Board, HoldMode, LayerName, Names, Os, Setup};

    fn kc(text: &str) -> Keycode {
        Keycode(text.into())
    }

    fn with(run: impl FnOnce(&Lookup)) {
        let layer = |name: &str, is_app_place| LayerName { name: name.into(), is_app_place };
        let layers = vec![layer("_BASE", false), layer("_APP", true), layer("_NAV", false), layer("_SYM", false)];
        let (board, names, setup) = (Board { layers, ..Default::default() }, Names::default(), Setup::default());
        run(&Lookup::new(&setup, &names, &board, Os::MacOs));
    }

    fn all_kinds() -> Vec<Does> {
        vec![
            Does::Combo { mods: vec![Mod::Shift, Mod::Cmd], key: kc("KC_K") },
            Does::ModTap { mods: vec![Mod::RCtrl], tap: kc("KC_K"), hold_mode: Some(HoldMode::Permissive) },
            Does::LayerTap { layer: "_SYM".into(), tap: kc("KC_K"), hold_mode: None },
            Does::LayerKey { op: LayerOp::Tg, layer: "_SYM".into() },
            Does::OneShot(OneShot::Mods(vec![Mod::Option])),
            Does::OneShot(OneShot::Layer("_SYM".into())),
            Does::Alias(kc("LGUI(KC_K)")),
            Does::Text("hello".into()),
            Does::Macro(vec![Step::Wait(5), Step::Text("hel".into()), Step::Tap(kc("KC_K")), Step::Text("lo".into())]),
            Does::TapHold(TapHold { tap: Some(kc("KC_K")), hold: Some(kc("KC_L")), ..Default::default() }),
            Does::Action,
        ]
    }

    #[test]
    fn a_keycode_of_any_kind_becomes_one_of_any_other() {
        with(|look| {
            for does in all_kinds() {
                for (_, kind) in Kind::ALL {
                    let new = look.as_kind(&does, kind);
                    assert_eq!(new.kind(), Some(kind), "{does:?}");
                    if let Some(expression) = new.expression().unwrap_or_else(|why| panic!("{new:?}: {why}")) {
                        let number = look.keycode(&Keycode(expression), Device::Keyboard);
                        assert!(number.is_ok(), "{does:?} as {new:?}: {number:?}");
                    }
                }
            }
        });
    }

    #[test]
    fn it_keeps_what_fits() {
        with(|look| {
            let combo = Does::Combo { mods: vec![Mod::Shift, Mod::Cmd], key: kc("KC_K") };
            let as_kind = |does: &Does, kind| look.as_kind(does, kind);
            assert_eq!(as_kind(&combo, Kind::Alias), Does::Alias(kc("LSFT(LGUI(KC_K))")));
            assert_eq!(as_kind(&combo, Kind::Macro), Does::Macro(vec![Step::Tap(kc("LSFT(LGUI(KC_K))"))]));
            let mod_tap = Does::ModTap { mods: vec![Mod::Shift, Mod::Cmd], tap: kc("KC_K"), hold_mode: None };
            assert_eq!(as_kind(&combo, Kind::ModTap), mod_tap);
            let both = TapHold {
                tap: Some(kc("KC_K")),
                hold: Some(kc("LSFT(LGUI(KC_NO))")),
                hold_mode: Some(HoldMode::Vial),
                ..Default::default()
            };
            let mod_tap =
                Does::ModTap { mods: vec![Mod::Shift, Mod::Cmd], tap: kc("KC_K"), hold_mode: Some(HoldMode::Vial) };
            assert_eq!(as_kind(&mod_tap, Kind::TapHold), Does::TapHold(both));
            let layer_tap = Does::LayerTap { layer: "_SYM".into(), tap: kc("KC_K"), hold_mode: None };
            let both = TapHold { tap: Some(kc("KC_K")), hold: Some(kc("MO(_SYM)")), ..Default::default() };
            assert_eq!(as_kind(&layer_tap, Kind::TapHold), Does::TapHold(both));
            assert_eq!(as_kind(&layer_tap, Kind::Layer), Does::LayerKey { op: LayerOp::Mo, layer: "_SYM".into() });
            let types = |text: &str| Does::Macro(vec![Step::Text(text.into())]);
            assert_eq!(as_kind(&Does::Text("hello".into()), Kind::Macro), types("hello"));
            assert_eq!(as_kind(&types("hello"), Kind::Text), Does::Text("hello".into()));
            // a combination has no room in a mod-tap
            let copy = as_kind(&Does::Alias(kc("LGUI(KC_C)")), Kind::ModTap);
            assert_eq!(copy, Does::ModTap { mods: vec![Mod::Cmd], tap: kc("KC_NO"), hold_mode: None });
            // a new one has the first layer that's over another
            let new = as_kind(&Does::Action, Kind::LayerTap);
            assert_eq!(new, Does::LayerTap { layer: "_NAV".into(), tap: kc("KC_NO"), hold_mode: None });
        });
    }
}
