//! What the API says, as JSON.

use engine::{Installing, NotSaved, Saved, Stage, Status};
use model::{Front, Problem};
use serde_json::{Value, json};
use wire::files::{Refused, place_json};
use wire::ident::Product;
use wire::other_half::Step;
use wire::signals::{Copy, Meeting, OnOff, Palette, Telemetry};

use crate::computer::Allowed;
use crate::lights::Health;

/// What a keyboard does while it writes its other half's firmware. First that has to get to the keyboard.
pub fn step(step: Option<Step>) -> &'static str {
    match step {
        None => "sending",
        Some(Step::Checking) => "checking",
        Some(Step::Reaching) => "reaching",
        Some(Step::Erasing) => "erasing",
        Some(Step::Writing) => "writing",
        Some(Step::Starting) => "starting",
    }
}

pub fn version([major, minor, patch]: [u8; 3]) -> String {
    format!("{major}.{minor}.{patch}")
}

pub fn product(product: Product) -> &'static str {
    match product {
        Product::Keyboard => "keyboard",
        Product::Pedals => "pedals",
    }
}

/// An install that's under way.
pub fn installing(now: &Installing, title: Option<String>) -> Value {
    let is_by_hand = matches!(now.step, engine::Step::ByHand | engine::Step::Denied | engine::Step::MoveCable);
    json!({
        "board": now.board,
        "product": product(now.product),
        "name": view::names(now.product).0,
        // the firmware's version
        "title": title,
        "words": now.to_string(),
        "steps": now.way(),
        // how many of them. The next one is where it's at
        "done": now.at(),
        // the user has something to do
        "isByHand": is_by_hand,
        "canCancel": now.can_cancel(),
        // the keyboard says how far it is, with `writingOther`
        "isLong": now.step == engine::Step::OtherHalf,
    })
}

pub fn board(status: &Status) -> Value {
    let (stage, trouble) = match &status.stage {
        Stage::Starting => ("starting", None),
        Stage::Loading => ("loading", None),
        Stage::Ready => ("ready", None),
        Stage::Restarting => ("restarting", None),
        Stage::WritingOther => ("writingOther", None),
        Stage::Flashing => ("flashing", None),
        Stage::Trouble(why) => ("trouble", Some(why)),
    };
    let version = status.ident.as_ref().map(|ident| ident.version);
    let facts = view::facts(&view::Said {
        serial: &status.serial,
        ident: status.ident.as_ref(),
        halves: status.halves.as_ref(),
        builds: &status.builds,
    });
    let (name, sides) = view::names(status.product);
    json!({
        "product": product(status.product),
        "name": name,
        "sides": sides,
        // the half that the cable is in
        "usb": status.ident.as_ref().map(|ident| if ident.is_left { "left" } else { "right" }),
        "id": status.id,
        "serial": status.serial,
        "version": version.map(self::version),
        "facts": facts,
        "demos": view::demos(status.product, status.ident.as_ref()),
        "isActive": status.is_active,
        "stage": stage,
        "trouble": trouble,
        "appLayer": status.app_layer,
        "storage": status.storage.map(|(used, total)| json!({"usedKb": used, "totalKb": total})),
        "warning": status.warning,
    })
}

/// To a tenth: the rest is noise.
pub fn ms(ms: Option<f32>) -> Value {
    json!(ms.map(|ms| (f64::from(ms) * 10.0).round() / 10.0))
}

pub fn front(Front { bundle_id, name, site }: &Front) -> Value {
    json!({"bundleId": bundle_id, "name": name, "site": site})
}

/// The keyboard's own colours, as its screens have them.
pub fn palette(Palette { is_rainbow, colours }: &Palette) -> Value {
    let hex = colours.map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"));
    json!({"colours": hex, "isRainbow": is_rainbow})
}

/// `null` without a meeting.
pub fn meeting(meeting: Meeting) -> Value {
    let Some(app) = app(meeting) else { return Value::Null };
    let of = |key| match key {
        OnOff::Unknown => "unknown",
        OnOff::Off => "off",
        OnOff::Live => "live",
    };
    json!({"app": app, "mic": of(meeting.mic), "camera": of(meeting.camera)})
}

/// The app that a meeting is in.
pub fn app(meeting: Meeting) -> Option<&'static str> {
    [None, Some("Zoom"), Some("Teams"), Some("Slack"), Some("Meet")].get(meeting.app as usize).copied().flatten()
}

pub fn telemetry(second: &Telemetry) -> Value {
    let copy = match second.copy {
        Copy::Unknown => "unknown",
        Copy::Same => "same",
        Copy::Copying => "copying",
        Copy::Failed => "failed",
    };
    json!({"second": second.second, "scans": second.scans, "longestUs": second.longest_us, "copy": copy})
}

/// How WLED is.
pub fn wled(health: &Health) -> Value {
    let (state, why) = match health {
        Health::Unknown => (None, None),
        Health::Fine => (Some("fine"), None),
        Health::Warning(why) => (Some("warning"), Some(why)),
        Health::Trouble(why) => (Some("trouble"), Some(why)),
    };
    json!({"state": state, "why": why})
}

pub fn allowed(allowed: Allowed) -> &'static str {
    match allowed {
        Allowed::Yes => "yes",
        Allowed::No => "no",
        Allowed::NotAsked => "not asked",
        Allowed::NotRunning => "not running",
    }
}

pub fn problems(problems: &[Problem]) -> Value {
    problems.iter().map(|Problem { at, why }| json!({"at": place_json(at), "why": why})).collect()
}

/// A save that worked, or that would.
pub fn saved(Saved { problems, restarts }: &Saved) -> Value {
    json!({"problems": self::problems(problems), "restarts": restarts})
}

/// Why a save didn't happen, and for the changes that can't go in what's there now.
pub fn not_saved(why: &NotSaved) -> Value {
    match why {
        NotSaved::Failed(why) => json!({"error": why}),
        NotSaved::Refused(refused) => {
            let one = |(at, why): &_| match why {
                Refused::Changed(now) => json!({"at": place_json(at), "why": "changed", "now": now}),
                Refused::Wrong(why) => json!({"at": place_json(at), "why": why}),
            };
            let is_changed = refused.iter().any(|(_, why)| matches!(why, Refused::Changed(_)));
            let error = if is_changed { "it was changed on another computer too" } else { "a change is wrong" };
            json!({"error": error, "refused": refused.iter().map(one).collect::<Vec<_>>()})
        }
    }
}
