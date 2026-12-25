//! A copy of each keyboard's setup in a folder that the user picked, for a git history. It goes one way: nothing's read
//! from there unless the user restores it.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::Receiver;

use engine::write_whole;

use crate::Parts;
use crate::hub::Heard;

/// On a thread of its own: at the first file in Documents, for one, macOS asks the user and this waits for the answer.
pub fn run(parts: &Parts, boards: Receiver<String>) {
    for board in boards {
        let (Some(folder), Some(loaded)) = (parts.settings.folder(), parts.engine.setup(&board)) else { continue };
        let result = copy(&folder.join(&board), &loaded.backup());
        parts.hub.tell(Heard::Copies(result.err()));
    }
}

fn copy(to: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    // on a drive that isn't there, for one
    if let Some(folder) = to.parent().filter(|folder| !folder.is_dir()) {
        return Err(format!("the folder for copies isn't there: {}", folder.display()));
    }
    for (name, text) in files {
        let path = to.join(name);
        if fs::read(&path).ok().as_ref() != Some(text) {
            write_whole(&path, text).map_err(|why| format!("couldn't write {}: {why}", path.display()))?;
        }
    }
    Ok(())
}
