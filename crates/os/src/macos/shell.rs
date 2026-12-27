//! Running a script as the user would in a terminal.
#![allow(unsafe_code)]

use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A line for the user's shell, in this folder. The shell reads their profile, for where their programs are. What it says,
/// its errors too, comes in one pipe. It leads a group, so that all of it can be ended.
pub fn in_shell(line: &str, folder: &Path) -> io::Result<Command> {
    if !folder.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("there's no folder {}", folder.display())));
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let mut command = Command::new(shell);
    command.args(["-l", "-c"]).arg(format!("export PATH=\"$HOME/.local/bin:$PATH\"; exec 2>&1; {line}"));
    command.current_dir(folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
    Ok(command)
}

/// Where a program is that the user has installed, with Homebrew. The service's own `PATH` doesn't have those.
pub fn installed(name: &str) -> Option<PathBuf> {
    ["/opt/homebrew/bin", "/usr/local/bin"]
        .map(|folder| Path::new(folder).join(name))
        .into_iter()
        .find(|path| path.is_file())
}

/// Python 3, ready for its arguments.
pub fn python() -> Command {
    Command::new("python3")
}

/// Ends the group that this process leads.
pub fn end_group(leader: u32) {
    if let Ok(leader) = i32::try_from(leader).map_err(|_| ()).and_then(|id| if id > 1 { Ok(id) } else { Err(()) }) {
        // SAFETY: it only sends a signal, to a group that we've made
        unsafe { libc::killpg(leader, libc::SIGTERM) };
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_line_runs_in_its_folder_and_can_be_ended() {
        let folder = std::env::temp_dir().canonicalize().unwrap();
        let mut child = in_shell("pwd; echo wrong >&2; sleep 60", &folder).unwrap().spawn().unwrap();
        let (mut out, mut said, began) = (child.stdout.take().unwrap(), vec![], Instant::now());
        while !said.ends_with(b"wrong\n") {
            let mut byte = [0];
            out.read_exact(&mut byte).unwrap();
            said.push(byte[0]);
        }
        assert!(String::from_utf8(said).unwrap().contains(folder.to_str().unwrap()));
        end_group(child.id());
        assert!(!child.wait().unwrap().success());
        assert!(began.elapsed().as_secs() < 50);
        assert!(in_shell("pwd", &folder.join("no such folder")).is_err());
    }
}
