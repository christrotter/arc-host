//! The apps on this computer, for the app to show and pick from. None of it needs a permission.
#![allow(unsafe_code)]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;

use objc2::AllocAnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext,
    NSImage, NSRunningApplication, NSWorkspace,
};
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSFileManager, NSNumber, NSPoint, NSRect, NSSize, NSString};

use crate::Known;

/// How wide and high a picture is, in pixels. It's shown at most half as big.
const SIDE: isize = 64;

/// What `CGWindowListCopyWindowInfo` is asked for: the windows on the screens without the desktop, those in front first.
const ON_SCREEN: u32 = 1 << 0;
const NO_DESKTOP: u32 = 1 << 4;

type Info = NSDictionary<NSString, AnyObject>;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative_to: u32) -> *mut NSArray<Info>;
}

fn picture(image: &NSImage) -> Option<Vec<u8>> {
    let size = NSSize::new(SIDE as f64, SIDE as f64);
    autoreleasepool(|_| {
        // SAFETY: it makes its own bytes when it's given none, and the numbers fit each other
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), null_mut(), SIDE, SIDE, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
            )
        }?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        image.drawInRect(NSRect::new(NSPoint::ZERO, size));
        NSGraphicsContext::restoreGraphicsState_class();
        // SAFETY: there's nothing in the properties that could be of the wrong kind
        let png =
            unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
        Some(png.to_vec())
    })
}

fn known(app: &NSRunningApplication) -> Option<Known> {
    Some(Known {
        bundle_id: app.bundleIdentifier()?.to_string(),
        name: app.localizedName()?.to_string(),
        picture: app.icon().and_then(|icon| picture(&icon)),
    })
}

fn running() -> impl Iterator<Item = Retained<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().runningApplications().into_iter()
}

/// The apps that run and have windows, or could have.
pub fn running_apps() -> Vec<Known> {
    running()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter_map(|app| known(&app))
        .collect()
}

/// Where apps are, and the folders in there that have some too.
fn places() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(|home| Path::new(&home).join("Applications"));
    let all = ["/Applications", "/System/Applications", "/System/Cryptexes/App/System/Applications"];
    let tops = all.iter().map(PathBuf::from).chain(home);
    tops.chain([PathBuf::from("/System/Library/CoreServices/Finder.app")]).collect()
}

/// The apps in a folder, and in the folders in that one: some come in one of their own.
fn apps_in(folder: &Path, deeper: usize, all: &mut Vec<PathBuf>) {
    if folder.extension().is_some_and(|kind| kind == "app") {
        return all.push(folder.into());
    }
    let Some(within) = std::fs::read_dir(folder).ok().filter(|_| deeper > 0) else { return };
    for one in within.flatten().map(|one| one.path()).filter(|one| one.is_dir()) {
        apps_in(&one, deeper - 1, all);
    }
}

/// Every app in the places where they're installed, by name. One that never has a window isn't there.
pub fn installed_apps() -> Vec<Known> {
    let mut files = Vec::new();
    places().iter().for_each(|place| apps_in(place, 3, &mut files));
    let mut all = BTreeMap::new();
    for file in files {
        let found = autoreleasepool(|_| {
            let path = NSString::from_str(file.to_str()?);
            let bundle = NSBundle::bundleWithPath(&path)?;
            let says = |name: &str| bundle.objectForInfoDictionaryKey(&NSString::from_str(name));
            // it's there as a number, a yes or a text, and only for those that have none
            if says("LSBackgroundOnly").is_some() {
                return None;
            }
            let name = NSFileManager::defaultManager().displayNameAtPath(&path).to_string();
            Some(Known {
                bundle_id: bundle.bundleIdentifier()?.to_string(),
                name: name.strip_suffix(".app").unwrap_or(&name).into(),
                picture: picture(&NSWorkspace::sharedWorkspace().iconForFile(&path)),
            })
        });
        if let Some(app) = found {
            // the same one can be there twice, and the first place counts
            all.entry(app.bundle_id.clone()).or_insert(app);
        }
    }
    let mut all: Vec<_> = all.into_values().collect();
    all.sort_by_key(|app| app.name.to_lowercase());
    all
}

/// An app that's on this computer, whether it runs or not.
pub fn app_with_id(bundle_id: &str) -> Option<Known> {
    let id = NSString::from_str(bundle_id);
    let runs = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).into_iter().next();
    runs.and_then(|app| known(&app)).or_else(|| {
        let workspace = NSWorkspace::sharedWorkspace();
        let path = workspace.URLForApplicationWithBundleIdentifier(&id)?.path()?;
        let file = path.to_string();
        let name = file.trim_end_matches('/').rsplit('/').next()?;
        Some(Known {
            bundle_id: bundle_id.into(),
            name: name.strip_suffix(".app").unwrap_or(name).into(),
            picture: picture(&workspace.iconForFile(&path)),
        })
    })
}

/// An app that runs, by what it's called.
pub fn app_with_name(name: &str) -> Option<Known> {
    running().find(|app| app.localizedName().is_some_and(|own| own.to_string() == name)).and_then(|app| known(&app))
}

/// Whose window is in front at a point, counted from the top left of the first screen. This program's own don't count.
pub fn app_at(x: f64, y: f64) -> Option<Known> {
    // SAFETY: it only takes the numbers, and the list is the caller's to release
    let windows = unsafe { Retained::from_raw(CGWindowListCopyWindowInfo(ON_SCREEN | NO_DESKTOP, 0)) }?;
    let number = |of: &Info, name: &str| {
        let number = of.objectForKey(&NSString::from_str(name))?.downcast::<NSNumber>().ok()?;
        Some(number.as_f64())
    };
    let is_there = |window: &Info| {
        let bounds = window.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
        // SAFETY: that's what the window server has there
        let bounds = unsafe { Retained::cast_unchecked::<Info>(bounds) };
        let [left, top, width, height] = ["X", "Y", "Width", "Height"].map(|name| number(&bounds, name));
        Some((left?..left? + width?).contains(&x) && (top?..top? + height?).contains(&y))
    };
    let owner = windows.into_iter().find_map(|window| {
        let owner = number(&window, "kCGWindowOwnerPID")? as i32;
        // the Dock, the menu bar and the like are on other levels
        let is_plain = number(&window, "kCGWindowLayer") == Some(0.0) && owner != std::process::id() as i32;
        (is_plain && is_there(&window) == Some(true)).then_some(owner)
    })?;
    known(&*NSRunningApplication::runningApplicationWithProcessIdentifier(owner)?)
}

/// Shows an address in the browser that the user has chosen in the OS.
pub fn open_address(address: &str) -> Result<(), String> {
    if !["https://", "http://"].iter().any(|kind| address.starts_with(kind)) {
        return Err(format!("{address} isn't an address on the web"));
    }
    open(&[address])
}

/// Shows where a file or a folder is, in the Finder.
pub fn reveal(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{} could be anywhere", path.display()));
    }
    open(&[OsStr::new("-R"), path.as_os_str()])
}

/// As the command of that name does.
pub fn open(what: &[impl AsRef<OsStr>]) -> Result<(), String> {
    let opened = Command::new("/usr/bin/open").args(what).output().map_err(|why| why.to_string())?;
    if opened.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&opened.stderr).trim().into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_has_a_name_and_a_picture() {
        // it's on every Mac, and runs whenever somebody's logged in
        let finder = app_with_id("com.apple.finder").unwrap();
        assert_eq!(finder.name, "Finder");
        assert!(finder.picture.unwrap().starts_with(b"\x89PNG"));
        let not_running = app_with_id("com.apple.Chess").unwrap();
        assert_eq!((not_running.name.as_str(), not_running.picture.is_some()), ("Chess", true));
        assert_eq!(app_with_id("com.example.nothing"), None);
        assert_eq!(app_with_name("no app is called this"), None);
    }

    #[test]
    fn every_installed_app_is_there_once() {
        let all = installed_apps();
        let ids: std::collections::BTreeSet<_> = all.iter().map(|app| &app.bundle_id).collect();
        assert_eq!(ids.len(), all.len());
        let name = |id: &str| all.iter().find(|app| app.bundle_id == id).map(|app| app.name.as_str());
        assert_eq!(name("com.apple.finder"), Some("Finder"));
        assert_eq!(name("com.apple.Chess"), Some("Chess"));
        assert!(name("com.apple.Terminal").is_some(), "it's in a folder of its own");
        assert!(all.iter().all(|app| app.picture.is_some()));
    }

    #[test]
    fn only_the_web_is_opened() {
        for other in ["file:///etc/hosts", "", "-a Calculator", "javascript:alert(1)"] {
            assert!(open_address(other).is_err(), "{other}");
        }
    }

    #[test]
    fn only_a_place_is_revealed() {
        for other in ["-a Calculator", "", "https://example.com", "/there/is/no/such/folder"] {
            assert!(reveal(Path::new(other)).is_err(), "{other}");
        }
    }
}
