//! What a day's motion of the trackballs says about their bearings: the flicks in it, how far and how quickly the ball
//! rolls out after each, and how much of the time it creeps. `docs/trackball-care.md` has why. When something in here
//! changes what comes out, [`FORMULAS`] goes up, and the days that still have a recording are worked out again.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// The version of all that's worked out here.
pub const FORMULAS: u64 = 1;

/// A flick gets at least this fast, in mm/s. In the user's first recordings it's where a push looks like one
/// (2026-12-27): three in ten of the pushes over it stay under 100.
const FAST: f64 = 75.0;
/// Flicks are compared with those that got about as fast: each band's top speed is a third over the one before it.
const BAND: f64 = 4.0 / 3.0;
const BANDS: u32 = 8;
/// From almost still to the top, in ms.
const RISES: f64 = 150.0;
/// Parts of the top speed: what's almost still, and between which two it's timed how quickly the speed changes. Closer to
/// the top and to the end the speed changes too little to say when it was there.
const STILL: f64 = 0.1;
const LOW: f64 = 0.3;
const HIGH: f64 = 0.9;
/// How much the speed can go the wrong way without it being a second push.
const WOBBLE: f64 = 0.1;
/// Slower than this, in mm/s, for at least this many ms is slow movement.
const SLOW: f64 = 20.0;
const SLOW_FOR: f64 = 100.0;
/// Over how many readings speeds are averaged. A slow ball gives a count now and then, so that needs more.
const FOR_FLICKS: usize = 3;
const FOR_SLOW: usize = 5;
/// A typical flick is drawn from this many readings before the top to this many after it, from these bands.
const BEFORE: usize = 10;
const AFTER: usize = 30;
const DRAWN: std::ops::RangeInclusive<u32> = 1..=2;
const DRAWN_FROM: usize = 10;
const MM: f64 = 25.4;

struct Flick {
    band: u32,
    /// in mm, after the top
    distance: f64,
    /// in mm/s²
    slowing: f64,
    speeding: f64,
    /// parts of the top speed
    shape: [f64; BEFORE + 1 + AFTER],
}

/// What a ball did at one sensor speed.
#[derive(Default)]
struct Moves {
    ms: f64,
    slow_ms: f64,
    cable_ms: f64,
    flicks: Vec<Flick>,
}

/// One stretch, as a line of a recording has it.
pub struct Stretch<'a> {
    pub ball: usize,
    pub at: u32,
    pub cpi: u16,
    pub has_cable: bool,
    pub every: f64,
    pub xy: &'a [[i16; 2]],
}

/// A day's motion, as it comes in.
#[derive(Default)]
pub struct Motions {
    /// By the sensor's speed. The day's result is from the one that the ball moved most at: another is for scrolling, or
    /// for a layer, and moves in its own way.
    balls: [BTreeMap<u16, Moves>; 2],
    /// each change of the mouse buttons, by the keyboard's clock
    buttons: Vec<(u32, u8)>,
}

/// Speeds in mm/s, each over this many readings around it. Before and after a stretch the ball is still.
fn speeds(xy: &[[i16; 2]], mm: f64, every: f64, over: usize) -> Vec<f64> {
    let around = |i: usize| &xy[i.saturating_sub(over / 2)..(i + over / 2 + 1).min(xy.len())];
    let along = |some: &[[i16; 2]], axis: usize| some.iter().map(|one| f64::from(one[axis])).sum::<f64>();
    let speed = |some: &[[i16; 2]]| along(some, 0).hypot(along(some, 1)) * mm / (over as f64 * every / 1000.0);
    (0..xy.len()).map(|i| speed(around(i))).collect()
}

/// After how many readings a speed that falls from the first one gets down to this. `None` if it doesn't.
fn falls_to(speed: f64, falling: impl Iterator<Item = f64>) -> Option<f64> {
    let mut before = None;
    for (i, now) in falling.enumerate() {
        if now <= speed {
            return Some(before.map_or(0.0, |before: f64| i as f64 - 1.0 + (before - speed) / (before - now)));
        }
        before = Some(now);
    }
    None
}

/// The flick with its top at `top`, which goes from `from` to `to`, if it's one push.
fn flick(speeds: &[f64], (from, top, to): (usize, usize, usize), every: f64) -> Option<Flick> {
    let fastest = speeds[top];
    let is_still = |i: Option<usize>| i.and_then(|i| speeds.get(i)).is_none_or(|speed| *speed <= STILL * fastest);
    if !is_still(from.checked_sub(1)) || !is_still(Some(to + 1)) || (top - from) as f64 * every > RISES {
        return None;
    }
    let is_one_way = |mut speeds: Box<dyn Iterator<Item = &f64> + '_>| {
        let mut least = fastest;
        speeds.all(|speed| {
            least = least.min(*speed);
            *speed <= least + WOBBLE * fastest
        })
    };
    if !is_one_way(Box::new(speeds[from..top].iter().rev())) || !is_one_way(Box::new(speeds[top..=to].iter())) {
        return None;
    }
    // still at both ends, which a stretch that was cut off isn't
    let quickness = |falling: &mut dyn Iterator<Item = f64>| {
        let falling: Vec<_> = falling.chain([0.0]).collect();
        let time =
            falls_to(LOW * fastest, falling.iter().copied())? - falls_to(HIGH * fastest, falling.iter().copied())?;
        (time > 0.0).then(|| (HIGH - LOW) * fastest / (time * every / 1000.0))
    };
    let shape = std::array::from_fn(|i| {
        let at = (top + i).checked_sub(BEFORE).filter(|at| (from..=to).contains(at));
        at.map_or(0.0, |at| speeds[at] / fastest)
    });
    Some(Flick {
        band: ((fastest / FAST).ln() / BAND.ln()).floor().clamp(0.0, f64::from(BANDS - 1)) as u32,
        distance: speeds[top + 1..=to].iter().sum::<f64>() * every / 1000.0,
        slowing: quickness(&mut speeds[top..=to].iter().copied())?,
        speeding: quickness(&mut speeds[from..=top].iter().rev().copied())?,
        shape,
    })
}

/// Where the pushes in a stretch are, from almost still to almost still: the start, the top and the end of each.
fn pushes(speeds: &[f64]) -> Vec<(usize, usize, usize)> {
    let mut by_speed: Vec<_> = (0..speeds.len()).filter(|i| speeds[*i] >= FAST).collect();
    by_speed.sort_by(|a, b| speeds[*b].total_cmp(&speeds[*a]));
    let mut is_taken = vec![false; speeds.len()];
    let mut all = vec![];
    for top in by_speed {
        if is_taken[top] {
            continue;
        }
        let is_in = |i: usize| !is_taken[i] && speeds[i] > STILL * speeds[top];
        let from = (0..top).rev().take_while(|i| is_in(*i)).last().unwrap_or(top);
        let to = (top + 1..speeds.len()).take_while(|i| is_in(*i)).last().unwrap_or(top);
        is_taken[from..=to].fill(true);
        all.push((from, top, to));
    }
    all
}

/// The number that this part of them is under. They're in order, and there's at least one.
fn quantile(sorted: &[f64], part: f64) -> f64 {
    let at = part * (sorted.len() - 1) as f64;
    let (below, above) = (sorted[at.floor() as usize], sorted[at.ceil() as usize]);
    below + (above - below) * at.fract()
}

fn rounded(number: f64) -> f64 {
    (number * 1000.0).round() / 1000.0
}

impl Motions {
    pub fn press(&mut self, at: u32, down: u8) {
        if self.buttons.last().is_some_and(|(before, _)| (at.wrapping_sub(*before) as i32) < 0) {
            // the keyboard has started again
            self.buttons.clear();
        }
        self.buttons.push((at, down));
    }

    fn is_held(&self, from: u32, to: u32) -> bool {
        let is_after = |at: u32, than: u32| at.wrapping_sub(than) as i32 > 0;
        for (at, down) in self.buttons.iter().rev().filter(|(at, _)| !is_after(*at, to)) {
            if *down != 0 {
                return true;
            }
            if !is_after(*at, from) {
                break;
            }
        }
        false
    }

    pub fn roll(&mut self, Stretch { ball, at, cpi, has_cable, every, xy }: Stretch) {
        let mm = MM / f64::from(cpi);
        let ms = xy.len() as f64 * every;
        let slowly = speeds(xy, mm, every, FOR_SLOW);
        let slow = slowly.chunk_by(|a, b| (*a < SLOW) == (*b < SLOW)).filter(|some| some[0] < SLOW);
        let slow_ms = slow.map(|some| some.len() as f64 * every).filter(|ms| *ms >= SLOW_FOR).sum::<f64>();
        let speeds = speeds(xy, mm, every, FOR_FLICKS);
        let raw = |i: usize| f64::from(xy[i][0]).hypot(f64::from(xy[i][1])) * mm / (every / 1000.0);
        let time = |i: usize| at.wrapping_add((i as f64 * every) as u32);
        let found = pushes(&speeds).into_iter().filter(|(from, top, to)| {
            // it goes on where a packet is missing
            let is_cut =
                *from == 0 && raw(0) > 0.5 * speeds[*top] || *to + 1 == xy.len() && raw(*to) > LOW * speeds[*top];
            !is_cut && !self.is_held(time(*from), time(*to))
        });
        let flicks: Vec<_> = found.filter_map(|push| flick(&speeds, push, every)).collect();
        let moves = self.balls[ball].entry(cpi).or_default();
        moves.ms += ms;
        moves.slow_ms += slow_ms;
        moves.cable_ms += if has_cable { ms } else { 0.0 };
        moves.flicks.extend(flicks);
    }

    /// What `days.jsonl` keeps of it. Each number of `bands` is a band, how many it's from, and the result.
    pub fn json(&self, names: [&str; 2]) -> Value {
        let mut out = Map::from_iter([("formulas".to_string(), json!(FORMULAS))]);
        for (name, by_cpi) in names.iter().zip(&self.balls) {
            let Some((cpi, moves)) = by_cpi.iter().max_by(|a, b| a.1.ms.total_cmp(&b.1.ms)) else { continue };
            out.insert((*name).into(), moves.json(*cpi));
        }
        out.into()
    }
}

/// How long the balls moved in what [`Motions::json`] has.
pub fn moved_ms(measures: &Value) -> f64 {
    let balls = measures.as_object().into_iter().flat_map(Map::values);
    balls.filter_map(|ball| ball.get("movedMs")?.as_f64()).sum()
}

impl Moves {
    fn json(&self, cpi: u16) -> Value {
        let bands = |what: fn(&Flick) -> f64, part: f64| {
            let in_band = |band: u32| {
                let mut all: Vec<_> = self.flicks.iter().filter(|flick| flick.band == band).map(what).collect();
                all.sort_by(f64::total_cmp);
                (!all.is_empty()).then(|| json!([band, all.len(), rounded(quantile(&all, part))]))
            };
            (0..BANDS).filter_map(in_band).collect::<Vec<_>>()
        };
        let drawn: Vec<_> = self.flicks.iter().filter(|flick| DRAWN.contains(&flick.band)).collect();
        let shape = (drawn.len() >= DRAWN_FROM).then(|| {
            let at = |i: usize| {
                let mut all: Vec<_> = drawn.iter().map(|flick| flick.shape[i]).collect();
                all.sort_by(f64::total_cmp);
                (quantile(&all, 0.5) * 100.0).round() as u32
            };
            (0..=BEFORE + AFTER).map(at).collect::<Vec<_>>()
        });
        let slow =
            (self.ms > 0.0).then(|| json!([0, (self.ms / 1000.0) as u64, rounded(self.slow_ms / self.ms * 100.0)]));
        json!({
            "cpi": cpi,
            "cable": self.cable_ms * 2.0 > self.ms,
            "movedMs": self.ms.round() as u64,
            "slowMs": self.slow_ms.round() as u64,
            "flicks": self.flicks.len(),
            "bands": {
                "slowing": bands(|flick| flick.slowing, 0.5),
                "distance": bands(|flick| flick.distance, 0.5),
                "slow": slow.into_iter().collect::<Vec<_>>(),
                // the quickest tenth, and the gentlest fifth
                "speeding": bands(|flick| flick.speeding, 0.9),
                "gentle": bands(|flick| flick.slowing, 0.2),
            },
            "shape": shape,
        })
    }
}

/// When the first and the last speed of a typical flick are, in ms from its top.
pub const DRAWN_MS: [i32; 2] = [-(BEFORE as i32) * 10, AFTER as i32 * 10];

#[cfg(test)]
mod tests {
    use super::*;

    /// A push that gets to `top` counts a reading in 6 steps, then loses `friction` of them with each.
    fn push(top: f64, friction: f64) -> Vec<[i16; 2]> {
        let up = (1..=6).map(|i| top * f64::from(i) / 6.0);
        let down = (1..).map(|i| top - friction * f64::from(i)).take_while(|speed| *speed > 0.0);
        up.chain(down).map(|speed| [speed.round() as i16, 0]).filter(|xy| *xy != [0, 0]).collect()
    }

    fn rolled(all: &[Vec<[i16; 2]>]) -> Motions {
        let mut motions = Motions::default();
        for (i, xy) in all.iter().enumerate() {
            let at = i as u32 * 2_000;
            motions.roll(Stretch { ball: 0, at, cpi: 1_000, has_cable: true, every: 10.0, xy });
        }
        motions
    }

    fn flicks(motions: &Motions) -> &[Flick] {
        &motions.balls[0][&1_000].flicks
    }

    #[test]
    fn a_push_is_found_and_measured() {
        // 60 counts in 10 ms at 1,000 an inch are 152 mm/s, and 3 fewer each time are 762 mm/s²
        let motions = rolled(&[push(60.0, 3.0)]);
        let [one] = flicks(&motions) else { panic!("there's one") };
        assert_eq!(one.band, 2);
        assert!((one.slowing - 762.0).abs() < 30.0, "{}", one.slowing);
        assert!((one.speeding - 2_540.0).abs() < 250.0, "{}", one.speeding);
        // 54 + 51 + … + 3 counts: averaged over three, the top is a reading later
        assert!((one.distance - 13.0).abs() < 0.5, "{}", one.distance);
        assert!((one.shape[BEFORE] - 1.0).abs() < 1e-9 && one.shape[BEFORE + 10] < 0.6 && one.shape[0] == 0.0);
    }

    #[test]
    fn more_friction_shows_in_each_measure() {
        let [clean, dirty] = [3.0, 4.0].map(|friction| rolled(&[push(60.0, friction)]));
        let [clean, dirty] = [&flicks(&clean)[0], &flicks(&dirty)[0]];
        assert!(dirty.slowing > clean.slowing * 1.25 && dirty.distance < clean.distance * 0.8);
    }

    #[test]
    fn what_isnt_a_flick() {
        let slow = push(20.0, 1.0);
        let long: Vec<_> = (1..=30).map(|i| [2 * i, 0]).chain((0..20).map(|i| [57 - 3 * i, 0])).collect();
        let mut again = push(60.0, 3.0);
        for (i, xy) in again[14..22].iter_mut().enumerate() {
            xy[0] += [4, 10, 18, 24, 24, 18, 10, 4][i];
        }
        let end = push(60.0, 3.0)[8..].to_vec();
        let start = push(60.0, 3.0)[..9].to_vec();
        for (what, xy) in [("slow", slow), ("long", long), ("two", again), ("the end", end), ("the start", start)] {
            assert_eq!(flicks(&rolled(&[xy])).len(), 0, "{what}");
        }
        // two apart in a stretch are two
        let two = [push(60.0, 3.0), vec![[0, 0]; 6], push(50.0, 3.0)].concat();
        assert_eq!(flicks(&rolled(&[two])).len(), 2);
    }

    #[test]
    fn none_while_a_button_is_held() {
        // held from before, pressed during it, let go of during it, and all of it before and after
        for (buttons, count) in [
            (vec![(900, 1)], 0),
            (vec![(1_100, 1), (1_120, 0)], 0),
            (vec![(900, 1), (1_100, 0)], 0),
            (vec![(900, 1), (950, 0)], 1),
            (vec![(2_000, 1)], 1),
            // that was before it started again
            (vec![(50_000, 1), (950, 0)], 1),
        ] {
            let mut motions = Motions::default();
            for (at, down) in &buttons {
                motions.press(*at, *down);
            }
            let xy = push(60.0, 3.0);
            motions.roll(Stretch { ball: 0, at: 1_000, cpi: 1_000, has_cable: true, every: 10.0, xy: &xy });
            assert_eq!(flicks(&motions).len(), count, "{buttons:?}");
        }
    }

    #[test]
    fn slow_movement_is_a_share_of_the_time() {
        // 2 counts in 10 ms are 5 mm/s, and 20 are 51
        let motions = rolled(&[[vec![[2, 0]; 60], vec![[20, 0]; 40]].concat()]);
        let json = motions.json(["right", "left"]);
        let share = json["right"]["bands"]["slow"][0][2].as_f64().unwrap();
        assert!((share - 60.0).abs() < 4.0, "{share}");
        assert_eq!((&json["left"], &json["right"]["shape"]), (&Value::Null, &Value::Null));
        // a moment of it in between isn't
        let quick = [vec![[20, 0]; 20], vec![[2, 0]; 6], vec![[20, 0]; 20]].concat();
        assert_eq!(rolled(&[quick]).json(["right", "left"])["right"]["slowMs"], 0);
    }

    #[test]
    fn a_day_goes_by_the_speed_that_it_moved_most_at() {
        let mut motions = rolled(&vec![push(60.0, 3.0); 12]);
        let xy = push(60.0, 3.0);
        for (ball, has_cable) in [(0, true), (1, false)] {
            motions.roll(Stretch { ball, at: 90_000, cpi: 400, has_cable, every: 10.0, xy: &xy });
        }
        let json = motions.json(["right", "left"]);
        let of = |ball: &str| (json[ball]["cpi"].clone(), json[ball]["cable"].clone(), json[ball]["flicks"].clone());
        assert_eq!(of("right"), (json!(1_000), json!(true), json!(12)));
        assert_eq!(of("left"), (json!(400), json!(false), json!(1)));
        assert_eq!(json["right"]["shape"].as_array().unwrap().len(), 41);
        assert_eq!(json["right"]["shape"][BEFORE], 100);
        assert_eq!(moved_ms(&json), 12.0 * 250.0 + 250.0);
    }
}
