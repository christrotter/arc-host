//! How the app and the command line reach the service: a socket that's a file, as on the other OSes. It's in the user's
//! own folder, which Windows lets nobody else but the computer's administrators open. A web page can't reach it, as it
//! could a port. Rust's library has no such sockets on Windows yet, so this makes them, and its TCP type does the rest.
#![allow(unsafe_code)]

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::windows::io::{AsRawSocket, FromRawSocket, OwnedSocket, RawSocket};
use std::path::Path;
use std::sync::{Arc, Once};
use std::time::Duration;
use std::{fs, thread};

use ::windows::Win32::Foundation::HANDLE;
use ::windows::Win32::Networking::WinSock::{
    ADDRESS_FAMILY, AF_UNIX, INVALID_SOCKET, SOCK_STREAM, SOCKADDR, SOCKADDR_UN, SOCKET, WSA_FLAG_NO_HANDLE_INHERIT,
    WSA_FLAG_OVERLAPPED, WSACleanup, WSADATA, WSAEINTR, WSAEINVAL, WSAENOTSOCK, WSASocketW, WSAStartup, accept, bind,
    connect, listen,
};
use ::windows::Win32::System::IO::CancelIoEx;

/// How many may wait to be let in.
const WAITING: i32 = 64;

pub struct Listener(OwnedSocket);

/// A connection's end. A copy of it is the same connection, so one thread can read while another writes.
pub struct Connection(Arc<TcpStream>);

fn last() -> io::Error {
    io::Error::last_os_error()
}

fn raw(socket: &OwnedSocket) -> SOCKET {
    SOCKET(socket.as_raw_socket() as usize)
}

fn owned(socket: SOCKET) -> OwnedSocket {
    // SAFETY: it has just been made, and nobody else has it
    unsafe { OwnedSocket::from_raw_socket(socket.0 as RawSocket) }
}

fn socket() -> io::Result<OwnedSocket> {
    static STARTED: Once = Once::new();
    // SAFETY: it only fills in what it's given. It's never cleaned up, as the program uses sockets until it ends
    STARTED.call_once(|| unsafe {
        let mut about = WSADATA::default();
        if WSAStartup(0x0202, &mut about) != 0 {
            WSACleanup();
        }
    });
    // SAFETY: it takes only numbers
    let made = unsafe {
        WSASocketW(AF_UNIX as i32, SOCK_STREAM.0, 0, None, 0, WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT)
    };
    match made {
        Ok(socket) if socket != INVALID_SOCKET => Ok(owned(socket)),
        _ => Err(last()),
    }
}

fn address(path: &Path) -> io::Result<SOCKADDR_UN> {
    let path = path.to_str().ok_or(io::ErrorKind::InvalidInput)?.as_bytes();
    let mut address = SOCKADDR_UN { sun_family: ADDRESS_FAMILY(AF_UNIX), ..Default::default() };
    // there has to be a zero after it
    if path.is_empty() || path.contains(&0) || path.len() >= address.sun_path.len() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "the socket's path is too long"));
    }
    for (to, from) in address.sun_path.iter_mut().zip(path) {
        *to = *from as i8;
    }
    Ok(address)
}

impl Listener {
    /// Only one program can listen at a time: the caller has made sure that no other one does.
    pub fn at(path: &Path) -> io::Result<Listener> {
        let address = address(path)?;
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        // one that's left over from a service that didn't end well
        match fs::remove_file(path) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
            _ => {}
        }
        let listener = socket()?;
        // SAFETY: the address and its size belong together, and it lives until this returns
        unsafe {
            let size = size_of::<SOCKADDR_UN>() as i32;
            if bind(raw(&listener), (&raw const address).cast::<SOCKADDR>(), size) != 0
                || listen(raw(&listener), WAITING) != 0
            {
                return Err(last());
            }
        }
        Ok(Listener(listener))
    }

    pub fn accept(&self) -> io::Result<Connection> {
        loop {
            // SAFETY: it's told that nobody wants the other end's address
            match unsafe { accept(raw(&self.0), None, None) } {
                Ok(socket) if socket != INVALID_SOCKET => return Ok(Connection::of(owned(socket))),
                _ => {}
            }
            let why = last();
            match why.raw_os_error() {
                Some(code) if code == WSAEINTR.0 => {}
                Some(code) if [WSAEINVAL.0, WSAENOTSOCK.0].contains(&code) => return Err(why),
                // there's no room just now, for one
                _ => thread::sleep(Duration::from_millis(100)),
            }
        }
    }
}

impl Connection {
    fn of(socket: OwnedSocket) -> Connection {
        // it reads, writes and closes any kind of stream socket. Only its addresses would be wrong, and nobody asks for them
        Connection(Arc::new(TcpStream::from(socket)))
    }

    pub fn to(path: &Path) -> io::Result<Connection> {
        let (address, socket) = (address(path)?, socket()?);
        // SAFETY: the address and its size belong together, and it lives until this returns
        let done =
            unsafe { connect(raw(&socket), (&raw const address).cast::<SOCKADDR>(), size_of::<SOCKADDR_UN>() as i32) };
        if done == 0 { Ok(Connection::of(socket)) } else { Err(last()) }
    }

    pub fn try_clone(&self) -> io::Result<Connection> {
        Ok(Connection(self.0.clone()))
    }

    /// Ends it for both sides, and for whoever is reading from a copy of it.
    pub fn close(&self) {
        _ = self.0.shutdown(Shutdown::Both);
        // a read that waits already goes on waiting on Windows. One that begins after this fails at once
        // SAFETY: the socket is open for as long as there's a copy of it
        _ = unsafe { CancelIoEx(HANDLE(self.0.as_raw_socket() as *mut _), None) };
    }
}

impl Read for Connection {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(into)
    }
}

impl Write for Connection {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        (&*self.0).write(from)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("arc-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn both_ends_talk() {
        let folder = folder("talk");
        let path = folder.join("service.sock");
        // one that's left over is replaced
        for _ in 0..2 {
            let listener = Listener::at(&path).unwrap();
            let mut client = Connection::to(&path).unwrap();
            client.write_all(b"hello").unwrap();
            let mut server = listener.accept().unwrap();
            let mut heard = [0; 5];
            server.read_exact(&mut heard).unwrap();
            assert_eq!(&heard, b"hello");
            client.close();
            assert_eq!(server.read(&mut heard).unwrap(), 0);
        }
        assert!(Connection::to(&path).is_err(), "nobody listens any more");
        fs::remove_dir_all(folder).unwrap();
    }

    /// A watcher always reads, and what it's told is written meanwhile.
    #[test]
    fn one_reads_while_another_writes() {
        let folder = folder("both");
        let path = folder.join("service.sock");
        let listener = Listener::at(&path).unwrap();
        let client = Connection::to(&path).unwrap();
        let mut server = listener.accept().unwrap();
        let mut reader = client.try_clone().unwrap();
        let reads = thread::spawn(move || reader.read(&mut [0; 5]).unwrap_or(0));
        thread::sleep(Duration::from_millis(50));
        client.try_clone().unwrap().write_all(b"hello").unwrap();
        let mut heard = [0; 5];
        server.read_exact(&mut heard).unwrap();
        assert!(!reads.is_finished());
        client.close();
        assert_eq!(reads.join().unwrap(), 0, "closing it ends the read");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_path_that_is_too_long() {
        let path = std::env::temp_dir().join("x".repeat(120));
        assert_eq!(Listener::at(&path).err().unwrap().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(Connection::to(&path).err().unwrap().kind(), io::ErrorKind::InvalidInput);
    }
}
