//! Building firmware, on a computer that has its folder: its own `build.sh` does it. And making the layers of a keyboard
//! what the next build starts a new keyboard with: a new version of the template in there.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;

use engine::{Level, Tag};
use serde_json::{Value, json};
use wire::ident::Product;

use crate::firmware::{PEDALS, version};
use crate::worker::lock;
use crate::{Parts, as_json};

type Result<T> = std::result::Result<T, String>;

/// How many of its lines the app gets. All of them are in the log.
const LINES: usize = 200;

/// A build that runs, or the last one.
#[derive(Clone, Debug, Default)]
pub struct Building {
    product: Option<Product>,
    lines: Vec<String>,
    /// how it ended. `None` while it runs
    ended: Option<Result<()>>,
    /// what was built
    version: Option<String>,
    /// its process, which leads a group of its own
    process: Option<u32>,
    /// by the user, or with the service
    is_stopped: bool,
}

/// Puts the layers, keycodes and animations of a keyboard's `layers.json` in the template, with the next version. Python's
/// JSON keeps the order of things, which the firmware goes by.
const NEW_VERSION: &str = r#"
import json, sys
path, version = sys.argv[1:]
board, template = json.load(sys.stdin), json.load(open(path))
if board.get("template", {}).get("id", template["id"]) != template["id"]:
    sys.exit("the keyboard's layers were made from another template")
for part in ("layers", "keycodes", "animations"):
    if part in board:
        template[part] = board[part]
    else:
        template.pop(part, None)
template["version"] = version
json.dump(template, open(path, "w"))
"#;

impl Building {
    pub fn json(&self) -> Value {
        let (is_running, trouble) = match &self.ended {
            None => (self.product.is_some(), None),
            Some(ended) => (false, ended.as_ref().err()),
        };
        json!({
            "product": self.product.map(as_json::product),
            "isRunning": is_running,
            "trouble": trouble,
            "version": self.version,
            "lines": self.lines,
        })
    }
}

/// How bad it is, by what `build.sh`, QMK and the compiler put on such a line.
fn level_of(line: &str) -> Level {
    let is = |starts: &[&str], has: &str, end: &str| {
        starts.iter().any(|start| line.starts_with(start)) || line.contains(has) || line.trim_end().ends_with(end)
    };
    if is(&["ERROR", "FAIL", "☒"], " error: ", "[ERRORS]") {
        Level::Error
    } else if is(&["WARN", "⚠"], " warning: ", "[WARNINGS]") {
        Level::Warning
    } else {
        Level::Info
    }
}

/// The only template's `template.json`.
fn template(folder: &Path) -> Result<PathBuf> {
    let all =
        fs::read_dir(folder.join("board-templates")).map_err(|why| format!("couldn't read the templates: {why}"))?;
    let mut all = all.flatten().map(|entry| entry.path().join("template.json")).filter(|path| path.is_file());
    match (all.next(), all.next()) {
        (Some(one), None) => Ok(one),
        (None, _) => Err("there's no template in the firmware folder".into()),
        _ => Err("there's more than one template in the firmware folder".into()),
    }
}

fn read_version(path: &Path) -> Result<[u8; 3]> {
    let text = fs::read(path).map_err(|why| format!("couldn't read the template: {why}"))?;
    let all: Value = serde_json::from_slice(&text).map_err(|why| format!("the template can't be read: {why}"))?;
    all["version"].as_str().and_then(flash::read_version).ok_or_else(|| "the template has no version".into())
}

/// Runs something to its end, with this as its input. If it fails, what it said is why.
fn finish(command: &mut Command, input: &[u8]) -> Result<()> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("couldn't start it: {why}"))?;
    // one that doesn't read it says why by itself
    _ = child.stdin.take().expect("it's piped").write_all(input);
    let out = child.wait_with_output().map_err(|why| why.to_string())?;
    let said = String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("ERROR: ").to_string();
    if out.status.success() { Ok(()) } else { Err(said) }
}

impl Parts {
    pub fn firmware_folder(&self) -> Result<PathBuf> {
        self.settings.firmware().ok_or_else(|| "no firmware folder is set".into())
    }

    /// Begins to build the keyboard's firmware or the pedals'.
    pub fn build(self: &Arc<Parts>, product: Product) -> Result<()> {
        let folder = self.firmware_folder()?;
        let folder = if product == Product::Pedals { folder.with_file_name(PEDALS) } else { folder };
        {
            let mut building = lock(&self.building);
            if building.json()["isRunning"] == true {
                return Err("something is being built already".into());
            }
            *building = Building { product: Some(product), ..Building::default() };
        }
        let started = os::in_shell("./build.sh build", &folder).and_then(|mut command| command.spawn());
        let mut child = match started {
            Ok(child) => child,
            Err(why) => {
                let why = format!("couldn't start build.sh: {why}");
                self.build_ended(Err(why.clone()));
                return Err(why);
            }
        };
        lock(&self.building).process = Some(child.id());
        let text = format!("building in {}", folder.display());
        self.log.write(Level::Info, &[Tag::Build], None, &text, &[]);
        self.log.build(Level::Info, &text);
        self.tell_building();
        let parts = self.clone();
        thread::spawn(move || {
            let out = child.stdout.take().expect("it's piped");
            for line in BufReader::new(out).split(b'\n').map_while(std::result::Result::ok) {
                let line = without_colours(&String::from_utf8_lossy(&line));
                parts.log.build(level_of(&line), &line);
                let mut building = lock(&parts.building);
                building.lines.push(line.clone());
                let too_many = building.lines.len().saturating_sub(LINES);
                building.lines.drain(..too_many);
                drop(building);
                parts.tell("buildLine", json!({"line": line}));
            }
            let ended = match child.wait() {
                Ok(status) if status.success() => Ok(()),
                Ok(_) => {
                    let building = lock(&parts.building);
                    let said = building.lines.iter().rev().find_map(|line| line.strip_prefix("ERROR: "));
                    Err(said.unwrap_or("build.sh failed").to_string())
                }
                Err(why) => Err(why.to_string()),
            };
            parts.build_ended(ended);
        });
        Ok(())
    }

    fn build_ended(&self, ended: Result<()>) {
        let (level, text) = match &ended {
            Ok(()) => (Level::Info, "built".into()),
            Err(_) if lock(&self.building).is_stopped => (Level::Info, "the build was stopped".into()),
            Err(why) => (Level::Error, format!("nothing was built: {why}")),
        };
        self.log.write(level, &[Tag::Build], None, &text, &[]);
        self.log.build(level, &text);
        let product = lock(&self.building).product;
        let version = product.filter(|_| ended.is_ok()).and_then(|product| self.newest_built(product));
        {
            let mut building = lock(&self.building);
            (building.version, building.ended, building.process) = (version, Some(ended), None);
        }
        self.tell_building();
    }

    pub fn stop_building(&self) {
        let mut building = lock(&self.building);
        if let Some(process) = building.process {
            building.is_stopped = true;
            os::end_group(process);
        }
    }

    fn tell_building(&self) {
        let building = lock(&self.building).json();
        self.tell("building", json!({"building": building}));
    }

    /// The template's version, for the app.
    pub fn template(&self) -> Result<Value> {
        let now = read_version(&template(&self.firmware_folder()?)?)?;
        let next = ["patch", "minor", "major"].map(|kind| json!({"kind": kind, "version": version(next(now, kind))}));
        Ok(json!({"version": version(now), "next": next}))
    }

    /// Makes what a keyboard has the template's next version, with a line for its list of changes. If the firmware's own
    /// check is against it, the template stays as it is.
    pub fn release_template(&self, board: &str, kind: &str, note: &str) -> Result<Value> {
        let note = note.trim();
        if note.is_empty() {
            return Err("say what has changed".into());
        }
        if !["patch", "minor", "major"].contains(&kind) {
            return Err(format!("there's no {kind} version"));
        }
        let setup = self.engine.setup(board).ok_or("the keyboard isn't plugged in, or not read yet")?;
        let folder = self.firmware_folder()?;
        let path = template(&folder)?;
        let new = version(next(read_version(&path)?, kind));
        let changes = path.with_file_name("CHANGELOG.md");
        let before = |path: &Path| fs::read(path).map_err(|why| format!("couldn't read {}: {why}", path.display()));
        let (old, old_changes) = (before(&path)?, before(&changes)?);

        let check = |argument: &str| {
            let found = fs::read_dir(folder.join("keymaps")).into_iter().flatten().flatten();
            let script = found.map(|entry| entry.path().join("gen-layers.py")).find(|script| script.is_file());
            let script = script.ok_or("the firmware folder has no gen-layers.py")?;
            finish(Command::new("python3").arg(script).arg(argument), b"")
        };
        let write = || {
            finish(Command::new("python3").args(["-I", "-c", NEW_VERSION]).arg(&path).arg(&new), &setup.as_template())?;
            check("--format")?;
            let is_out_of_date = |why: &String| why.lines().all(|line| line.contains("is out of date"));
            // the build brings those up to date
            check("--check").or_else(|why| if is_out_of_date(&why) { Ok(()) } else { Err(why) })?;
            let text = String::from_utf8_lossy(&old_changes);
            let time = self.computer.time();
            let entry = format!("## {new} ({}-{:02}-{:02})\n\n- {note}\n\n", time.year, time.month, time.day);
            let at = text.find("\n## ").map_or(text.len(), |at| at + 1);
            fs::write(&changes, [&text[..at], &entry, &text[at..]].concat()).map_err(|why| why.to_string())
        };
        write().map_err(|why| {
            let put_back = fs::write(&path, &old).and_then(|()| fs::write(&changes, &old_changes));
            match put_back {
                Ok(()) => format!("the template stays as it is: {why}"),
                Err(worse) => format!("{why}, and the template couldn't be put back: {worse}"),
            }
        })?;
        self.log.write(Level::Info, &[Tag::Firmware], Some(board), &format!("the template is {new} now"), &[]);
        Ok(json!({"version": new}))
    }
}

fn next([major, minor, patch]: [u8; 3], kind: &str) -> [u8; 3] {
    match kind {
        "major" => [major.saturating_add(1), 0, 0],
        "minor" => [major, minor.saturating_add(1), 0],
        _ => [major, minor, patch.saturating_add(1)],
    }
}

/// QMK writes in colour.
fn without_colours(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line.trim_end_matches('\r');
    while let Some((before, after)) = rest.split_once("\u{1b}[") {
        out += before;
        rest = after.split_once(|c: char| c.is_ascii_alphabetic()).map_or("", |(_, after)| after);
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_plain() {
        assert_eq!(without_colours("Linking [\u{1b}[32;01mOK\u{1b}[0m]\r"), "Linking [OK]");
        assert_eq!(without_colours("cut off \u{1b}[32"), "cut off ");
    }

    #[test]
    fn the_next_version() {
        let all = ["patch", "minor", "major"].map(|kind| next([1, 2, 3], kind));
        assert_eq!(all, [[1, 2, 4], [1, 3, 0], [2, 0, 0]]);
    }
}
