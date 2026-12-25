/// A hue and a saturation, 0-255 each: all the keyboard takes of a colour. How bright it is depends on the keyboard's own
/// settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hs(pub u8, pub u8);

/// A colour by name (the template's, or QMK's), or as a hue and saturation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Colour {
    Named(String),
    Hs(Hs),
}

/// What a led shows. A led the layer doesn't set shows what the layer below gives it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Led {
    Off,
    /// what it shows with no layer at all: the base effect on a key, the template's colour on an encoder
    Base,
    Colour(Colour),
}

/// QMK's colour names (`HSV_*` in its `quantum/color.h`). A layer's colour and everything in `profiles.json` use these
/// in the old host, where `layers.json`'s leds use the template's.
pub const QMK_COLOURS: [(&str, Hs); 18] = [
    ("RED", Hs(0, 255)),
    ("CORAL", Hs(11, 176)),
    ("ORANGE", Hs(21, 255)),
    ("GOLDENROD", Hs(30, 218)),
    ("GOLD", Hs(36, 255)),
    ("YELLOW", Hs(43, 255)),
    ("CHARTREUSE", Hs(64, 255)),
    ("GREEN", Hs(85, 255)),
    ("SPRINGGREEN", Hs(106, 255)),
    ("TURQUOISE", Hs(123, 90)),
    ("TEAL", Hs(128, 255)),
    ("CYAN", Hs(128, 255)),
    ("AZURE", Hs(132, 102)),
    ("BLUE", Hs(170, 255)),
    ("PURPLE", Hs(191, 255)),
    ("MAGENTA", Hs(213, 255)),
    ("PINK", Hs(234, 128)),
    ("WHITE", Hs(0, 0)),
];

/// One of QMK's colours by name, in any case.
pub fn qmk_colour(name: &str) -> Option<Hs> {
    QMK_COLOURS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, hs)| *hs)
}
