//! Code for one OS goes only in `crates/os`, which keeps Windows cheap (`plan.md`, "Windows"). The app's Tauri shell may
//! have some too, and isn't in `crates/`.

use std::fs;
use std::path::{Path, PathBuf};

const IN_CODE: [&str; 13] = [
    "target_os",
    "target_family",
    "cfg(unix",
    "cfg(windows",
    "cfg!(unix",
    "cfg!(windows",
    "std::os::",
    "libc::",
    "nix::",
    "objc2",
    "core_foundation",
    "windows::",
    "windows_sys",
];
/// A crate's dependencies on an OS's own libraries, or for one OS only.
const IN_MANIFEST: [&str; 7] = ["[target.", "libc", "nix", "objc2", "core-foundation", "core-graphics", "windows"];

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().map(|entry| entry.unwrap().path());
    entries.flat_map(|path| if path.is_dir() { files_in(&path) } else { vec![path] }).collect()
}

/// Somebody on another OS works from that page. The names are what the OS's module gives to `crates/os/src/lib.rs`.
#[test]
fn what_an_os_supplies_is_in_its_guide() {
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("cargo runs the tests");
    let root = Path::new(&here).join("../..");
    let guide = fs::read_to_string(root.join("docs/other-os.md")).unwrap();
    let code = fs::read_to_string(root.join("crates/os/src/lib.rs")).unwrap();
    let (_, list) = code.split_once("pub use this::{").expect("the module's names are in one list");
    let (list, _) = list.split_once('}').unwrap();
    let names: Vec<_> = list.split(',').map(str::trim).filter(|name| !name.is_empty()).collect();
    assert!(names.len() > 20, "{names:?}");
    let missing: Vec<_> = names.iter().filter(|name| !guide.contains(&format!("`{name}`"))).collect();
    assert!(missing.is_empty(), "docs/other-os.md doesn't have {missing:?}");
}

#[test]
fn only_the_os_crate_has_code_for_one_os() {
    // not env!, which stays the same in a copy of the repo that has what was built
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("cargo runs the tests");
    let crates = Path::new(&here).parent().unwrap();
    let mut found = Vec::new();
    let mut seen = 0;
    for folder in fs::read_dir(crates).unwrap().map(|entry| entry.unwrap().path()) {
        if !folder.is_dir() || folder.ends_with("os") {
            continue;
        }
        for file in [files_in(&folder.join("src")), vec![folder.join("Cargo.toml")]].concat() {
            seen += 1;
            let is_manifest = file.ends_with("Cargo.toml");
            for (number, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
                let line = line.trim();
                let is_found = match is_manifest {
                    true => IN_MANIFEST.iter().any(|start| line.starts_with(start)),
                    false => !line.starts_with("//") && IN_CODE.iter().any(|text| line.contains(text)),
                };
                if is_found {
                    found.push(format!("{}:{}: {line}", file.display(), number + 1));
                }
            }
        }
    }
    assert!(seen > 20, "it looked at {seen} files");
    assert!(found.is_empty(), "this belongs in crates/os:\n{}", found.join("\n"));
}
