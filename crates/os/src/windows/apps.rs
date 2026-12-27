//! The apps on this computer, for the app to show and pick from.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use ::windows::Win32::Foundation::{HWND, LPARAM, POINT};
use ::windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use ::windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, ReleaseDC,
};
use ::windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use ::windows::Win32::UI::Shell::ShellExecuteW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumChildWindows, EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW,
    GetIconInfo, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, HICON, ICONINFO,
    IsWindowVisible, PrivateExtractIconsW, SW_SHOWNORMAL, WS_EX_TOOLWINDOW, WindowFromPoint,
};
use ::windows::core::{BOOL, HSTRING, w};

use super::process::path_of;
use super::{NO_WINDOW, registry, text_of};
use crate::Known;

/// How wide and high a picture is, in pixels. It's shown at most half as big.
const SIDE: i32 = 64;

/// What Store apps' windows belong to. The app itself has a window in there.
const FRAME: &str = "ApplicationFrameHost.exe";

/// Whose window it is.
pub enum Owner {
    App(PathBuf),
    /// a Store app's, which isn't in there yet
    NotYet,
}

fn is_named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name))
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: a window that's gone has none
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// All windows, or those in one, the ones in front first.
fn windows_in(parent: Option<HWND>) -> Vec<HWND> {
    unsafe extern "system" fn add(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: it's the list below, which nobody else uses meanwhile
        unsafe { &mut *(all.0 as *mut Vec<HWND>) }.push(window);
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    let list = LPARAM(&raw mut all as isize);
    // SAFETY: the list lives until these return
    unsafe {
        match parent {
            Some(parent) => _ = EnumChildWindows(Some(parent), Some(add), list),
            None => _ = EnumWindows(Some(add), list),
        }
    }
    all
}

pub fn owner_of(window: HWND) -> Option<Owner> {
    let process = process_of(window);
    let path = path_of(process)?;
    if !is_named(&path, FRAME) {
        return Some(Owner::App(path));
    }
    let app = windows_in(Some(window)).into_iter().map(process_of).find(|inside| ![0, process].contains(inside));
    Some(app.and_then(path_of).map_or(Owner::NotYet, Owner::App))
}

/// What people call the program in a file: what the file says, or its name.
pub fn name_of(path: &Path) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    if !known.contains_key(path) {
        let stem = || path.file_stem().map(|name| name.to_string_lossy().into_owned());
        known.insert(path.into(), described(path).or_else(stem));
    }
    known[path].clone()
}

fn described(path: &Path) -> Option<String> {
    let file = HSTRING::from(path);
    // SAFETY: the buffer is as big as it's said to be, and the texts are in it, with their sizes
    unsafe {
        let mut about = vec![0u8; GetFileVersionInfoSizeW(&file, None) as usize];
        if about.is_empty() {
            return None;
        }
        GetFileVersionInfoW(&file, None, about.len() as u32, about.as_mut_ptr().cast()).ok()?;
        let find = |what: &str| {
            let (mut at, mut size) = (std::ptr::null_mut(), 0);
            let is_there = VerQueryValueW(about.as_ptr().cast(), &HSTRING::from(what), &mut at, &mut size).as_bool();
            (is_there && !at.is_null() && size > 0).then_some((at.cast::<u16>(), size as usize))
        };
        let (language, _) = find("\\VarFileInfo\\Translation").filter(|(_, size)| *size >= 4)?;
        let language = format!("{:04x}{:04x}", language.read_unaligned(), language.add(1).read_unaligned());
        let (text, size) = find(&format!("\\StringFileInfo\\{language}\\FileDescription"))?;
        let text = text_of(std::slice::from_raw_parts(text, size)).trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

/// A program's own picture, as a PNG.
fn picture(path: &Path) -> Option<Vec<u8>> {
    let mut wide = [0u16; 260];
    let text: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.get_mut(..text.len()).filter(|_| text.len() < 260)?.copy_from_slice(&text);
    let mut icons = [HICON::default()];
    // SAFETY: the path has a zero after it, and there's room for the one picture
    let found = unsafe { PrivateExtractIconsW(&wide, 0, SIDE, SIDE, Some(&mut icons), None, 0) };
    if found != 1 || icons[0].is_invalid() {
        return None;
    }
    let pixels = pixels_of(icons[0]);
    // SAFETY: it's ours, and nobody has it after this
    _ = unsafe { DestroyIcon(icons[0]) };
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, SIDE as u32, SIDE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&pixels?).ok()?;
    Some(out)
}

fn pixels_of(icon: HICON) -> Option<Vec<u8>> {
    let mut pixels = vec![0u8; (SIDE * SIDE * 4) as usize];
    // SAFETY: there's room for as many lines of that width as are asked for. What Windows gives is given back
    let lines = unsafe {
        let mut parts = ICONINFO::default();
        GetIconInfo(icon, &mut parts).ok()?;
        let mut about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                // the top line first
                biHeight: -SIDE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let screen = GetDC(None);
        let into = Some(pixels.as_mut_ptr().cast());
        let lines = GetDIBits(screen, parts.hbmColor, 0, SIDE as u32, into, &mut about, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        _ = DeleteObject(parts.hbmColor.into());
        _ = DeleteObject(parts.hbmMask.into());
        lines
    };
    if lines != SIDE {
        return None;
    }
    // an old one doesn't say how much each pixel covers
    let is_old = pixels.chunks(4).all(|pixel| pixel[3] == 0);
    for pixel in pixels.chunks_mut(4) {
        pixel.swap(0, 2);
        if is_old {
            pixel[3] = 255;
        }
    }
    Some(pixels)
}

fn known(path: &Path) -> Option<Known> {
    let exe = path.file_name()?.to_string_lossy().into_owned();
    Some(Known { bundle_id: None, exe: Some(exe), name: name_of(path)?, picture: picture(path) })
}

/// Whether the taskbar would have it.
fn is_an_apps(window: HWND) -> bool {
    let mut hidden = 0u32;
    let mut class = [0u16; 64];
    // SAFETY: they only ask, and each gets its buffer's size
    unsafe {
        _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut hidden).cast(), size_of::<u32>() as u32);
        GetClassNameW(window, &mut class);
        IsWindowVisible(window).as_bool()
            && hidden == 0
            && GetWindowTextLengthW(window) > 0
            && GetWindow(window, GW_OWNER).is_err()
            && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
            // the desktop
            && text_of(&class) != "Progman"
    }
}

/// Where the programs are that have a window, each once.
fn running() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = vec![];
    for window in windows_in(None).into_iter().filter(|window| is_an_apps(*window)) {
        if let Some(Owner::App(path)) = owner_of(window)
            && !paths.iter().any(|other| path.file_name().is_some_and(|name| is_named(other, &name.to_string_lossy())))
        {
            paths.push(path);
        }
    }
    paths
}

/// The apps that run and have windows.
pub fn running_apps() -> Vec<Known> {
    running().iter().filter_map(|path| known(path)).collect()
}

/// An app that's on this computer, by its program's file name, whether it runs or not.
pub fn app_with_id(exe: &str) -> Option<Known> {
    if exe.is_empty() || exe.contains(['\\', '/', ':']) {
        return None;
    }
    let path = running().into_iter().find(|path| is_named(path, exe)).or_else(|| {
        let key = format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}");
        let path = [registry::USER, registry::COMPUTER].into_iter().find_map(|of| registry::text(of, &key, ""))?;
        Some(PathBuf::from(path.trim_matches('"'))).filter(|path| path.is_file())
    })?;
    known(&path)
}

/// An app that runs, by what it's called.
pub fn app_with_name(name: &str) -> Option<Known> {
    running().iter().find(|path| name_of(path).as_deref() == Some(name)).and_then(|path| known(path))
}

/// Whose window is in front at a point on the screens. This program's own don't count.
pub fn app_at(x: f64, y: f64) -> Option<Known> {
    // SAFETY: they take only numbers, and a window that's gone has no program
    let window = unsafe { GetAncestor(WindowFromPoint(POINT { x: x as i32, y: y as i32 }), GA_ROOT) };
    if process_of(window) == std::process::id() {
        return None;
    }
    match owner_of(window)? {
        Owner::App(path) => known(&path),
        Owner::NotYet => None,
    }
}

/// Shows an address in the browser that the user has chosen in the OS.
pub fn open_address(address: &str) -> Result<(), String> {
    if !["https://", "http://"].iter().any(|kind| address.starts_with(kind)) {
        return Err(format!("{address} isn't an address on the web"));
    }
    open(address)
}

/// Opens an address or a page of the settings.
pub fn open(what: &str) -> Result<(), String> {
    // SAFETY: the texts live until it returns
    let done = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
    // that's how it says so
    if done.0 as usize > 32 { Ok(()) } else { Err(format!("Windows couldn't open {what}")) }
}

/// Shows where a file or a folder is, in the Explorer.
pub fn reveal(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{} could be anywhere", path.display()));
    }
    if !path.exists() {
        return Err(format!("{} isn't there", path.display()));
    }
    // it wants the quotes only around the path, and a path has none in it. How it ends says nothing
    let what = [OsStr::new("/select,\""), path.as_os_str(), OsStr::new("\"")].join(OsStr::new(""));
    Command::new("explorer.exe")
        .raw_arg(what)
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_a_name_and_a_picture() {
        let explorer = known(&PathBuf::from("C:\\Windows\\explorer.exe")).unwrap();
        assert_eq!(explorer.exe.as_deref(), Some("explorer.exe"));
        assert!(!explorer.name.is_empty());
        assert!(explorer.picture.unwrap().starts_with(b"\x89PNG"));
        assert_eq!(app_with_id("no-program-is-called-this.exe"), None);
        assert_eq!(app_with_id("..\\explorer.exe"), None);
        assert_eq!(app_with_name("no app is called this"), None);
    }

    #[test]
    fn only_the_web_is_opened() {
        for other in ["file:///C:/Windows", "", "calc.exe", "javascript:alert(1)"] {
            assert!(open_address(other).is_err(), "{other}");
        }
    }

    #[test]
    fn only_a_place_is_revealed() {
        for other in ["calc.exe", "", "https://example.com", "C:\\there\\is\\no\\such\\folder"] {
            assert!(reveal(Path::new(other)).is_err(), "{other}");
        }
    }
}
