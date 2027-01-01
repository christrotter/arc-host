//! What the service answers, written for a person.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// A value without the quotes of JSON.
pub fn text(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), String::from)
}

pub fn allowed(answer: &Value) -> String {
    match or(answer, "") {
        "yes" => "it's allowed",
        "not running" => "open the browser first, as the OS only asks about an app that runs",
        _ => "it isn't allowed: only you can do that, in the window that the OS shows now or in its privacy settings",
    }
    .into()
}

fn or<'a>(value: &'a Value, other: &'a str) -> &'a str {
    value.as_str().unwrap_or(other)
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// Lines with their first columns under each other.
fn table(lines: Vec<Vec<String>>) -> String {
    let width = |column: usize| lines.iter().filter_map(|line| line.get(column)).map(|cell| cell.chars().count()).max();
    let line = |line: &Vec<String>| {
        let cells = line.iter().enumerate().map(|(column, cell)| {
            let width = if column + 1 == line.len() { 0 } else { width(column).unwrap_or(0) };
            format!("{cell:width$}")
        });
        cells.collect::<Vec<_>>().join("  ")
    };
    lines.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Where in a setup something is.
fn place(at: &Value) -> String {
    let named = |kind: &str| at[kind].as_str().map(|name| format!("{kind} {name}"));
    let of_layer = ["layer", "part", "field", "file"].iter().filter_map(|kind| at[kind].as_str());
    let of_others = ["keycode", "animation", "keyboard"].into_iter().find_map(named);
    let template = || (at["template"] == true).then(|| "template".into());
    of_others.or_else(template).unwrap_or_else(|| of_layer.collect::<Vec<_>>().join(" "))
}

pub fn error(why: &Value) -> String {
    let refused = list(&why["refused"]).map(|one| match one.get("now") {
        Some(now) => format!("  {}: it's {} there now", place(&one["at"]), text(now)),
        None => format!("  {}: {}", place(&one["at"]), text(&one["why"])),
    });
    [text(&why["error"])].into_iter().chain(refused).collect::<Vec<_>>().join("\n")
}

fn problems(answer: &Value) -> Vec<String> {
    list(&answer["problems"]).map(|one| format!("  {}: {}", place(&one["at"]), text(&one["why"]))).collect()
}

pub fn saved(answer: &Value) -> String {
    let problems = problems(answer);
    let restarts = if answer["restarts"] == true { ", and the keyboard starts again now" } else { "" };
    let but = if problems.is_empty() { "" } else { ". The boards can't use this:" };
    [vec![format!("saved{restarts}{but}")], problems].concat().join("\n")
}

pub fn checked(answer: &Value) -> String {
    let problems = problems(answer);
    let first =
        if problems.is_empty() { "it can be saved" } else { "it can be saved. The boards can't use this even now:" };
    [vec![first.into()], problems].concat().join("\n")
}

fn board(board: &Value) -> Vec<String> {
    let mut how = vec![match &board["trouble"] {
        Value::Null => or(&board["stage"], "").to_string(),
        why => format!("trouble: {}", text(why)),
    }];
    how.extend((board["isActive"] == true).then(|| "in use".into()));
    how.extend(board["appLayer"].as_str().map(|layer| format!("with {layer}")));
    let storage = &board["storage"];
    how.extend(storage["usedKb"].as_u64().map(|used| format!("{used} of {} KB used", storage["totalKb"])));
    how.extend(board["warning"].as_str().map(|warning| format!("but {warning}")));
    [or(&board["product"], ""), or(&board["version"], "?"), or(&board["serial"], "?"), &how.join(", ")]
        .map(String::from)
        .into()
}

pub fn boards(status: &Value) -> String {
    let mut lines: Vec<_> = list(&status["boards"]).map(board).collect();
    if let Some(why) = status["away"].as_str() {
        lines = vec![vec![format!("no board is used: {why}")]];
    } else if lines.is_empty() {
        lines = vec![vec!["no board is plugged in".into()]];
    }
    table(lines)
}

pub fn status(status: &Value) -> String {
    let front = &status["front"];
    let app = [&front["name"], &front["bundleId"]].into_iter().find_map(Value::as_str).unwrap_or("nothing");
    let site = front["site"].as_str().map_or(String::new(), |site| format!(", {site}"));
    let meeting = &status["meeting"];
    let in_meeting = |app: &str| format!("{app}, mic {}, camera {}", text(&meeting["mic"]), text(&meeting["camera"]));
    let wled = &status["wled"];
    let trouble = |of: &Value| of["trouble"].as_str().map_or(String::new(), |why| format!(": {why}"));
    let why = |of: &Value| of["why"].as_str().map_or(String::new(), |why| format!(": {why}"));
    let allowed = &status["allowed"];
    let mut lines = [
        ["in front", &format!("{app}{site}")],
        ["meeting", &meeting["app"].as_str().map_or("none".into(), in_meeting)],
        ["WLED", &format!("{}{}", or(&wled["address"], "none that the keyboard knows of"), why(wled))],
        ["allowed", &format!("site: {}, control: {}", text(&allowed["site"]), text(&allowed["control"]))],
    ]
    .map(|line| line.map(String::from).to_vec())
    .to_vec();
    if let Some(folder) = status["settings"]["folder"].as_str() {
        lines.push(vec!["folder".into(), format!("{folder}{}", trouble(&status["copies"]))]);
    }
    lines.push(vec!["logs".into(), text(&status["logs"])]);
    lines.push(vec!["service".into(), text(&status["version"])]);
    format!("{}\n{}", boards(status), table(lines))
}

/// How a keyboard's trackballs are, and what's recorded of them.
pub fn trackball(now: &Value) -> String {
    let metres = |mm: &Value| format!("{:.1} m", mm.as_f64().unwrap_or_default() / 1000.0);
    let ball = |ball: &Value| {
        let cleaned = match (ball["cleaned"].as_str(), ball["days"].as_i64()) {
            (Some(date), Some(days)) => format!("cleaned on {date}, {days} days ago"),
            _ => "no cleaning entered".into(),
        };
        let due = match ball["dueInDays"].as_i64() {
            None => String::new(),
            Some(days) if days > 0 => format!("due in {days} days"),
            Some(_) => "due for cleaning".into(),
        };
        vec![text(&ball["title"]), cleaned, format!("{} rolled since", metres(&ball["mm"])), due]
    };
    let day = |day: &Value| {
        let rolled = |ball: &str| format!("{ball} {}", metres(&day[ball]["mm"]));
        let count = |name: &str| format!("{name} {}", day[name]);
        vec![text(&day["date"]), rolled("right"), rolled("left"), count("clicks"), count("lost")]
    };
    let recordings = &now["recordings"];
    let size = recordings["bytes"].as_f64().unwrap_or_default() / 1_000_000.0;
    let trouble = now["trouble"].as_str().map(|why| format!("trouble: {why}"));
    let lines = [text(&now["words"]), table(list(&now["balls"]).map(ball).collect())];
    let days = table(list(&now["days"]).map(day).collect());
    let kept = format!("recordings: {} days, {size:.1} MB", recordings["days"]);
    lines.into_iter().chain(trouble).chain([days, kept]).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// How much worse the trackballs roll than when they were clean.
pub fn wear(now: &Value) -> String {
    let ball = |ball: &Value| {
        let measure = |measure: &Value| {
            let clean = match measure["clean"].as_f64() {
                Some(clean) => format!("clean {clean} {}", text(&measure["unit"])),
                None => String::new(),
            };
            let days = format!("{} day{}", measure["days"], if measure["days"] == 1 { "" } else { "s" });
            vec![format!("  {}", text(&measure["title"])), days, clean, text(&measure["state"])]
        };
        format!("{}\n{}", text(&ball["title"]), table(list(&ball["measures"]).map(measure).collect()))
    };
    list(&now["balls"]).map(ball).collect::<Vec<_>>().join("\n")
}

/// What came of asking a WLED.
pub fn wled(tested: &Value) -> String {
    let how = [&tested["words"], &tested["why"]].into_iter().filter_map(Value::as_str).filter(|one| !one.is_empty());
    format!("{}: {}", text(&tested["state"]), how.collect::<Vec<_>>().join(", but "))
}

pub fn done(_: &Value) -> String {
    "done".into()
}

pub fn settings(settings: &Value) -> String {
    let word = |value: &Value| match value {
        Value::Null => "none".into(),
        Value::Bool(is_on) => if *is_on { "on" } else { "off" }.into(),
        other => text(other),
    };
    // the app's own aren't for people to read
    let all = settings.as_object().into_iter().flatten().filter(|(_, value)| !value.is_object());
    table(all.map(|(name, value)| vec![name.clone(), word(value)]).collect())
}

pub fn backups(backups: &Value) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let ago = |time: u64| match now.saturating_sub(time) {
        seconds @ 0..120 => format!("{seconds} s ago"),
        seconds @ 120..7200 => format!("{} min ago", seconds / 60),
        seconds @ 7200..172_800 => format!("{} h ago", seconds / 3600),
        seconds => format!("{} days ago", seconds / 86_400),
    };
    let line = |backup: &Value| {
        let files = list(&backup["files"]).map(text).collect::<Vec<_>>().join(", ");
        let different = match backup["changes"].as_u64() {
            Some(0) => "as it is now".into(),
            Some(1) => "1 thing different".into(),
            Some(many) => format!("{many} things different"),
            None => "can't be read".into(),
        };
        vec![text(&backup["time"]), ago(backup["time"].as_u64().unwrap_or(0)), different, files]
    };
    let lines: Vec<_> = list(backups).map(line).collect();
    if lines.is_empty() { "none".into() } else { table(lines) }
}

pub fn service(service: &Value) -> String {
    let runs = if service["runs"] == true { "it runs" } else { "it doesn't run" };
    let at_login = match or(&service["atLogin"], "") {
        "on" => "it starts at login",
        "off" | "not at login" => "it doesn't start at login",
        "needs the user" => "it's turned off in the OS's settings for what starts at login, so turn it on there",
        _ => "this arc isn't in the app, so it can't say whether it starts at login",
    };
    format!("{runs}, and {at_login}")
}

pub fn savetest(result: &Value) -> String {
    let after = |ms: &Value| match ms.as_f64() {
        None => "never".into(),
        Some(ms) if ms < 1000.0 => format!("after {ms:.0} ms"),
        Some(ms) => format!("after {:.1} s", ms / 1000.0),
    };
    let save = |save: &Value| {
        let failed = save["failedCopies"].as_u64().filter(|failed| *failed > 0);
        let failed = failed.map_or(String::new(), |failed| format!(" (it failed {failed} times first)"));
        let line = format!(
            "{}: shown {}, its files there {}, on the other half {}{failed}, back to normal {}; at least {} scans/s",
            if save["now"].is_null() { "no colour".into() } else { text(&save["now"]) },
            after(&save["shownMs"]),
            after(&save["filesMs"]),
            after(&save["otherHalfMs"]),
            after(&save["normalMs"]),
            save["lowest"],
        );
        let why = save["why"].as_str().map(|why| format!("  not good enough: {why}"));
        [Some(line), why].into_iter().flatten().collect::<Vec<_>>().join("\n")
    };
    let normal = format!("normally {} scans/s", result["normal"]);
    let end = if result["passed"] == true { "passed" } else { "failed" };
    [normal].into_iter().chain(list(&result["saves"]).map(save)).chain([end.into()]).collect::<Vec<_>>().join("\n")
}
