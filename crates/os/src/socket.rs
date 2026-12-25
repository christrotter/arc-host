//! How the app and the command line reach the service: a socket that's a file, which only this user can open. A web page
//! can't, as it could with a port on this computer.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::{fs, thread};

/// The service's socket, in its data folder.
pub const SOCKET: &str = "service.sock";

pub struct Listener(UnixListener);

/// A connection's end. A copy of it is the same connection, so one thread can read while another writes.
pub struct Connection(UnixStream);

impl Listener {
    /// Only one program can listen at a time: the caller has made sure that no other one does.
    pub fn at(path: &Path) -> io::Result<Listener> {
        let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        // one that's left over from a service that didn't end well
        match fs::remove_file(path) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
            _ => {}
        }
        // nobody can connect to it before it's this user's only
        let new = path.with_added_extension("new");
        _ = fs::remove_file(&new);
        let listener = UnixListener::bind(&new)?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o600))?;
        fs::rename(&new, path)?;
        Ok(Listener(listener))
    }

    pub fn accept(&self) -> io::Result<Connection> {
        loop {
            match self.0.accept() {
                Ok((stream, _)) => return Ok(Connection(stream)),
                Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
                // too many files are open just now, for one
                Err(why) if why.kind() != io::ErrorKind::InvalidInput => {
                    thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(why) => return Err(why),
            }
        }
    }
}

impl Connection {
    pub fn to(path: &Path) -> io::Result<Connection> {
        UnixStream::connect(path).map(Connection)
    }

    pub fn try_clone(&self) -> io::Result<Connection> {
        self.0.try_clone().map(Connection)
    }

    /// Ends it for both sides, and for whoever is reading from a copy of it.
    pub fn close(&self) {
        _ = self.0.shutdown(Shutdown::Both);
    }
}

impl Read for Connection {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}

impl Write for Connection {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.0.write(from)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    #[test]
    fn only_this_user_can_connect() {
        let folder = std::env::temp_dir().join(format!("arc-host-socket-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let path = folder.join("service.sock");
        // one that's left over is replaced
        for _ in 0..2 {
            let listener = Listener::at(&path).unwrap();
            assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
            assert_eq!(fs::metadata(&folder).unwrap().mode() & 0o777, 0o700);
            let mut client = Connection::to(&path).unwrap();
            client.write_all(b"hello").unwrap();
            let mut server = listener.accept().unwrap();
            let mut heard = [0; 5];
            server.read_exact(&mut heard).unwrap();
            assert_eq!(&heard, b"hello");
            client.close();
            assert_eq!(server.read(&mut heard).unwrap(), 0);
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
