//! An encrypted film served to ffmpeg, which reads only paths and addresses: decrypted while it is sent, on this computer
//! only, at an address that cannot be guessed, and gone when the `Stream` is dropped.

use crate::vault::{self, Meta, Reader};
use std::{
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub struct Stream {
    pub url: String,
    port: u16,
    stopped: Arc<AtomicBool>,
}

impl Stream {
    pub fn start(film: &Path, meta: Meta) -> io::Result<Stream> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token: String = vault::random::<16>().iter().map(|b| format!("{b:02x}")).collect();
        let stopped = Arc::new(AtomicBool::new(false));
        let (flag, path, film) = (stopped.clone(), format!("/{token}"), film.to_path_buf());
        let url = format!("http://127.0.0.1:{port}{path}");
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let (path, film, meta, flag) = (path.clone(), film.clone(), meta.clone(), flag.clone());
                std::thread::spawn(move || answer(connection, &path, film, meta, &flag));
            }
        });
        Ok(Stream { url, port, stopped })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        // wakes the listener so it sees the flag and closes
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

/// "bytes=100-" or "bytes=100-199": the first byte and the one after the last.
fn range(header: &str, length: u64) -> Option<(u64, u64)> {
    let (from, to) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    let from: u64 = from.parse().ok()?;
    let to = to.parse::<u64>().ok().map_or(length, |last| last.saturating_add(1).min(length));
    (from < to).then_some((from, to))
}

fn answer(mut connection: TcpStream, path: &str, film: PathBuf, meta: Meta, stopped: &AtomicBool) {
    let mut lines = BufReader::new(&connection).lines();
    let Some(Ok(request)) = lines.next() else { return };
    let mut wanted = None;
    for line in lines.map_while(Result::ok).take_while(|l| !l.is_empty()) {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                wanted = Some(value.to_string());
            }
        }
    }
    let mut words = request.split(' ');
    let (method, asked) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    let reader = (asked == path).then(|| Reader::open(&film, meta).ok()).flatten();
    let Some(mut reader) = reader else {
        let _ = connection.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    let length = reader.length();
    let part = wanted.as_deref().and_then(|w| range(w, length));
    let (from, to) = part.unwrap_or((0, length));
    let status = match part {
        Some(_) => format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{length}", to - 1),
        None => "200 OK".to_string(),
    };
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n", to - from);
    if connection.write_all(head.as_bytes()).is_err() || method == "HEAD" || reader.seek(SeekFrom::Start(from)).is_err() {
        return;
    }
    let mut left = to - from;
    let mut buffer = vec![0; 64 * 1024];
    while left > 0 && !stopped.load(Ordering::SeqCst) {
        let size = left.min(buffer.len() as u64) as usize;
        match reader.read(&mut buffer[..size]) {
            Ok(got) if got > 0 && connection.write_all(&buffer[..got]).is_ok() => left -= got as u64,
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto_box::SecretKey;

    fn get(url: &str, range: &str) -> Vec<u8> {
        let (address, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let mut connection = TcpStream::connect(address).unwrap();
        write!(connection, "GET /{path} HTTP/1.1\r\n{range}\r\n").unwrap();
        let mut reply = Vec::new();
        connection.read_to_end(&mut reply).unwrap();
        reply
    }

    #[test]
    fn serves_the_film_decrypted_whole_or_in_part_and_only_at_its_address() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("f");
        let data: Vec<u8> = (0..500).map(|i| (i % 251) as u8).collect();
        std::fs::write(&film, &data).unwrap();
        let meta = Meta::new("a.mp4".into(), Vec::new(), 64);
        vault::seal(&film, &meta, &SecretKey::from([7; 32]).public_key(), &[3; vault::SALT]).unwrap();
        let stream = Stream::start(&film, meta).unwrap();
        assert!(get(&stream.url, "").ends_with(&data));
        let part = get(&stream.url, "Range: bytes=10-19\r\n");
        assert!(part.starts_with(b"HTTP/1.1 206") && part.ends_with(&data[10..20]));
        assert!(get(&stream.url, "Range: bytes=480-\r\n").ends_with(&data[480..]));
        assert!(get(&format!("{}x", stream.url), "").starts_with(b"HTTP/1.1 404"));
    }
}
