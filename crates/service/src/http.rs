//! Just enough HTTP for WLED, which is on the same network: JSON there and back, with a connection for each request.

use std::io::{self, Error, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde_json::Value;
use wire::files::wled_address;

/// Where WLED's JSON is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// with the port
    host: String,
    /// `/json`, as a rule
    path: String,
}

impl Address {
    /// As the keyboard's settings have it, or as somebody typed it.
    pub fn read(typed: &str) -> Result<Address, String> {
        let address = wled_address(typed)?;
        let (host, path) = address.split_once('/').unwrap_or((&address, ""));
        let host = if host.contains(':') { host.into() } else { format!("{host}:80") };
        let path = if path.is_empty() { "/json".into() } else { format!("/{path}/json") };
        Ok(Address { host, path })
    }

    /// For the user.
    pub fn host(&self) -> &str {
        self.host.strip_suffix(":80").unwrap_or(&self.host)
    }

    /// `part` is `/state`, for one.
    pub fn get(&self, part: &str, wait: Duration) -> Result<Value, String> {
        self.send("GET", part, "", wait)
    }

    pub fn post(&self, part: &str, body: &Value, wait: Duration) -> Result<Value, String> {
        self.send("POST", part, &body.to_string(), wait)
    }

    fn send(&self, method: &str, part: &str, body: &str, wait: Duration) -> Result<Value, String> {
        let answer = self.ask(method, part, body, wait).map_err(in_words)?;
        let (head, body) = whole(&answer).ok_or("it didn't finish its answer")?;
        let status = head.split(' ').nth(1).unwrap_or_default();
        if status != "200" {
            return Err(format!("it answered {status}"));
        }
        serde_json::from_slice(body).map_err(|why| format!("its answer isn't JSON: {why}"))
    }

    fn ask(&self, method: &str, part: &str, body: &str, wait: Duration) -> io::Result<Vec<u8>> {
        let until = Instant::now() + wait;
        // zero would be no limit
        let left = || until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        let Address { host, path } = self;
        let address = host
            .to_socket_addrs()
            .ok()
            .and_then(|mut all| all.next())
            .ok_or_else(|| Error::other("there's no such computer"))?;
        let mut stream = TcpStream::connect_timeout(&address, left())?;
        stream.set_write_timeout(Some(left()))?;
        // an HTTP/1.0 answer never comes in chunks
        let head = format!("{method} {path}{part} HTTP/1.0\r\nHost: {host}\r\nContent-Type: application/json\r\n");
        stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())?;
        let mut answer = Vec::new();
        let mut buffer = [0; 4096];
        while whole(&answer).is_none() && Instant::now() < until {
            stream.set_read_timeout(Some(left()))?;
            match stream.read(&mut buffer)? {
                0 => break,
                count => answer.extend_from_slice(&buffer[..count]),
            }
        }
        Ok(answer)
    }
}

/// Why nothing came back, as the user would put it.
fn in_words(why: Error) -> String {
    match why.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "it doesn't answer".into(),
        ErrorKind::ConnectionRefused => "there's a computer, but no WLED on it".into(),
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => {
            "nothing gets there: it's off, on another network, or Arc Host may not use the local network".into()
        }
        _ => why.to_string(),
    }
}

/// An answer's head and body, once all of it is there.
fn whole(answer: &[u8]) -> Option<(&str, &[u8])> {
    let end = answer.windows(4).position(|bytes| bytes == b"\r\n\r\n")?;
    let (head, body) = (str::from_utf8(&answer[..end]).ok()?, &answer[end + 4..]);
    let length = head.lines().filter_map(|line| line.split_once(':')).find_map(|(name, value)| {
        name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok()).flatten()
    })?;
    body.get(..length).map(|body| (head, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let read = |text: &str| Address::read(text).map(|Address { host, path }| (host, path));
        let is = |host: &str, path: &str| Ok((host.into(), path.into()));
        assert_eq!(read("192.0.2.7"), is("192.0.2.7:80", "/json"));
        assert_eq!(read("http://strip.local:8080/json/state/"), is("strip.local:8080", "/json"));
        assert_eq!(read("strip.local/desk"), is("strip.local:80", "/desk/json"));
        assert!(read("my strip").is_err());
        assert_eq!(Address::read("192.0.2.7:80").unwrap().host(), "192.0.2.7");
        assert_eq!(Address::read("192.0.2.7:8080").unwrap().host(), "192.0.2.7:8080");
    }

    #[test]
    fn why_nothing_came() {
        let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        // Windows tries for two seconds before it says that nobody listens
        let ask = |address: &str| Address::read(address).unwrap().get("/info", Duration::from_secs(5)).unwrap_err();
        assert_eq!(ask(&nobody.to_string()), "there's a computer, but no WLED on it");
        assert_eq!(ask("no-such-computer.invalid"), "there's no such computer");
    }

    #[test]
    fn an_answer_is_whole_with_its_last_byte() {
        let answer = b"HTTP/1.0 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(whole(answer), Some(("HTTP/1.0 200 OK\r\ncontent-length: 2", b"{}".as_slice())));
        assert_eq!(whole(&answer[..answer.len() - 1]), None);
        assert_eq!(whole(b"HTTP/1.0 200 OK\r\n"), None);
    }
}
