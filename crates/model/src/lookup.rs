use std::collections::HashMap;

use crate::{
    Animation, Board, Colour, Does, Effect, Hs, Keycode, Names, Os, PartAnimation, Place, Preset, Problem, Setup,
    Tuning, VOLUME, behaviours, keycode_number, names_in, qmk_colour, replace_names,
};

/// What a setup's names mean on one keyboard, the same for every layer.
pub struct Lookup<'a> {
    pub setup: &'a Setup,
    /// what the firmware calls things
    pub names: &'a Names,
    pub board: &'a Board,
    pub os: Os,
    /// the keycodes the keyboard runs, each at its number after [`Board::first_behaviour`]
    pub behaviours: Vec<(&'a str, &'a Does)>,
    /// the named keycodes that are wrong
    pub problems: Vec<Problem>,
    /// what's put in a keycode's text for a name: the firmware's names, then the setup's over them
    stands_for: HashMap<&'a str, String>,
    colours: HashMap<&'a str, Hs>,
}

/// What runs a keycode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Pedals,
}

impl<'a> Lookup<'a> {
    pub fn new(setup: &'a Setup, names: &'a Names, board: &'a Board, os: Os) -> Lookup<'a> {
        let (behaviours, mut problems) = behaviours(&setup.keycodes, os);
        let mut text: HashMap<&str, String> = names.defines.iter().map(|(n, e)| (n.as_str(), e.clone())).collect();
        for (name, named) in &setup.keycodes {
            match named.does_on(os).expression() {
                Ok(Some(expression)) => _ = text.insert(name, expression),
                Ok(None) => {}
                Err(why) => problems.push(Problem::new(Place::Keycode(name.clone()), why)),
            }
        }
        for (i, (name, _)) in behaviours.iter().enumerate() {
            text.insert(name, (board.first_behaviour() + i as u16).to_string());
        }
        let colours =
            names.colours.iter().filter_map(|(n, v)| Some((n.as_str(), Hs(*v.first()?, *v.get(1)?)))).collect();
        Lookup { setup, names, board, os, behaviours, problems, stands_for: text, colours }
    }

    /// A keycode's number to the keyboard or the pedals. The pedals have their own keycodes and none of the keyboard's. A
    /// name can stand for one that the board doesn't list, though it lists the name itself: then it's that one's number.
    pub fn keycode(&self, keycode: &Keycode, on: Device) -> Result<u16, String> {
        if on == Device::Pedals
            && let Some(name) = self.only_on_the_keyboard(keycode)
        {
            return Err(format!("the pedals can't do {name}, only the keyboard can"));
        }
        let own = match on {
            Device::Keyboard => Some(&self.board.keycodes),
            Device::Pedals => self.board.pedals.as_ref().map(|p| &p.keycodes),
        };
        let own = |name: &str| own?.get(name).copied();
        let number = |known: &dyn Fn(&str) -> bool| keycode_number(&self.expand(&keycode.0, known), &own);
        let found = number(&|_| false).or_else(|why| number(&|name| own(name).is_some()).map_err(|_| why));
        found.map_err(|why| self.wrong_within(keycode).unwrap_or(why))
    }

    /// A keycode of the setup's that's there, and has no number because of something that's wrong with it.
    fn wrong_within(&self, keycode: &Keycode) -> Option<String> {
        let is_wrong =
            |name: &&str| self.problems.iter().any(|one| matches!(&one.at, Place::Keycode(at) if at == name));
        names_in(&keycode.0).find(is_wrong).map(|name| format!("{name} has a problem of its own"))
    }

    /// The name in a keycode of something only the keyboard can do: one of its own keycodes, or a text, a macro or a
    /// tap / hold, which it runs itself.
    pub fn only_on_the_keyboard(&self, keycode: &Keycode) -> Option<String> {
        let is =
            |name: &&str| self.behaviours.iter().any(|(n, _)| n == name) || self.board.keycodes.contains_key(*name);
        let text = self.expand(&keycode.0, |name| is(&name));
        names_in(&text).find(is).map(String::from)
    }

    /// A keycode's text with its names replaced by what they stand for, and layers by their numbers, except the names in
    /// `known`. What a name stands for can have names in it too; one that's in its own is left at the eighth.
    pub fn expand(&self, text: &str, known: impl Fn(&str) -> bool) -> String {
        let mut text = text.to_string();
        for _ in 0..8 {
            let next = replace_names(&text, &|name| self.stands_for.get(name).filter(|_| !known(name)).cloned());
            if next == text {
                break;
            }
            text = next;
        }
        replace_names(&text, &|name| self.board.layer(name).map(|n| n.to_string()))
    }

    /// A colour by the firmware's names, then by QMK's.
    pub fn colour(&self, colour: &Colour) -> Result<Hs, String> {
        match colour {
            Colour::Hs(hs) => Ok(*hs),
            Colour::Named(name) => (self.firmware_colour(name))
                .or_else(|| qmk_colour(name))
                .ok_or_else(|| format!("there's no colour {name}")),
        }
    }

    pub fn firmware_colour(&self, name: &str) -> Option<Hs> {
        self.colours.get(name).copied()
    }

    /// A preset with some tuning over it.
    pub fn animation(&self, preset: &str, tuning: &Tuning) -> Result<Animation, String> {
        let own = Preset { effect: Effect::Volume, tuning: Tuning::default() };
        let found = self.setup.animations.get(preset).or((preset == VOLUME).then_some(&own));
        Animation::new(found.ok_or_else(|| format!("there's no animation {preset}"))?, tuning, |c| self.colour(c))
    }

    /// Whether this animation is the computer's volume, which only an encoder can show.
    pub fn is_volume(&self, preset: &str) -> bool {
        self.setup.animations.get(preset).map_or(preset == VOLUME, |preset| preset.effect == Effect::Volume)
    }

    /// Whether it's the volume with one colour on the leds after it.
    pub fn has_volume_rest(&self, own: &PartAnimation) -> bool {
        self.animation(&own.preset, &own.tuning).is_ok_and(|own| own.rest_colour().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LayerName, Mod, NamedKeycode, Pedals, TapHold};

    fn named(does: Does) -> NamedKeycode {
        NamedKeycode { does, on: Default::default(), led: None, detail: None }
    }
    fn kc(text: &str) -> Keycode {
        Keycode(text.into())
    }

    #[test]
    fn keycodes() {
        let layer = |name: &str, is_app_place| LayerName { name: name.into(), is_app_place };
        let board = Board {
            layers: vec![layer("_QWERTY", false), layer("_APP", true), layer("_NAV", false)],
            keycodes: [("ALT_TAB".into(), 0x7E40), ("RESET_ALL".into(), 0x7E4F), ("DRG_TOG".into(), 0xFFF1)].into(),
            pedals: Some(Pedals { layout_id: 1, keycodes: [("PD_NEXT".into(), 0x7E41)].into(), takes_layers: false }),
            ..Default::default()
        };
        let names = Names {
            defines: vec![("TAB_L".into(), "LGUI(LCTL(KC_LEFT))".into()), ("COPY".into(), "KC_NO".into())],
            colours: vec![("MINT".into(), vec![90, 200, 40]), ("PINK".into(), vec![234, 128])],
            ..Default::default()
        };
        let setup = Setup {
            keycodes: [
                ("COPY".into(), named(Does::Combo { mods: vec![Mod::Cmd], key: kc("KC_C") })),
                ("TWICE".into(), named(Does::Alias(kc("COPY")))),
                ("NAV".into(), named(Does::LayerTap { layer: "_NAV".into(), tap: kc("KC_SPC"), hold_mode: None })),
                ("LOOP".into(), named(Does::Alias(kc("LOOP")))),
                ("DRG_TOG".into(), named(Does::Alias(kc("DRAG_MODE_TOGGLE")))),
                ("YAY".into(), named(Does::Text("\\o/".into()))),
                ("HOLD".into(), named(Does::TapHold(TapHold { hold: Some(kc("YAY")), ..Default::default() }))),
                ("BAD".into(), named(Does::ModTap { mods: vec![], tap: kc("KC_A"), hold_mode: None })),
            ]
            .into(),
            ..Default::default()
        };
        let look = Lookup::new(&setup, &names, &board, Os::MacOs);
        let on = |text: &str, device| look.keycode(&kc(text), device);
        for (text, n) in [
            ("COPY", 0x0806),
            ("TWICE", 0x0806),
            ("TAB_L", 0x0950),
            ("NAV", 0x422C),
            ("MO(_NAV)", 0x5222),
            ("ALT_TAB", 0x7E40),
            ("HOLD", 0x7E50),
            ("YAY", 0x7E51),
            ("DRG_TOG", 0xFFF1),
        ] {
            assert_eq!(on(text, Device::Keyboard), Ok(n), "{text}");
        }
        assert_eq!(on("LOOP", Device::Keyboard), Err("there's no keycode LOOP".into()));
        assert_eq!(on("LSFT(BAD)", Device::Keyboard), Err("BAD has a problem of its own".into()));
        assert_eq!(on("DRAG_MODE_TOGGLE", Device::Keyboard), Err("there's no keycode DRAG_MODE_TOGGLE".into()));
        assert_eq!(look.problems.len(), 1);

        assert_eq!(on("TWICE", Device::Pedals), Ok(0x0806));
        assert_eq!(on("PD_NEXT", Device::Pedals), Ok(0x7E41));
        assert_eq!(on("YAY", Device::Pedals), Err("the pedals can't do YAY, only the keyboard can".into()));
        assert_eq!(on("ALT_TAB", Device::Pedals), Err("the pedals can't do ALT_TAB, only the keyboard can".into()));
        assert_eq!(on("PD_NEXT", Device::Keyboard), Err("there's no keycode PD_NEXT".into()));

        let colour = |name: &str| look.colour(&Colour::Named(name.into()));
        assert_eq!(colour("MINT"), Ok(Hs(90, 200)));
        assert_eq!(colour("magenta"), Ok(Hs(213, 255)));
        assert_eq!(colour("mint"), Err("there's no colour mint".into()));
    }
}
