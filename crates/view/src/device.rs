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
    pub all: Vec<OneDemo>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OneDemo {
    /// what the API calls it
    pub which: &'static str,
    pub title: &'static str,
    /// why it can't be started
    pub cannot: Option<&'static str>,
}

/// `None` for one that has no demo. The pedals and WLED only go along with the keyboard in use.
pub fn demos(product: Product, ident: Option<&Ident>) -> Option<Demos> {
    let version = ident?.feature(Feature::Demo);
    if product != Product::Keyboard || version == 0 {
        return None;
    }
    let one = |demo: Demo, which, title| OneDemo {
        which,
        title,
        cannot: (version < demo.since()).then_some("Requires firmware 6.12"),
    };
    let all = vec![one(Demo::Animations, "animations", "All animations"), one(Demo::Wave, "wave", "Rainbow wave")];
    Some(Demos { all })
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
                return made(Some(format!("The firmware has another template: {}", title(theirs))), None);
            }
            Some(ours) if order(&ours.version) > order(&theirs.version) => {
                return made(Some(format!("The firmware has an older template: {}", theirs.version)), None);
            }
            Some(ours) if self.templates.ours.is_none() => {
                notes.push(format!("This computer doesn't have {}, so all differences are listed.", ours.version))
            }
            Some(_) => {}
            None => notes.push("The setup doesn't name its template, so all differences are listed.".into()),
        }
        let found = upgrade(look, self.templates.ours, self.templates.newest);
        if !found.layers.is_empty() {
            let names: Vec<_> = found.layers.iter().map(|name| name.trim_start_matches('_').to_string()).collect();
            notes.push(format!(
                "Only one of the two versions has {}. Nothing changes there.",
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
    /// of the half that's plugged in
    pub serial: &'a str,
    pub ident: Option<&'a Ident>,
    pub halves: Option<&'a Halves>,
    /// the firmware on that half, and on the other one
    pub builds: &'a [Option<Build>; 2],
}

/// One of the things to know about a board, for both halves.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub title: &'static str,
    pub left: String,
    pub right: String,
    /// it shouldn't be so
    pub is_wrong: bool,
}

/// What a board and its halves are called.
pub fn names(product: Product) -> (&'static str, [&'static str; 2]) {
    match product {
        Product::Keyboard => ("ArcBoard mk22", ["Left half", "Right half"]),
        Product::Pedals => ("ArcPedals mk2", ["Left foot", "Right foot"]),
    }
}

/// What tells boards of a kind apart.
pub fn facts(said: &Said) -> Vec<Fact> {
    let Said { serial, ident, halves, builds } = *said;
    let Some(ident) = ident else {
        // it hasn't said yet which half it is
        return vec![Fact { title: "Serial", left: serial.into(), right: String::new(), is_wrong: false }];
    };
    let version = |[major, minor, patch]: [u8; 3]| format!("{major}.{minor}.{patch}");
    let fact = |title, this: String, other: String, is_wrong| {
        let (left, right) = if ident.is_left { (this, other) } else { (other, this) };
        Fact { title, left, right, is_wrong }
    };
    let other = builds[1].as_ref().map(|other| other.version);
    let its_other = halves.and_then(|halves| halves.other.clone());
    let none = || "Not detected".to_string();
    vec![
        fact(
            "Firmware",
            version(ident.version),
            other.map_or_else(none, version),
            other.is_some_and(|other| other != ident.version),
        ),
        fact("Serial", serial.into(), its_other.unwrap_or_else(none), false),
        fact("USB", "Connected".into(), String::new(), false),
    ]
}
