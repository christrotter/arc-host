//! The user's own themes: a folder for each, in one next to the service's settings. The page reads what's in them. This only
//! gives it the files, and says whether anything has changed since it last looked.

use std::collections::BTreeMap;
use std::fs::{self, DirEntry};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{env, io};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;

/// Another folder to take them from, to try one without the user's own.
const ELSEWHERE: &str = "ARC_HOST_THEMES";

/// More than any font or picture needs. A bigger file is left out.
const MOST: u64 = 8_000_000;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    id: String,
    is_own: bool,
    /// the text of `theme.json` and `theme.css`, and any other as a `data:` address
    files: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Themes {
    /// another one as soon as a file has changed
    stamp: String,
    themes: Vec<Folder>,
}

pub fn folder() -> PathBuf {
    env::var_os(ELSEWHERE).map_or_else(|| os::folders().data.join("themes"), PathBuf::from)
}

/// Makes the folder if it isn't there yet.
pub fn make_folder() -> io::Result<PathBuf> {
    let folder = folder();
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// What's in the folder, or nothing if that's what was `seen` the last time.
pub fn read(seen: &str) -> Option<Themes> {
    read_from(&folder(), seen)
}

fn read_from(folder: &Path, seen: &str) -> Option<Themes> {
    let mut all = Vec::new();
    let mut hasher = DefaultHasher::new();
    for theme in entries(folder) {
        if !theme.path().is_dir() {
            continue;
        }
        let files: Vec<_> = entries(&theme.path()).into_iter().filter(|file| kind(&file.path()).is_some()).collect();
        theme.file_name().hash(&mut hasher);
        for file in &files {
            let about = fs::metadata(file.path()).ok();
            (file.file_name(), about.map(|about| (about.len(), about.modified().ok()))).hash(&mut hasher);
        }
        all.push((theme, files));
    }
    let stamp = format!("{:x}", hasher.finish());
    if stamp == seen {
        return None;
    }
    let themes = all.into_iter().map(|(theme, files)| Folder {
        id: theme.file_name().to_string_lossy().into_owned(),
        is_own: true,
        files: files.iter().filter_map(file).collect(),
    });
    Some(Themes { themes: themes.collect(), stamp })
}

/// By name, and without what's hidden.
fn entries(folder: &Path) -> Vec<DirEntry> {
    let is_seen = |entry: &DirEntry| !entry.file_name().to_string_lossy().starts_with('.');
    let mut all: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().filter(is_seen).collect();
    all.sort_by_key(DirEntry::file_name);
    all
}

/// What a theme can have in it. None for anything else, such as a font's licence, and for those that are text.
fn kind(path: &Path) -> Option<Option<&'static str>> {
    if matches!(path.file_name()?.to_str()?, "theme.json" | "theme.css") {
        return Some(None);
    }
    Some(Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    }))
}

fn file(entry: &DirEntry) -> Option<(String, String)> {
    let path = entry.path();
    let about = fs::metadata(&path).ok()?;
    if !about.is_file() || about.len() > MOST {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let has = match kind(&path)? {
        None => String::from_utf8_lossy(&bytes).into_owned(),
        Some(kind) => format!("data:{kind};base64,{}", STANDARD.encode(bytes)),
    };
    Some((entry.file_name().to_string_lossy().into_owned(), has))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_theme_has() {
        let folder = env::temp_dir().join(format!("arc-host-themes-{}", std::process::id()));
        assert!(read_from(&folder, "").unwrap().themes.is_empty(), "there's no folder");
        for (name, has) in [
            ("neon/theme.json", "{}"),
            ("neon/back.PNG", "pic"),
            ("neon/OFL.txt", "a licence"),
            ("neon/.DS_Store", ""),
            (".hidden/theme.json", "{}"),
            ("a file", ""),
        ] {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, has).unwrap();
        }
        let Themes { stamp, themes } = read_from(&folder, "").unwrap();
        let files = [("theme.json", "{}"), ("back.PNG", "data:image/png;base64,cGlj")];
        let files = files.map(|(name, has)| (name.to_owned(), has.to_owned())).into();
        assert_eq!(themes, [Folder { id: "neon".into(), is_own: true, files }]);
        assert!(read_from(&folder, &stamp).is_none(), "nothing has changed");
        fs::write(folder.join("neon/theme.css"), ".button {}").unwrap();
        assert_eq!(read_from(&folder, &stamp).unwrap().themes[0].files["theme.css"], ".button {}");
        fs::remove_dir_all(folder).unwrap();
    }
}
