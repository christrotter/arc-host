//! How much worse a trackball rolls than when it was clean, day by day, from what [`crate::motion`] found in each. A ball
//! is compared with itself in the first days after its last cleaning, among flicks that got about as fast.
//! `docs/trackball-care.md` has why.

use serde_json::{Value, json};

use crate::motion::DRAWN_MS;

/// How many days say what clean is. Also how many a line is over.
const CLEAN_DAYS: usize = 7;
/// A day with fewer flicks is left out, and one in which the ball moved for fewer seconds.
const FLICKS: f64 = 20.0;
const SECONDS: f64 = 60.0;
/// A band with fewer flicks isn't compared.
const IN_BAND: f64 = 5.0;
/// Fewer percent than this come and go by themselves, so they aren't called better or worse.
const NOTHING: f64 = 3.0;

struct Measure {
    id: &'static str,
    title: &'static str,
    words: &'static str,
    unit: &'static str,
    /// 1 if more of it is worse, and -1 if less is
    worse: f64,
    /// how many a day needs
    needs: f64,
    /// It's on the graph from the start.
    is_shown: bool,
}

const MEASURES: [Measure; 5] = [
    Measure {
        id: "slowing",
        title: "Slowing down",
        words: "How quickly the ball loses speed after a flick. A dirty bearing stops it sooner",
        unit: "mm/s²",
        worse: 1.0,
        needs: FLICKS,
        is_shown: true,
    },
    Measure {
        id: "distance",
        title: "Flick distance",
        words: "How far the ball rolls after a flick’s top speed. Shorter is worse",
        unit: "mm",
        worse: -1.0,
        needs: FLICKS,
        is_shown: true,
    },
    Measure {
        id: "slow",
        title: "Slow movement",
        words: "How much of the time that the ball moves, it creeps. More of it is worse",
        unit: "%",
        worse: 1.0,
        needs: SECONDS,
        is_shown: true,
    },
    Measure {
        id: "speeding",
        title: "Speeding up",
        words: "How quickly the quickest tenth of the flicks gets to its top speed. Slower is worse",
        unit: "mm/s²",
        worse: -1.0,
        needs: FLICKS,
        is_shown: true,
    },
    Measure {
        id: "gentle",
        title: "Rolling out",
        words: "Slowing down, in the fifth of the flicks that lose speed most gently: the least of it is your finger’s",
        unit: "mm/s²",
        worse: 1.0,
        needs: FLICKS,
        is_shown: false,
    },
];

/// A day of one ball.
pub struct Day<'a> {
    pub date: &'a str,
    /// see `day_number`
    pub number: i64,
    pub mm: f64,
    /// what [`crate::motion::Motions::json`] has of the ball, or null
    pub found: &'a Value,
    pub firmware: Option<&'a str>,
}

/// When the ball was cleaned, and how far it had rolled by then that day, if that's known.
pub struct Cleaning {
    pub number: i64,
    pub mm: Option<f64>,
}

/// A band, how many flicks are in it (or seconds), and the result.
type Bands = Vec<(u64, f64, f64)>;

impl Measure {
    /// What a day has of it, if that's enough.
    fn of(&self, found: &Value) -> Option<Bands> {
        let all = found["bands"][self.id].as_array()?.iter();
        let all = all.filter_map(|one| Some((one[0].as_u64()?, one[1].as_f64()?, one[2].as_f64()?)));
        let all: Bands = all.filter(|(_, count, value)| *count >= IN_BAND && *value > 0.0).collect();
        (all.iter().map(|(_, count, _)| count).sum::<f64>() >= self.needs).then_some(all)
    }
}

fn median(mut all: Vec<f64>) -> Option<f64> {
    all.sort_by(f64::total_cmp);
    let half = all.len() / 2;
    if all.len() % 2 == 1 { Some(all[half]) } else { Some((all.get(half.checked_sub(1)?)? + all[half]) / 2.0) }
}

/// The value that half of what was counted is under, for each band.
fn clean(days: &[&Bands]) -> Bands {
    let mut bands: Vec<_> = days.iter().flat_map(|day| day.iter().map(|(band, ..)| *band)).collect();
    bands.sort_unstable();
    bands.dedup();
    let middle = |band: u64| {
        let mut all: Vec<_> = days.iter().flat_map(|day| day.iter()).filter(|one| one.0 == band).collect();
        all.sort_by(|a, b| a.2.total_cmp(&b.2));
        let count: f64 = all.iter().map(|one| one.1).sum();
        let mut under = 0.0;
        let value = all.iter().find(|one| {
            under += one.1;
            under * 2.0 >= count
        });
        (band, count, value.expect("the band is from one of them").2)
    };
    bands.into_iter().map(middle).collect()
}

/// By how much a day differs from clean, as a logarithm: the mean of its bands. `None` if they have none in common.
fn change(day: &Bands, clean: &Bands) -> Option<f64> {
    let (mut sum, mut weight) = (0.0, 0.0);
    for (band, count, value) in day {
        if let Some((_, others, was)) = clean.iter().find(|one| one.0 == *band) {
            let counts = count.min(*others);
            sum += counts * (value / was).ln();
            weight += counts;
        }
    }
    (weight > 0.0).then(|| sum / weight)
}

fn tenths(number: f64) -> f64 {
    (number * 10.0).round() / 10.0
}

/// Which cleaning a day is after, from 1 on, or 0 before the first. `None` on the day of one: it's half and half.
fn cycle(day: &Day, cleanings: &[Cleaning]) -> Option<usize> {
    let is_that_day = cleanings.iter().any(|cleaning| cleaning.number == day.number);
    (!is_that_day).then(|| cleanings.iter().filter(|cleaning| cleaning.number < day.number).count())
}

/// The days and the cleanings are in order.
pub fn json(days: &[Day], cleanings: &[Cleaning]) -> Value {
    let (mut since, mut total) = (0.0, 0.0);
    let mut cycles = vec![];
    let mut at = vec![];
    let mut next = cleanings.iter().peekable();
    for day in days {
        while let Some(cleaning) = next.next_if(|cleaning| cleaning.number <= day.number) {
            // what it rolled that day before it was cleaned
            since = if cleaning.number == day.number { -cleaning.mm.unwrap_or(day.mm) } else { 0.0 };
        }
        since += day.mm;
        total += day.mm;
        cycles.push(cycle(day, cleanings));
        at.push((since.max(0.0), total));
    }
    let measures: Vec<_> = MEASURES.iter().map(|measure| of_measure(measure, days, &cycles, &at)).collect();
    json!({
        "measures": measures,
        "changes": changes(days),
        "cleanDays": CLEAN_DAYS,
        "flick": typical(days, &cycles),
        "since": days.iter().zip(&at).map(|(day, (since, total))| json!({
            "date": day.date,
            "rolled": tenths(*since),
            "total": tenths(*total),
        })).collect::<Vec<_>>(),
    })
}

fn of_measure(measure: &Measure, days: &[Day], cycles: &[Option<usize>], at: &[(f64, f64)]) -> Value {
    let found: Vec<_> = days.iter().map(|day| measure.of(day.found)).collect();
    // the days of a cycle that have a result
    let of_cycle = |wanted: usize| {
        let all = days.iter().zip(&found).zip(cycles).zip(at).filter(move |((_, cycle), _)| **cycle == Some(wanted));
        all.filter_map(|(((day, found), _), at)| Some((day, found.as_ref()?, at))).collect::<Vec<_>>()
    };
    let last_cycle = cycles.iter().flatten().max().copied().unwrap_or_default();
    let mut points = vec![];
    let (mut clean_days, mut clean_value, mut now) = (0, None, None);
    for number in 0..=last_cycle {
        let all = of_cycle(number);
        let first: Vec<_> = all.iter().take(CLEAN_DAYS).map(|(_, found, _)| *found).collect();
        let clean = clean(&first);
        let weight: f64 = clean.iter().map(|one| one.1).sum();
        // among flicks as fast as they were then
        let typical = (clean.iter().map(|one| one.1 * one.2.ln()).sum::<f64>() / weight).exp();
        let changed: Vec<_> =
            all.iter().filter_map(|(day, found, at)| Some((*day, change(found, &clean)?, **at))).collect();
        let percent = |change: f64| ((change * measure.worse).exp() - 1.0) * 100.0;
        let mut last = None;
        for (day, by, (rolled, total)) in &changed {
            let lately = changed
                .iter()
                .filter(|(other, ..)| (day.number - CLEAN_DAYS as i64 + 1..=day.number).contains(&other.number));
            let line = percent(median(lately.map(|one| one.1).collect()).expect("the day itself is one"));
            last = Some(line);
            points.push(json!({
                "date": day.date,
                "cycle": number,
                "rolled": tenths(*rolled),
                "total": tenths(*total),
                "value": tenths(typical * by.exp()),
                "worse": tenths(percent(*by)),
                "line": tenths(line),
            }));
        }
        (clean_days, clean_value, now) = (first.len(), (!first.is_empty()).then(|| tenths(typical)), last);
    }
    let has_clean = clean_days == CLEAN_DAYS;
    let words = match now {
        None if points.is_empty() => "Nothing yet".to_string(),
        None => "Nothing yet since the cleaning".to_string(),
        Some(_) if !has_clean => format!("Learning what clean is, {clean_days} of {CLEAN_DAYS} days"),
        Some(now) if now.abs() < NOTHING => "About as when it was clean".into(),
        Some(now) => format!("{:.0}% {} than when it was clean", now.abs(), if now > 0.0 { "worse" } else { "better" }),
    };
    json!({
        "id": measure.id,
        "title": measure.title,
        "words": measure.words,
        "unit": measure.unit,
        "isShown": measure.is_shown,
        "days": points.len(),
        "clean": clean_value,
        "now": now.filter(|_| has_clean).map(tenths),
        "state": words,
        "points": points,
    })
}

/// What else changed from one day to the next, and could be taken for dirt.
fn changes(days: &[Day]) -> Vec<Value> {
    let mut out = vec![];
    let mut add = |day: &Day, words: String| out.push(json!({"date": day.date, "words": words}));
    let (mut firmware, mut cpi, mut cable) = (None, None, None);
    for day in days {
        if let Some(now) = day.firmware
            && firmware.replace(now).is_some_and(|before| before != now)
        {
            add(day, format!("Firmware {now}"));
        }
        if let Some(now) = day.found["cpi"].as_u64()
            && let Some(before) = cpi.replace(now).filter(|before| *before != now)
        {
            add(day, format!("Trackball speed {before} to {now} CPI"));
        }
        if let Some(now) = day.found["cable"].as_bool()
            && cable.replace(now).is_some_and(|before| before != now)
        {
            add(day, "USB cable in the other half".into());
        }
    }
    out
}

/// A typical flick when the ball was clean, and one of the last days: its speed in percent of the top, every 10 ms.
fn typical(days: &[Day], cycles: &[Option<usize>]) -> Value {
    let last = cycles.iter().flatten().max();
    let of_last = days.iter().zip(cycles).filter(|(_, cycle)| cycle.is_some() && cycle.as_ref() == last);
    let shape = |day: &Day| -> Option<Vec<f64>> { day.found["shape"].as_array()?.iter().map(Value::as_f64).collect() };
    let all: Vec<_> = of_last.filter_map(|(day, _)| shape(day)).collect();
    let mean = |some: &[Vec<f64>]| {
        let long = some.iter().map(Vec::len).min()?;
        let at = |i: usize| tenths(some.iter().map(|one| one[i]).sum::<f64>() / some.len() as f64);
        Some((0..long).map(at).collect::<Vec<_>>())
    };
    let (clean, later) = all.split_at(all.len().min(CLEAN_DAYS));
    json!({
        "from": DRAWN_MS[0],
        "to": DRAWN_MS[1],
        "clean": mean(clean),
        "now": mean(&later[later.len().saturating_sub(CLEAN_DAYS)..]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(slowing: f64, count: u64) -> Value {
        json!({"cpi": 500, "cable": true, "bands": {"slowing": [[2, count, slowing], [3, 2, 1.0]]}})
    }

    /// Days in a row, from day 0, with these results.
    fn graph(all: &[Value], cleanings: &[i64]) -> Value {
        let dates: Vec<_> = (0..all.len()).map(|i| format!("day {i}")).collect();
        let day = |(i, found): (usize, _)| Day {
            date: &dates[i],
            number: i as i64,
            mm: 100.0,
            found,
            firmware: Some("6.8.0"),
        };
        let days: Vec<_> = all.iter().enumerate().map(day).collect();
        let cleanings: Vec<_> = cleanings.iter().map(|number| Cleaning { number: *number, mm: Some(30.0) }).collect();
        json(&days, &cleanings)
    }

    fn slowing(graph: &Value) -> &Value {
        &graph["measures"][0]
    }

    #[test]
    fn its_compared_with_the_first_days() {
        let all: Vec<_> = (0..20).map(|i| found(if i < 7 { 1000.0 } else { 1200.0 }, 30)).collect();
        let graph = graph(&all, &[]);
        let one = slowing(&graph);
        assert_eq!((&one["clean"], &one["now"], &one["days"]), (&json!(1000.0), &json!(20.0), &json!(20)));
        assert_eq!(one["state"], "20% worse than when it was clean");
        let lines: Vec<_> = (0..20).map(|i| one["points"][i]["line"].as_f64().unwrap()).collect();
        assert_eq!((lines[6], lines[9], lines[10]), (0.0, 0.0, 20.0), "the line is the middle of 7 days");
        assert_eq!((&one["points"][7]["worse"], &one["points"][7]["value"]), (&json!(20.0), &json!(1200.0)));
        assert_eq!(one["points"][7]["rolled"], 800.0);
        assert_eq!(
            (&graph["measures"][1]["state"], &graph["measures"][1]["now"]),
            (&json!("Nothing yet"), &Value::Null)
        );
    }

    #[test]
    fn less_can_be_worse() {
        let of = |mm: f64| json!({"bands": {"distance": [[1, 40, mm]]}});
        let all: Vec<_> = (0..14).map(|i| of(if i < 7 { 8.0 } else { 4.0 })).collect();
        assert_eq!(graph(&all, &[])["measures"][1]["now"], 100.0);
    }

    #[test]
    fn a_cleaning_starts_it_again() {
        let mut all: Vec<_> = (0..12).map(|i| found(1000.0 + 20.0 * i as f64, 30)).collect();
        // on the day of the cleaning it's some of both
        all.push(found(5000.0, 30));
        all.extend((0..3).map(|_| found(900.0, 30)));
        let graph = graph(&all, &[12]);
        let one = slowing(&graph);
        assert_eq!((&one["days"], &one["clean"], &one["now"]), (&json!(15), &json!(900.0), &Value::Null));
        assert_eq!(one["state"], "Learning what clean is, 3 of 7 days");
        let after = &one["points"][12];
        assert_eq!((&after["cycle"], &after["worse"], &after["rolled"]), (&json!(1), &json!(0.0), &json!(170.0)));
        assert_eq!(after["total"], 1400.0);
        assert!(one["points"][11]["worse"].as_f64().unwrap() > 10.0, "it stays as it was before");
    }

    #[test]
    fn too_little_is_left_out() {
        let graph = graph(&[found(1000.0, 19), Value::Null, found(1000.0, 20)], &[]);
        assert_eq!(slowing(&graph)["days"], 1);
        assert_eq!(super::json(&[], &[])["measures"][0]["state"], "Nothing yet");
    }

    #[test]
    fn faster_flicks_alone_change_nothing() {
        // the same ball, flicked harder: another band has most of them
        let of = |slow: u64, fast: u64| json!({"bands": {"slowing": [[1, slow, 900.0], [4, fast, 2000.0]]}});
        let all: Vec<_> = (0..14).map(|i| if i < 7 { of(50, 10) } else { of(10, 50) }).collect();
        assert_eq!(slowing(&graph(&all, &[]))["now"], 0.0);
    }

    #[test]
    fn what_else_changed() {
        let mut other = found(1000.0, 30);
        (other["cpi"], other["cable"]) = (json!(600), json!(false));
        let graph = graph(&[found(1000.0, 30), Value::Null, other.clone(), other], &[]);
        let words: Vec<_> = graph["changes"].as_array().unwrap().iter().map(|one| &one["words"]).collect();
        assert_eq!(words, ["Trackball speed 500 to 600 CPI", "USB cable in the other half"]);
        assert_eq!(graph["changes"][0]["date"], "day 2");
    }
}
