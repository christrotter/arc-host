//! What a made-up hand does with a trackball in a day, as the service records it, with a friction that's known. It's for
//! checking that the friction, and nothing else, is what's found in it.

use std::f64::consts::TAU;
use std::fmt::Write;

/// Numbers that look random and are the same each time.
struct Dice(u64);

impl Dice {
    /// From 0 up to 1.
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn within(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * self.roll()
    }
}

const CPI: f64 = 500.0;

pub struct Hand {
    /// 1 is clean, and 1.3 is 30% more to roll against
    pub friction: f64,
    /// how many times it moves to something and clicks it
    pub moves: u32,
    /// How hard it pushes: 1 as most days
    pub haste: f64,
}

/// A day of the right ball, or of the left. The same `seed` is the same day.
pub fn recording(date: &str, seed: u64, is_left: bool, hand: &Hand) -> String {
    let mut dice = Dice(seed.wrapping_mul(0x1000_0000_01B3));
    let mut out = String::new();
    let mut at = 60_000;
    let ball = if is_left { "left" } else { "right" };
    let mut say = |at: u32, what: &str| {
        let (hours, minutes, seconds) = (9 + at / 3_600_000, at / 60_000 % 60, at / 1000 % 60);
        let time = format!("{date}T{hours:02}:{minutes:02}:{seconds:02}.{:03}Z", at % 1000);
        writeln!(out, r#"{{"time":"{time}","at":{at},{what},"lost":0}}"#).expect("a text takes it");
    };
    for _ in 0..hand.moves {
        let direction = dice.within(0.0, TAU);
        let mut speeds = vec![];
        // a push, which the ball rolls out from. The finger can only make it stop sooner
        let top = hand.haste * 90.0 * dice.within(0.0, 1.5).exp();
        let rise = dice.within(6.0, 11.0).round();
        speeds.extend((1..=rise as u32).map(|i| top * (f64::from(i) / rise * TAU / 4.0).sin()));
        let brake = 900.0 * dice.roll() * dice.roll();
        let mut speed = top;
        while speed > 2.0 {
            speed -= (hand.friction * (500.0 + 6.0 * speed) + brake) * 0.01;
            speeds.push(speed.max(0.0));
        }
        // then it creeps the rest of the way, for longer if the ball is harder to move
        let creeps = dice.within(10.0, 40.0) * hand.friction;
        speeds.extend((0..creeps as u32).map(|_| dice.within(4.0, 14.0)));
        // a sensor counts whole steps, and keeps what's left of one
        let mut left = [0.0; 2];
        let mut xy: Vec<_> = speeds
            .iter()
            .map(|speed| {
                let along = [direction.cos(), direction.sin()].map(|part| speed * 0.01 / 25.4 * CPI * part);
                std::array::from_fn::<_, 2, _>(|axis| {
                    left[axis] += along[axis];
                    let whole = left[axis].trunc();
                    left[axis] -= whole;
                    whole as i16
                })
            })
            .collect();
        while xy.last() == Some(&[0, 0]) {
            xy.pop();
        }
        let xy: Vec<_> = xy.iter().map(|[x, y]| format!("[{x},{y}]")).collect();
        let readings = xy.len() as u32;
        say(at, &format!(r#""ball":"{ball}","cable":{},"cpi":{CPI},"every":10,"xy":[{}]"#, !is_left, xy.join(",")));
        at += readings * 10 + 150;
        say(at, r#""buttons":1"#);
        say(at + 80, r#""buttons":0"#);
        at += dice.within(1_000.0, 20_000.0) as u32;
    }
    out
}

/// A date from its number of days since 1970, as `2026-12-27`.
pub fn date(days: u64) -> String {
    // in years that start in March, and 400 of them at a time
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (year, day) = (year + era * 400, day - (153 * month + 2) / 5 + 1);
    let (year, month) = if month < 10 { (year, month + 3) } else { (year + 1, month - 9) };
    format!("{year:04}-{month:02}-{day:02}")
}

#[test]
fn dates() {
    let all = [(0, "1970-01-01"), (11_016, "2000-02-29"), (11_017, "2000-03-01"), (20_814, "2026-12-27")];
    for (days, name) in all {
        assert_eq!(date(days), name);
    }
}
