//! Running a script as the user would in a terminal. The firmware's are for bash, and Git for Windows has one.

use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::NO_WINDOW;

fn on_path(file: &str) -> Option<PathBuf> {
    let folders = std::env::var_os("PATH")?;
    std::env::split_paths(&folders).map(|folder| folder.join(file)).find(|path| path.is_file())
}

/// Has scripts find Python by the name that it has on the other OSes.
const PYTHON: &str = "python3 -V >/dev/null 2>&1 || { python3() { python \"$@\"; }; export -f python3; };";

/// Git's own bash. The one in Windows's folder is Linux's, which has other paths.
fn bash() -> Option<PathBuf> {
    let beside_git = on_path("git.exe").and_then(|git| Some(git.parent()?.parent()?.to_path_buf()));
    let usual = std::env::var_os("ProgramFiles").map(|folder| PathBuf::from(folder).join("Git"));
    [beside_git, usual].into_iter().flatten().map(|git| git.join("bin\\bash.exe")).find(|path| path.is_file())
}

/// A line for bash, in this folder. The shell reads the user's profile, for where their programs are. What it says, its
/// errors too, comes in one pipe.
pub fn in_shell(line: &str, folder: &Path) -> io::Result<Command> {
    let not_found = |why: String| io::Error::new(io::ErrorKind::NotFound, why);
    if !folder.is_dir() {
        return Err(not_found(format!("there's no folder {}", folder.display())));
    }
    let bash = bash().ok_or_else(|| not_found("it needs Git for Windows, which has the shell for it".into()))?;
    let mut command = Command::new(bash);
    command.args(["-l", "-c"]).arg(format!("export PATH=\"$HOME/.local/bin:$PATH\"; exec 2>&1; {PYTHON} {line}"));
    // or the profile goes to the home folder
    command.env("CHERE_INVOKING", "1").current_dir(folder).creation_flags(NO_WINDOW);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    Ok(command)
}

/// Where a program is that the user has installed.
pub fn installed(name: &str) -> Option<PathBuf> {
    on_path(&format!("{name}.exe"))
}

/// Python 3, ready for its arguments. There's no `python3` in what python.org has for Windows, and the one that Windows
/// comes with only opens the store.
pub fn python() -> Command {
    let mut command = Command::new(on_path("python.exe").unwrap_or_else(|| "py.exe".into()));
    // files are in UTF-8, as on the other OSes
    command.args(["-X", "utf8"]).creation_flags(NO_WINDOW);
    command
}

/// Ends a process and all that it has started.
pub fn end_group(leader: u32) {
    if leader > 4 {
        let mut command = Command::new("taskkill.exe");
        command.args(["/T", "/F", "/PID", &leader.to_string()]).creation_flags(NO_WINDOW);
        _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_line_runs_in_its_folder_and_can_be_ended() {
        let folder = std::env::temp_dir().join(format!("arc-shell-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("here.txt"), "").unwrap();
        if bash().is_none() {
            return;
        }
        let mut child = in_shell("ls; echo wrong >&2; sleep 60", &folder).unwrap().spawn().unwrap();
        let (mut out, mut said, began) = (child.stdout.take().unwrap(), vec![], Instant::now());
        while !said.ends_with(b"wrong\n") {
            let mut byte = [0];
            out.read_exact(&mut byte).unwrap();
            said.push(byte[0]);
        }
        assert!(String::from_utf8(said).unwrap().contains("here.txt"));
        end_group(child.id());
        assert!(!child.wait().unwrap().success());
        assert!(began.elapsed().as_secs() < 50);
        assert!(in_shell("pwd", &folder.join("no such folder")).is_err());
        _ = std::fs::remove_dir_all(folder);
    }
}
