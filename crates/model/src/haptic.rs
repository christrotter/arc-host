use crate::haptic_table::EFFECTS;

/// One of the haptic chip's effects, by name, or `OFF`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HapticEffect(pub String);

/// When a key plays its effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HapticWhen {
    Press,
    Both,
    Release,
}

/// The kind of motor that a board has for its haptics. One that's driven as the other kind hardly moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticMotor {
    /// shakes a weight back and forth
    Lra,
    /// spins one
    Erm,
}

/// One key's haptic. What it leaves out comes from its layer's, then the layer below's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyHaptic {
    pub effect: Option<HapticEffect>,
    pub when: Option<HapticWhen>,
}

/// A layer's haptics, for whatever has none of its own. What it leaves out comes from the layer below, then from the
/// keyboard's own settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerHaptic {
    /// the rings
    pub ring: Option<HapticEffect>,
    /// the upper top encoders
    pub upper: Option<HapticEffect>,
    /// the lower top encoders
    pub lower: Option<HapticEffect>,
    pub keys: Option<HapticEffect>,
    pub when: Option<HapticWhen>,
}

impl HapticWhen {
    pub const ALL: [(&'static str, HapticWhen); 3] =
        [("press", HapticWhen::Press), ("both", HapticWhen::Both), ("release", HapticWhen::Release)];
}

impl HapticMotor {
    pub const ALL: [(&'static str, HapticMotor); 2] = [("lra", HapticMotor::Lra), ("erm", HapticMotor::Erm)];
}

impl HapticEffect {
    pub const OFF: &'static str = "OFF";
    /// How many there are, `OFF` among them.
    pub const COUNT: usize = EFFECTS.len();

    /// Every effect's name, `OFF` first, each at its number.
    pub fn names() -> impl Iterator<Item = &'static str> {
        std::iter::once(Self::OFF).chain(EFFECTS.into_iter().skip(1))
    }

    /// By its number to the haptic chip.
    pub fn from_number(number: u8) -> Option<HapticEffect> {
        Self::names().nth(number.into()).map(|name| HapticEffect(name.into()))
    }

    /// Its number to the haptic chip; 0 is off.
    pub fn number(&self) -> Result<u8, String> {
        Self::names()
            .position(|n| n == self.0)
            .map(|i| i as u8)
            .ok_or_else(|| format!("{} isn't OFF or one of the haptic effects", self.0))
    }
}

impl LayerHaptic {
    /// The rings', upper encoders', lower encoders' and keys' effects, then when, as the keyboard numbers them.
    pub fn numbers(&self) -> Result<[Option<u8>; 5], String> {
        let LayerHaptic { ring, upper, lower, keys, when } = self;
        let effect = |e: &Option<HapticEffect>| e.as_ref().map(HapticEffect::number).transpose();
        Ok([effect(ring)?, effect(upper)?, effect(lower)?, effect(keys)?, when.map(|w| w as u8)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_by_name() {
        let number = |name: &str| HapticEffect(name.into()).number();
        assert_eq!(number("OFF"), Ok(0));
        assert_eq!(number("STRONG_CLICK_100"), Ok(1));
        assert_eq!(HapticEffect::from_number(1), Some(HapticEffect("STRONG_CLICK_100".into())));
        assert_eq!(HapticEffect::from_number(EFFECTS.len() as u8), None);
        assert_eq!(HapticEffect::names().count(), EFFECTS.len());
        // it has one name, OFF
        assert!(number("CLEAR_SEQUENCE").is_err());
        assert!(number("strong_click_100").is_err());
    }
}
