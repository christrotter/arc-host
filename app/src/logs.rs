//! The service's logs. They're read from their folder, so they're there also when the service doesn't run.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::json;

use crate::service;

/// The end of a file, if it's longer than that. One that's full has 5 MB.
const MOST: u64 = 8_000_000;

/// Where they are, as the service has said.
static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Listed {
    name: String,
    size: u64,
    /// when something was last written to it, in seconds since 1970
    changed: u64,
}

/// What's in a file from one place to another. It only has whole lines.
#[derive(Debug, PartialEq, Serialize)]
pub struct Part {
    text: String,
    from: u64,
    to: u64,
}

fn folder() -> PathBuf {
    let mut folder = FOLDER.lock().unwrap_or_else(PoisonError::into_inner);
    if folder.is_none() {
        let said = service::ask(json!({"do": "status"})).ok();
        *folder = said.and_then(|status| status["logs"].as_str().map(PathBuf::from));
    }
    folder.clone().unwrap_or_else(|| os::folders().logs)
}

pub fn list() -> Vec<Listed> {
    let listed = |entry: fs::DirEntry| {
        let (name, about) = (entry.file_name().into_string().ok()?, entry.metadata().ok()?);
        let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
        (about.is_file() && !name.starts_with('.')).then_some(Listed { name, size: about.len(), changed })
    };
    fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(listed).collect()
}

/// What has been written to a file since `from`. If it has started again since, that's all of it.
pub fn read(name: &str, from: u64) -> io::Result<Part> {
    if name.contains('/') || name.starts_with('.') {
        return Err(io::Error::other(format!("{name} isn't a log")));
    }
    part(File::open(folder().join(name))?, from, MOST)
}

fn part(mut file: File, from: u64, most: u64) -> io::Result<Part> {
    let size = file.metadata()?.len();
    let from = if from > size { 0 } else { from };
    // one more, to see whether a line starts there
    let start = if size - from > most { size - most - 1 } else { from };
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(size - start).read_to_end(&mut bytes)?;
    let is_end = |byte: &u8| *byte == b'\n';
    let skipped = if start == from { 0 } else { bytes.iter().position(is_end).map_or(bytes.len(), |at| at + 1) };
    // the last line may still be on its way
    let end = bytes.iter().rposition(is_end).map_or(skipped, |at| (at + 1).max(skipped));
    let text = String::from_utf8_lossy(&bytes[skipped..end]).into_owned();
    Ok(Part { text, from: start + skipped as u64, to: start + end as u64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_lines() {
        let path = std::env::temp_dir().join(format!("arc-host-part-{}", std::process::id()));
        let read = |from, most| {
            let Part { text, from, to } = part(File::open(&path).unwrap(), from, most).unwrap();
            (text, from, to)
        };
        fs::write(&path, "one\ntwo\nthr").unwrap();
        assert_eq!(read(0, 100), ("one\ntwo\n".into(), 0, 8));
        assert_eq!(read(8, 100), ("".into(), 8, 8));
        fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert_eq!(read(8, 100), ("three\n".into(), 8, 14));
        // the end of a long one, whether a line starts there or not
        assert_eq!(read(0, 10), ("two\nthree\n".into(), 4, 14));
        assert_eq!(read(0, 9), ("three\n".into(), 8, 14));
        assert_eq!(read(0, 2), ("".into(), 14, 14));
        // it's another file by now
        fs::write(&path, "four\n").unwrap();
        assert_eq!(read(14, 100), ("four\n".into(), 0, 5));
        fs::remove_file(path).unwrap();
        assert!(super::read("../service.jsonl", 0).is_err() && super::read(".hidden", 0).is_err());
    }
}
