//! Everything about `wire` that takes a whole setup, or the old host's bytes to compare with.

mod cases;
mod changes;
mod every_field;
mod files;
mod layer_files;
mod left_out;
mod made_up;
mod old_host;
mod requests;
mod saves;

use std::path::Path;

use serde_json::Value;

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_bytes(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
}

fn bytes_of<const N: usize>(text: &str) -> [u8; N] {
    hex_bytes(text).try_into().unwrap()
}

fn hexes(all: &Value) -> Vec<String> {
    all.as_array().unwrap().iter().map(|one| one.as_str().unwrap().to_string()).collect()
}

/// Shows the first difference, not both files.
fn assert_same(folder: &Path, what: &str, ours: &str, theirs: &str) {
    if ours != theirs {
        let line = ours.lines().zip(theirs.lines()).position(|(a, b)| a != b);
        let at = line.unwrap_or_else(|| ours.lines().count().min(theirs.lines().count()));
        let show = |text: &str| text.lines().nth(at).unwrap_or("(the end)").chars().take(300).collect::<String>();
        panic!("{}: {what}, line {}:\n  ours   {}\n  theirs {}", folder.display(), at + 1, show(ours), show(theirs));
    }
}

/// Two lists as text, a line each, so that the first difference shows.
fn assert_same_lines(folder: &Path, what: &str, ours: &[String], theirs: &[String]) {
    assert_same(folder, what, &ours.join("\n"), &theirs.join("\n"));
}
