//! The user's own themes, a folder for each, and palettes, a file for each, next to the service's settings. The page reads
//! what's in them. This only gives it the files, says whether anything has changed since it last looked, and writes a palette.

use std::collections::BTreeMap;
use std::fs::{self, DirEntry};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{env, io};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;

/// Another folder to take the themes from, to try one without the user's own. The palettes are in one next to it.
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
    /// the text of each palette's file, by its name without `.json`
    palettes: BTreeMap<String, String>,
}

pub fn folder() -> PathBuf {
    env::var_os(ELSEWHERE).map_or_else(|| os::folders().data.join("themes"), PathBuf::from)
}

fn palettes_beside(themes: &Path) -> PathBuf {
    themes.with_file_name("palettes")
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

/// Writes a palette, whole or not at all.
pub fn save_palette(id: &str, text: &str) -> Result<(), String> {
    write_palette(&palettes_beside(&folder()), id, text)
}

pub fn delete_palette(id: &str) -> Result<(), String> {
    let path = palette_at(&palettes_beside(&folder()), id)?;
    fs::remove_file(path).map_err(|why| format!("couldn't delete the palette: {why}"))
}

fn write_palette(folder: &Path, id: &str, text: &str) -> Result<(), String> {
    let path = palette_at(folder, id)?;
    // hidden, so it isn't read while it's written
    let new = folder.join(format!(".{id}.new"));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&new, text))
        .and_then(|()| fs::rename(&new, path))
        .map_err(|why| format!("couldn't save the palette: {why}"))
}

/// Only ever a file right in the folder.
fn palette_at(folder: &Path, id: &str) -> Result<PathBuf, String> {
    let is_name = !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', ':']);
    if is_name { Ok(folder.join(format!("{id}.json"))) } else { Err(format!("a palette can't be called {id:?}")) }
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
    let is_palette = |file: &DirEntry| file.path().extension().is_some_and(|kind| kind == "json");
    let palettes: Vec<_> = entries(&palettes_beside(folder)).into_iter().filter(is_palette).collect();
    for file in &palettes {
        let about = fs::metadata(file.path()).ok();
        ("palette", file.file_name(), about.map(|about| (about.len(), about.modified().ok()))).hash(&mut hasher);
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
    let palettes = palettes.iter().filter_map(|file| {
        let is_right = fs::metadata(file.path()).is_ok_and(|about| about.is_file() && about.len() <= MOST);
        let bytes = is_right.then(|| fs::read(file.path()).ok()).flatten()?;
        Some((file.path().file_stem()?.to_string_lossy().into_owned(), String::from_utf8_lossy(&bytes).into_owned()))
    });
    Some(Themes { themes: themes.collect(), palettes: palettes.collect(), stamp })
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
        let whole = env::temp_dir().join(format!("arc-host-themes-{}", std::process::id()));
        let folder = whole.join("themes");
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
        let Themes { stamp, themes, palettes } = read_from(&folder, "").unwrap();
        let files = [("theme.json", "{}"), ("back.PNG", "data:image/png;base64,cGlj")];
        let files = files.map(|(name, has)| (name.to_owned(), has.to_owned())).into();
        assert_eq!(themes, [Folder { id: "neon".into(), is_own: true, files }]);
        assert!(palettes.is_empty());
        assert!(read_from(&folder, &stamp).is_none(), "nothing has changed");
        fs::write(folder.join("neon/theme.css"), ".button {}").unwrap();
        assert_eq!(read_from(&folder, &stamp).unwrap().themes[0].files["theme.css"], ".button {}");
        let stamp = read_from(&folder, &stamp).unwrap().stamp;
        write_palette(&whole.join("palettes"), "mine", "{}").unwrap();
        assert_eq!(read_from(&folder, &stamp).unwrap().palettes, [("mine".to_owned(), "{}".to_owned())].into());
        for id in ["", "../mine", ".mine", "a/b"] {
            write_palette(&whole.join("palettes"), id, "{}").unwrap_err();
        }
        fs::remove_dir_all(whole).unwrap();
    }
}
