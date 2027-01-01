//! Files that are written line after line. One that's full gets a number, which goes up as newer ones get theirs, and the
//! oldest go once there's no more room.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How big one gets. The app reads no more than 8 MB of a file.
pub const FULL: u64 = 5_000_000;

pub struct Rolled {
    path: PathBuf,
    /// the first line of each
    head: &'static str,
    full: u64,
}

impl Rolled {
    pub fn new(path: PathBuf, head: &'static str) -> Rolled {
        Rolled { path, head, full: FULL }
    }

    fn numbered(&self, number: u32) -> PathBuf {
        let kind = self.path.extension().expect("each has a kind").to_string_lossy();
        self.path.with_extension(format!("{number}.{kind}"))
    }

    /// The numbers of those that are full, the newest first.
    fn numbers(&self) -> Vec<u32> {
        let name = |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().into_owned());
        let (stem, kind) = (name(self.path.file_stem()).unwrap_or_default(), name(self.path.extension()));
        let number = |entry: fs::DirEntry| {
            let path = entry.path();
            let numbered = name(path.file_stem()).filter(|_| name(path.extension()) == kind)?;
            numbered.strip_prefix(&stem)?.strip_prefix('.')?.parse().ok()
        };
        let entries = self.path.parent().and_then(|folder| fs::read_dir(folder).ok());
        let mut numbers: Vec<_> = entries.into_iter().flatten().flatten().filter_map(number).collect();
        numbers.sort_unstable();
        numbers
    }

    /// Those that are full, the newest first.
    pub fn older(&self) -> Vec<PathBuf> {
        self.numbers().into_iter().map(|number| self.numbered(number)).collect()
    }

    /// All that there are, the newest first.
    pub fn all(&self) -> Vec<PathBuf> {
        let now = Some(self.path.clone()).filter(|path| path.is_file());
        now.into_iter().chain(self.older()).collect()
    }

    /// Takes the files of another, which are all newer than the ones here.
    pub fn take_newer(&self, other: &Rolled) -> io::Result<()> {
        let newer = other.all();
        if newer.is_empty() {
            return Ok(());
        }
        self.path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let place = |at: usize| if at == 0 { self.path.clone() } else { self.numbered(at as u32) };
        for (at, file) in self.all().into_iter().enumerate().rev() {
            fs::rename(file, place(at + newer.len()))?;
        }
        newer.into_iter().enumerate().try_for_each(|(at, file)| fs::rename(file, place(at)))
    }

    /// The most that it can still get before there's another.
    pub fn room(&self) -> u64 {
        self.full.saturating_sub(size(&self.path))
    }

    /// Whether another file was begun for it. Opens it each time, so nothing's lost if somebody moves it away.
    pub fn add(&self, line: &str) -> io::Result<bool> {
        let now = size(&self.path);
        let is_full = now > 0 && now + line.len() as u64 > self.full;
        if is_full {
            for number in self.numbers().into_iter().rev() {
                fs::rename(self.numbered(number), self.numbered(number + 1))?;
            }
            fs::rename(&self.path, self.numbered(1))?;
        }
        self.path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let mut file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        let head = if file.metadata()?.len() == 0 { self.head } else { "" };
        file.write_all(format!("{head}{line}").as_bytes())?;
        Ok(is_full)
    }
}

pub fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

/// Deletes files, the first ones first, until what's there fits in `most` with them. `all` is how much there is.
pub fn make_room(files: impl IntoIterator<Item = PathBuf>, mut all: u64, most: u64) -> io::Result<()> {
    for file in files {
        if all <= most {
            break;
        }
        all -= size(&file).min(all);
        fs::remove_file(file)?;
    }
    Ok(())
}

/// The ones that were written to the longest ago first.
pub fn oldest_first(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    let written =
        |path: &PathBuf| fs::metadata(path).and_then(|meta| meta.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    // of one kind they're given with the newest first, and can have the same time
    files.reverse();
    files.sort_by_cached_key(written);
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_file_gets_a_number_and_the_oldest_go() {
        let folder = std::env::temp_dir().join(format!("arc-host-files-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let file = Rolled { path: folder.join("some.csv"), head: "head\n", full: 16 };
        let begun: Vec<_> = ["one\n", "two\n", "three\n", "four\n", "five\n", "six\n"]
            .into_iter()
            .map(|line| file.add(line).unwrap())
            .collect();
        assert_eq!(begun, [false, false, true, false, true, false]);
        fs::write(folder.join("some.other.csv"), "").unwrap();
        fs::write(folder.join("something.1.csv"), "").unwrap();
        let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read("some.csv"), "head\nfive\nsix\n");
        assert_eq!(read("some.1.csv"), "head\nthree\nfour\n");
        assert_eq!(read("some.2.csv"), "head\none\ntwo\n");
        assert_eq!(file.all(), ["some.csv", "some.1.csv", "some.2.csv"].map(|name| folder.join(name)));
        assert_eq!(oldest_first(file.older())[0], folder.join("some.2.csv"));
        make_room(oldest_first(file.older()), 42, 30).unwrap();
        assert_eq!(file.all().len(), 2);
        make_room(oldest_first(file.older()), 29, 30).unwrap();
        assert_eq!(file.all().len(), 2, "there's room");
        fs::remove_dir_all(folder).unwrap();
    }
}
