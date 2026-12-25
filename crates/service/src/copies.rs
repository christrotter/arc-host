//! A copy of each keyboard's setup in a folder that the user picked, for a git history. It goes one way: nothing's read
//! from there unless the user restores it.

use std::fs;
use std::path::Path;
use std::sync::mpsc::Receiver;

use engine::{Texts, write_whole};

use crate::Parts;
use crate::hub::Heard;

pub const LAYERS: &str = "layers.json";
pub const APPS: &str = "profiles.json";

/// On a thread of its own: at the first file in Documents, for one, macOS asks the user and this waits for the answer.
pub fn run(parts: &Parts, boards: Receiver<String>) {
    for board in boards {
        let (Some(folder), Some(loaded)) = (parts.settings.folder(), parts.engine.setup(&board)) else { continue };
        let result = copy(&folder, &board, &loaded.texts);
        parts.hub.tell(Heard::Copies(result.err()));
    }
}

fn copy(folder: &Path, board: &str, Texts { layers, apps }: &Texts) -> Result<(), String> {
    // on a drive that isn't there, for one
    if !folder.is_dir() {
        return Err(format!("the folder for copies isn't there: {}", folder.display()));
    }
    for (name, text) in [(LAYERS, layers), (APPS, apps)] {
        let path = folder.join(board).join(name);
        if !text.is_empty() && fs::read(&path).ok().as_ref() != Some(text) {
            write_whole(&path, text).map_err(|why| format!("couldn't write {}: {why}", path.display()))?;
        }
    }
    Ok(())
}
