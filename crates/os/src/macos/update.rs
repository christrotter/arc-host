//! The app that this program is in: which build it is, how a newer one takes its place, and how it's opened.
#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::{env, fs, process};

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

/// The app's id for macOS, as in its `Info.plist`.
const ID: &str = "local.arc-host";
/// Its folder in an update's file. The installed one can have another name.
const NAME: &str = "Arc Host.app";
/// Whether there are updates for this OS, and this can install them.
pub const HAS_UPDATES: bool = true;
/// Given to the app when it's to have only its icon, and no window yet.
pub const QUIET: &str = "--quiet";

/// The app that this program is in.
fn own_app() -> Option<PathBuf> {
    let program = env::current_exe().ok()?.canonicalize().ok()?;
    let app = program.parent()?.parent()?.parent()?;
    (app.extension()? == "app").then(|| app.into())
}

/// Whether the app is somewhere that's gone later: on the disk image that it came on, or where macOS puts one that was
/// downloaded and never moved.
pub fn is_unmoved() -> bool {
    own_app().is_some_and(|app| is_passing(&app))
}

fn is_passing(app: &Path) -> bool {
    app.starts_with("/Volumes") || app.components().any(|part| part.as_os_str() == "AppTranslocation")
}

/// Gets what's at an address, into a file if there's one to put it in. It takes no longer than this many seconds.
pub fn fetch(address: &str, most: u32, to: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut curl = Command::new("/usr/bin/curl");
    // not what's in the user's own settings for it, and nothing about them or their computer
    curl.args(["--disable", "--silent", "--show-error", "--fail", "--location", "--user-agent", "arc-host"]);
    curl.args(["--max-time", &most.to_string()]);
    if let Some(to) = to {
        curl.arg("--output").arg(to);
    }
    let done = curl.args(["--", address]).output().map_err(|why| why.to_string())?;
    if done.status.success() {
        return Ok(done.stdout);
    }
    let why = String::from_utf8_lossy(&done.stderr);
    // it begins with `curl: (6) `
    Err(why.trim().split_once(") ").map_or(why.trim(), |(_, why)| why).into())
}

/// When this app was built, and from what. Each build has another, so two of them can be told apart.
pub fn build() -> Option<String> {
    // as it was at first: later there may be a newer app in its place
    static BUILD: OnceLock<Option<String>> = OnceLock::new();
    BUILD.get_or_init(|| build_of(&own_app()?)).clone()
}

fn build_of(app: &Path) -> Option<String> {
    about(app, "ArcBuild")
}

/// What an app's `Info.plist` says.
fn about(app: &Path, key: &str) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    run(Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(plist)).ok()
}

/// What it says, or what it says went wrong.
fn run(command: &mut Command) -> Result<String, String> {
    let done = command.output().map_err(|why| why.to_string())?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if done.status.success() { Ok(text(&done.stdout)) } else { Err(text(&done.stderr)) }
}

/// Puts the app in this file, as `tools/bundle-macos.sh package` makes it, in this one's place. This one runs on until it's
/// started again. It gives the new one's build. With a version, the app has to be that one.
pub fn install(file: &Path, version: Option<&str>) -> Result<String, String> {
    replace(&own_app().ok_or("this program isn't in an app")?, file, version)
}

fn replace(installed: &Path, file: &Path, version: Option<&str>) -> Result<String, String> {
    // next to it, as only a rename on the same disk is done all at once
    let aside = installed.with_file_name(format!(".arc-host-update-{}", process::id()));
    let failed = |why: std::io::Error| format!("couldn't write next to {}: {why}", installed.display());
    fs::create_dir(&aside).map_err(failed)?;
    let done = replace_with(installed, file, version, &aside);
    // the old app is in it now, unless something went wrong and it couldn't even be put back
    if installed.join("Contents").exists() {
        _ = fs::remove_dir_all(&aside);
    }
    done
}

fn replace_with(installed: &Path, file: &Path, version: Option<&str>, aside: &Path) -> Result<String, String> {
    // the user has picked it, so this program may read it, but maybe not one that it starts
    let zip = aside.join("update.zip");
    fs::copy(file, &zip).map_err(|why| format!("couldn't read the file: {why}"))?;
    let unpacked = aside.join("new");
    let isnt_one = "it isn't an Arc Host update";
    run(Command::new("/usr/bin/ditto").args(["-x", "-k"]).args([&zip, &unpacked])).map_err(|_| isnt_one)?;
    let new = unpacked.join(NAME);
    let build = build_of(&new).ok_or(isnt_one)?;
    if version.is_some() && about(&new, "CFBundleShortVersionString").as_deref() != version {
        return Err("it isn't the version that it was said to be, so it wasn't installed".into());
    }

    // What macOS goes by to tell whether it's the same app. What the user has allowed lasts only then, and nobody else can
    // sign one like it.
    let signed = run(Command::new("/usr/bin/codesign").args(["-d", "-r-"]).arg(installed))?;
    let same = signed.lines().find_map(|line| line.trim_start_matches("# ").strip_prefix("designated => "));
    let same = same.ok_or("this app isn't signed, so an update can't be checked")?;
    let check = ["--verify", "--deep", "--strict", &format!("-R={same}")];
    run(Command::new("/usr/bin/codesign").args(check).arg(&new))
        .map_err(|_| "it's damaged, or signed by somebody else than this app, so it wasn't installed")?;
    run(Command::new(new.join("Contents/MacOS/arc")).arg("--version"))
        .map_err(|why| format!("it doesn't run on this computer: {why}"))?;

    // Only what's in the app's folder. macOS follows the folder itself wherever it's moved, and would start the service
    // from there
    let [own, new, old] = [installed.join("Contents"), new.join("Contents"), aside.join("old")];
    let failed = |why: std::io::Error| format!("couldn't replace {}: {why}", installed.display());
    fs::rename(&own, &old).map_err(failed)?;
    if let Err(why) = fs::rename(&new, &own) {
        _ = fs::rename(&old, &own);
        return Err(failed(why));
    }
    Ok(build)
}

/// Opens the app as soon as this program has ended.
pub fn open_again() -> Result<(), String> {
    let app = own_app().ok_or("this program isn't in an app")?;
    let wait = "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open \"$2\"";
    let id = process::id().to_string();
    let started = Command::new("/bin/sh").args(["-c", wait, "sh", &id]).arg(app).spawn();
    started.map(|_| ()).map_err(|why| why.to_string())
}

/// Whether the app runs, apart from this program.
fn is_open() -> bool {
    let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(ID));
    all.iter().any(|app| app.processIdentifier() != process::id() as i32)
}

/// Opens the app with only its icon, unless it's open. What macOS starts at login does this and ends. If that were the app
/// itself, turning it off for the next login would end the app at once.
pub fn open_quietly() -> Result<(), String> {
    if is_open() {
        return Ok(());
    }
    let app = own_app().ok_or("this program isn't in an app")?;
    run(Command::new("/usr/bin/open").arg("-g").arg(app).args(["--args", QUIET])).map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    /// A folder of its own, that's gone afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = env::temp_dir().join(format!("arc-update-{name}-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }

        /// An app that nobody else can have signed, and an update with it.
        fn app(&self, name: &str, build: &str) -> (PathBuf, PathBuf) {
            let app = self.0.join(name).join(NAME);
            fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            fs::copy("/usr/bin/true", app.join("Contents/MacOS/arc")).unwrap();
            let plist = format!(
                "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>arc</string>\
                 <key>CFBundleIdentifier</key><string>test.arc</string>\
                 <key>CFBundleShortVersionString</key><string>1.2.0</string>\
                 <key>ArcBuild</key><string>{build}</string></dict></plist>"
            );
            fs::write(app.join("Contents/Info.plist"), plist).unwrap();
            run(Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(&app)).unwrap();
            let zip = self.0.join(format!("{name}.zip"));
            run(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).args([&app, &zip])).unwrap();
            (app, zip)
        }

        fn is_clean(&self, name: &str) -> bool {
            fs::read_dir(self.0.join(name)).unwrap().count() == 1
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_same_app_takes_its_place() {
        let folder = Folder::new("same");
        let (app, zip) = folder.app("one", "build 1");
        // without a certificate macOS takes only the very same files for the same app
        assert_eq!(replace(&app, &zip, None).as_deref(), Ok("build 1"));
        assert_eq!(replace(&app, &zip, Some("1.2.0")).as_deref(), Ok("build 1"));
        assert!(replace(&app, &zip, Some("1.3.0")).unwrap_err().contains("isn't the version"));
        assert_eq!(build_of(&app).as_deref(), Some("build 1"));
        assert!(folder.is_clean("one"));
    }

    #[test]
    fn where_an_app_can_stay() {
        assert!(is_passing(Path::new("/Volumes/Arc Host/Arc Host.app")));
        assert!(is_passing(Path::new("/private/var/folders/x/AppTranslocation/1-2/d/Arc Host.app")));
        assert!(!is_passing(Path::new("/Applications/Arc Host.app")));
        assert!(!is_passing(Path::new("/Users/someone/Applications/Arc Host.app")));
    }

    #[test]
    fn what_is_fetched() {
        let folder = Folder::new("fetch");
        let (from, to) = (folder.0.join("from"), folder.0.join("to"));
        fs::write(&from, "text").unwrap();
        let address = format!("file://{}", from.display());
        assert_eq!(fetch(&address, 5, None).as_deref(), Ok(&b"text"[..]));
        assert_eq!(fetch(&address, 5, Some(&to)).as_deref(), Ok(&b""[..]));
        assert_eq!(fs::read(&to).unwrap(), b"text");
        let why = fetch(&format!("{address}-none"), 5, None).unwrap_err();
        assert!(!why.is_empty() && !why.starts_with("curl"), "{why}");
    }

    #[test]
    fn anything_else_changes_nothing() {
        let folder = Folder::new("else");
        let (app, _) = folder.app("one", "build 1");
        let (_, other) = folder.app("two", "build 2");
        let text = folder.0.join("text.zip");
        fs::write(&text, "not a zip").unwrap();
        for (file, why) in [(&other, "signed by somebody else"), (&text, "isn't an Arc Host update")] {
            assert!(replace(&app, file, None).unwrap_err().contains(why));
            assert_eq!(build_of(&app).as_deref(), Some("build 1"));
            assert!(folder.is_clean("one"));
        }
        assert!(replace(&app, &folder.0.join("none.zip"), None).unwrap_err().contains("couldn't read the file"));
    }

    /// `ARC_UPDATE_APP` is a copy of the signed app, and `ARC_UPDATE` a package signed by the same certificate.
    #[test]
    #[ignore = "it needs a signed app"]
    fn a_signed_update() {
        let [app, zip] = ["ARC_UPDATE_APP", "ARC_UPDATE"].map(|name| PathBuf::from(env::var(name).unwrap()));
        let before = build_of(&app);
        let folder = fs::metadata(&app).unwrap().ino();
        let build = replace(&app, &zip, None).unwrap();
        assert_ne!(before.as_ref(), Some(&build));
        assert_eq!(build_of(&app), Some(build));
        assert_eq!(fs::metadata(&app).unwrap().ino(), folder, "it's the same folder for macOS");
    }
}
