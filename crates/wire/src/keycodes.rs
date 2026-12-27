//! The end of `layers.bin`, and the file `keycodes` from firmware 6.0: what the keycodes that the keyboard runs itself do, and the mod-taps and layer-taps with a
//! hold mode of their own. The format is in the firmware's `layers-overlay.md`.

use std::collections::BTreeMap;

use model::{Device, Does, HoldMode, Keycode, Lookup, MAX_BEHAVIOURS, MAX_STEP_BYTES, Place, Problem, Step, TapHold};

use crate::packet::u16_at;

/// The most mod-taps and layer-taps with a hold mode of their own (`CUSTOM_KEYCODES_MAX_OVERRIDES`).
pub const MAX_HOLD_MODES: usize = 16;

const FORMAT: u8 = 1;
const TAP_HOLD: u8 = 1;
const MACRO: u8 = 2;

// a macro's steps
const TEXT: u8 = 1;
const TAP: u8 = 2;
const DOWN: u8 = 3;
const UP: u8 = 4;
const WAIT: u8 = 5;

/// One keycode's entry, without its index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    kind: u8,
    mode: u8,
    /// a tap / hold's numbers: its tap, hold, double tap, tap then hold, and term
    pub tap_hold: [u16; 5],
    /// a macro's
    pub steps: Vec<u8>,
}

/// What this end of the file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keycodes {
    /// how many keycodes the keyboard runs, with those that it has built in
    pub count: u8,
    /// by number after [`model::Board::first_behaviour`], those that aren't as they were built in
    pub entries: BTreeMap<u8, Entry>,
    /// by keycode
    pub hold_modes: BTreeMap<u16, u8>,
}

/// With a factory, only the entries that differ from its at the same number are in it: the keyboard has the others.
pub fn keycode_section(look: &Lookup, factory: Option<&Lookup>, problems: &mut Vec<Problem>) -> Vec<u8> {
    let ours = entries(look, problems);
    let built_in = factory.map(|factory| entries(factory, &mut Vec::new())).unwrap_or_default();
    let given: Vec<_> = ours.iter().enumerate().filter(|(at, entry)| built_in.get(*at) != Some(entry)).collect();
    let modes = hold_modes(look, problems);

    let mut out = vec![FORMAT, ours.len() as u8, given.len() as u8, modes.len() as u8];
    let mut steps: Vec<u8> = Vec::new();
    for (at, entry) in given {
        out.extend([at as u8, entry.kind, entry.mode, 0]);
        let numbers = match entry.kind {
            MACRO => [steps.len() as u16, entry.steps.len() as u16, 0, 0, 0],
            _ => entry.tap_hold,
        };
        out.extend(numbers.into_iter().flat_map(u16::to_be_bytes));
        steps.extend(&entry.steps);
    }
    for (keycode, mode) in modes {
        out.extend(keycode.to_be_bytes());
        out.extend([mode, 0]);
    }
    out.extend((steps.len() as u16).to_be_bytes());
    out.extend(steps);
    out
}

fn entries(look: &Lookup, problems: &mut Vec<Problem>) -> Vec<Entry> {
    look.behaviours.iter().map(|(name, does)| entry(look, name, does, problems)).collect()
}

fn entry(look: &Lookup, name: &str, does: &Does, problems: &mut Vec<Problem>) -> Entry {
    // one that isn't there does nothing, and the rest still works
    let mut number = |keycode: &Keycode| {
        look.keycode(keycode, Device::Keyboard).unwrap_or_else(|why| {
            problems.push(Problem::new(Place::Keycode(name.into()), why));
            0
        })
    };
    let mut steps = Vec::new();
    let mut add = |step: &Step| {
        let (tag, value) = match step {
            Step::Text(text) => {
                steps.push(TEXT);
                steps.extend(text.bytes());
                return steps.push(0);
            }
            Step::Tap(k) => (TAP, number(k)),
            Step::Down(k) => (DOWN, number(k)),
            Step::Up(k) => (UP, number(k)),
            Step::Wait(ms) => (WAIT, *ms as u16),
        };
        steps.push(tag);
        steps.extend(value.to_be_bytes());
    };
    match does {
        Does::Text(text) => add(&Step::Text(text.clone())),
        Does::Macro(all) => all.iter().for_each(add),
        Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, term, hold_mode }) => {
            let mut action = |k: &Option<Keycode>| k.as_ref().map_or(0, &mut number);
            let tap_hold =
                [action(tap), action(hold), action(double_tap), action(tap_then_hold), term.unwrap_or(0) as u16];
            return Entry { kind: TAP_HOLD, mode: hold_mode.map_or(0, |m| m as u8), tap_hold, steps };
        }
        _ => unreachable!("the lookup has only what the keyboard runs"),
    }
    Entry { kind: MACRO, mode: 0, tap_hold: [0; 5], steps }
}

/// The mod-taps and layer-taps with a hold mode, by their numbers.
fn hold_modes(look: &Lookup, problems: &mut Vec<Problem>) -> Vec<(u16, u8)> {
    let mut out = Vec::new();
    for (name, named) in &look.setup.keycodes {
        let Some(mode) = named.does_on(name, look.os).tap_hold_mode() else { continue };
        let number = match look.keycode(&Keycode(name.clone()), Device::Keyboard) {
            Ok(_) if out.len() == MAX_HOLD_MODES => {
                Err(format!("the keyboard has room for {MAX_HOLD_MODES} mod-taps and layer-taps with a hold mode"))
            }
            number => number,
        };
        match number {
            Ok(number) => out.push((number, mode as u8)),
            Err(why) => problems.push(Problem::new(Place::Keycode(name.clone()), why)),
        }
    }
    out
}

/// The other way, for a firmware with so many keycodes built in. Fails if there's something in it that the keyboard
/// wouldn't take: then it takes none of the file (its `keycode_section.c`).
pub fn read_keycodes(bytes: &[u8], built_in: u8) -> Result<Keycodes, String> {
    let mut left = bytes;
    let mut take = |count: usize| left.split_off(..count).ok_or("it ends too soon");
    let &[FORMAT, count, given, modes] = take(4)? else { return Err("it's another format".into()) };
    if count as usize > MAX_BEHAVIOURS || modes as usize > MAX_HOLD_MODES {
        return Err("there's no room for that many".into());
    }
    let (entries, modes) = (take(given as usize * 14)?, take(modes as usize * 4)?);
    let length = u16_at(take(2)?, 0) as usize;
    let steps = take(length)?;
    if !left.is_empty() || steps.len() > MAX_STEP_BYTES {
        return Err("it's too long".into());
    }
    let is_mode = |mode: u8| HoldMode::ALL.iter().any(|(_, m)| *m as u8 == mode);

    let mut out = Keycodes { count, entries: BTreeMap::new(), hold_modes: BTreeMap::new() };
    for bytes in entries.as_chunks::<14>().0 {
        let [at, kind, mode, zero, ..] = *bytes;
        let tap_hold: [u16; 5] = std::array::from_fn(|i| u16_at(bytes, 4 + 2 * i));
        let entry = match (kind, tap_hold) {
            (TAP_HOLD, tap_hold) if mode == 0 || is_mode(mode) => Entry { kind, mode, tap_hold, steps: Vec::new() },
            (MACRO, [from, length, 0, 0, 0]) if mode == 0 => {
                let steps = steps.get(from as usize..).and_then(|steps| steps.get(..length as usize));
                let steps =
                    steps.filter(|steps| are_steps(steps)).ok_or("it has a macro with steps that there aren't")?;
                Entry { kind, mode, tap_hold: [0; 5], steps: steps.to_vec() }
            }
            _ => return Err(format!("keycode {at} is neither a macro nor a tap / hold")),
        };
        let is_next = out.entries.last_key_value().is_none_or(|(last, _)| *last < at);
        if !is_next || at >= count || zero != 0 {
            return Err(format!("keycode {at} is out of place"));
        }
        out.entries.insert(at, entry);
    }
    if let Some(at) = (built_in..count).find(|at| !out.entries.contains_key(at)) {
        return Err(format!("nothing says what keycode {at} does"));
    }
    for [high, low, mode, zero] in modes.as_chunks().0 {
        if !is_mode(*mode) || *zero != 0 {
            return Err("it has a hold mode that there isn't".into());
        }
        out.hold_modes.insert(u16::from_be_bytes([*high, *low]), *mode);
    }
    Ok(out)
}

/// Whether these are steps, all of them whole.
fn are_steps(mut left: &[u8]) -> bool {
    let has_some = !left.is_empty();
    while !left.is_empty() {
        if take_step(&mut left).is_none() {
            return false;
        }
    }
    has_some
}

fn take_step(left: &mut &[u8]) -> Option<()> {
    match left.split_off_first()? {
        &TEXT => {
            let text = left.split_off(..left.iter().position(|c| *c == 0)?)?;
            left.split_off_first()?;
            (!text.is_empty() && text.iter().all(|c| matches!(c, b' '..=b'~' | b'\n' | b'\t'))).then_some(())
        }
        &TAP | &DOWN | &UP => left.split_off(..2).map(|_| ()),
        &WAIT => left.split_off(..2).filter(|ms| u16_at(ms, 0) <= 10_000).map(|_| ()),
        _ => None,
    }
}
