//! What a board is, and what a later version of its template would bring to a keyboard.

use model::Template;
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{Change, place_json, upgrade};
use wire::firmware::{Build, Halves};
use wire::ident::{Feature, Ident, Product};
use wire::signals::Demo;

use crate::editor::View;
use crate::words;

/// `arcboard-mk22` and `1.1.0` as "arcboard mk22 1.1.0".
pub fn template_title(id: &Value, version: &Value) -> String {
    let text = |value: &Value| value.as_str().unwrap_or("?").to_string();
    format!("{} {}", text(id).replace('-', " "), text(version))
}

fn title(Template { id, version }: &Template) -> String {
    template_title(&json!(id), &json!(version))
}

/// What a keyboard's setup was made from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Made {
    /// "arcboard mk22 1.1.0", or `None` if the setup doesn't say
    pub from: Option<String>,
    pub note: Option<String>,
    pub upgrade: Option<Upgrade>,
}

/// What the version that its firmware has would change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Upgrade {
    /// "1.2.0"
    pub to: String,
    /// how many things it has another way that the user has left as they were. These come along
    pub count: usize,
    /// what the user has changed as well, so it's for them to say which one stays
    pub clashes: Vec<Clash>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Clash {
    pub at: Value,
    pub title: String,
    /// what's there now
    pub ours: String,
    /// and in the later version
    pub theirs: String,
}

/// 1.10.0 is later than 1.9.0.
fn order(version: &str) -> Vec<u32> {
    version.split('.').map(|number| number.parse().unwrap_or_default()).collect()
}

/// What a keyboard can show off.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Demos {
    pub words: String,
    pub all: Vec<OneDemo>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OneDemo {
    /// what the API calls it
    pub which: &'static str,
    pub title: &'static str,
    pub words: String,
    #[serde(rename = "canStart")]
    pub can_start: bool,
}

/// `None` for one that has no demo. The pedals and WLED only go along with the keyboard in use.
pub fn demos(product: Product, ident: Option<&Ident>, is_active: bool) -> Option<Demos> {
    let version = ident?.feature(Feature::Demo);
    if product != Product::Keyboard || version == 0 {
        return None;
    }
    let one = |demo: Demo, which, title, words: &str| {
        let can_start = version >= demo.since();
        let more = match (can_start, version) {
            (false, _) => ". It needs firmware 6.12 on both halves",
            // it would end at once
            (true, 1) => ". If the keyboard is asleep, press a key on it first",
            _ => "",
        };
        OneDemo { which, title, words: format!("{words}{more}"), can_start }
    };
    let words = if is_active {
        "On the keyboard, the pedals and WLED, until a key is pressed"
    } else {
        "Only on this keyboard, as another one is in use, until a key is pressed on it"
    };
    let all = vec![
        one(Demo::Animations, "animations", "Animations", "All of its animations, one after another"),
        one(
            Demo::Wave,
            "wave",
            "Rainbow wave",
            "From left to right over every led of both halves, to see that they all work",
        ),
    ];
    Some(Demos { words: words.into(), all })
}

impl View<'_> {
    pub fn made(&self) -> Made {
        let look = self.stack.look;
        let ours = look.setup.template.as_ref();
        let made = |note: Option<String>, upgrade| Made { from: ours.map(title), note, upgrade };
        let Some(theirs) = &self.templates.newest.template else { return made(None, None) };
        let mut notes = Vec::new();
        match ours {
            Some(ours) if ours == theirs => return made(None, None),
            Some(ours) if ours.id != theirs.id => {
                return made(Some(format!("Its firmware was built with another one, {}.", title(theirs))), None);
            }
            Some(ours) if order(&ours.version) > order(&theirs.version) => {
                return made(Some(format!("Its firmware was built with an earlier one, {}.", theirs.version)), None);
            }
            Some(ours) if self.templates.ours.is_none() => notes.push(format!(
                "This computer has never seen {}, so it can't tell your changes from what it had. All that's different is \
                 listed.",
                ours.version
            )),
            Some(_) => {}
            None => notes.push(
                "The setup doesn't say what it was made from, so all that's different is listed, your changes too.".into(),
            ),
        }
        let found = upgrade(look, self.templates.ours, self.templates.newest);
        if !found.layers.is_empty() {
            let names: Vec<_> = found.layers.iter().map(|name| name.trim_start_matches('_').to_string()).collect();
            notes.push(format!(
                "Only one of the two versions has {}. The keyboard's own layers come with its firmware, so nothing \
                 changes there.",
                words::list(&names, "and")
            ));
        }
        let clash = |Change { at, was, now }: &Change| Clash {
            at: place_json(at),
            title: words::place(look, at),
            ours: self.said_at(at, was.as_ref()),
            theirs: self.said_at(at, now.as_ref()),
        };
        let upgrade = Upgrade {
            to: theirs.version.clone(),
            count: found.taken.len(),
            clashes: found.clashes.iter().map(clash).collect(),
            notes,
        };
        made(None, Some(upgrade))
    }
}

/// What a board says about itself.
pub struct Said<'a> {
    pub product: Product,
    /// of the half that's plugged in
    pub serial: &'a str,
    pub ident: Option<&'a Ident>,
    pub halves: Option<&'a Halves>,
    /// the firmware on that half, and on the other one
    pub builds: &'a [Option<Build>; 2],
    /// how much is used, of how much, in KB
    pub storage: Option<(u16, u16)>,
}

/// One of the things to know about a board.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub title: String,
    pub words: String,
    /// it shouldn't be so
    pub is_wrong: bool,
}

/// Everything about a board that the app has no other place for.
pub fn facts(said: &Said) -> Vec<Fact> {
    let Said { product, serial, ident, halves, builds, storage } = *said;
    let fact = |title: &str, words: String| Fact { title: title.into(), words, is_wrong: false };
    let half = |is_left: bool| match (product, is_left) {
        (Product::Keyboard, true) => "left half",
        (Product::Keyboard, false) => "right half",
        (Product::Pedals, true) => "left foot",
        (Product::Pedals, false) => "right foot",
    };
    let version = |[major, minor, patch]: [u8; 3]| format!("{major}.{minor}.{patch}");
    let mut all = Vec::new();
    let Some(ident) = ident else { return vec![fact("Serial", serial.into())] };
    let other = builds[1].as_ref().filter(|other| other.version != ident.version);
    all.push(match other {
        Some(other) => Fact {
            is_wrong: true,
            ..fact(
                "Firmware",
                format!("{}, but {} on its {}", version(ident.version), version(other.version), half(other.is_left)),
            )
        },
        None => fact("Firmware", version(ident.version)),
    });
    all.push(fact("Plugged in", format!("its {}", half(ident.is_left))));
    let its_other = halves.and_then(|halves| halves.other.as_deref());
    let mut sides = [(ident.is_left, Some(serial), &builds[0]), (!ident.is_left, its_other, &builds[1])];
    sides.sort_by_key(|(is_left, ..)| !is_left);
    for (is_left, serial, build) in sides {
        let title = words::upper_first(half(is_left));
        all.push(fact(&title, serial.map_or("not seen yet".into(), |serial| format!("serial {serial}"))));
        if let Some(Build { crc, size, qmk, .. }) = build {
            let mut about = Vec::new();
            about.extend(crc.map(|crc| format!("crc {crc:08x}")));
            about.extend((*size > 0).then(|| format!("{} KB", size.div_ceil(1024))));
            about.extend((!qmk.is_empty()).then(|| format!("QMK {qmk}")));
            all.push(fact(&format!("Firmware on it, {}", half(is_left)), about.join(", ")));
        }
    }
    all.extend(storage.map(|(used, total)| fact("Storage", format!("{used} of {total} KB used"))));
    let can = Feature::ALL.iter().filter(|(_, feature)| ident.feature(*feature) > 0);
    let can: Vec<_> = can.map(|(name, feature)| format!("{name} {}", ident.feature(*feature))).collect();
    all.push(fact("Features, with their versions", can.join(", ")));
    all.retain(|fact| !fact.words.is_empty());
    all
}
