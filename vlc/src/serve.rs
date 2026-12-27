//! libVLC takes subtitles only by address. Decrypted ones are handed to it from memory, on this computer only, at an
//! address that cannot be guessed.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Mutex, OnceLock},
};
use vioplay_core::vault;

static FILES: Mutex<Option<HashMap<String, Vec<u8>>>> = Mutex::new(None);
static PORT: OnceLock<Option<u16>> = OnceLock::new();

fn answer(mut stream: TcpStream) {
    let mut lines = BufReader::new(&stream).lines();
    let Some(Ok(request)) = lines.next() else { return };
    while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
    let mut words = request.split(' ');
    let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    let body = FILES.lock().ok().and_then(|f| f.as_ref()?.get(path).cloned());
    let Some(body) = body else {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = stream.write_all(&body);
    }
}

fn port() -> Option<u16> {
    *PORT.get_or_init(|| {
        let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || listener.incoming().flatten().for_each(|s| {
            std::thread::spawn(move || answer(s));
        }));
        Some(port)
    })
}

/// ".th.srt" of "Film.th.srt", ".srt" of "b.srt": the language if the name carries one, and the kind of file.
pub(crate) fn ending(name: &str) -> String {
    let parts: Vec<&str> = name.rsplitn(3, '.').collect();
    match parts.as_slice() {
        [extension, language, _] if (2..=3).contains(&language.len()) => format!(".{language}.{extension}"),
        [extension, ..] => format!(".{extension}"),
        [] => String::new(),
    }
}

/// The address to read `data` from. `ending` is the end of the real name, such as `.th.srt`: VLC reads the language there.
pub(crate) fn offer(ending: &str, data: Vec<u8>) -> Option<String> {
    let port = port()?;
    let token: String = vault::random::<16>().iter().map(|b| format!("{b:02x}")).collect();
    let path = format!("/{token}{ending}");
    FILES.lock().ok()?.get_or_insert_with(HashMap::new).insert(path.clone(), data);
    Some(format!("http://127.0.0.1:{port}{path}"))
}

pub(crate) fn clear() {
    if let Ok(mut files) = FILES.lock() {
        *files = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_language_and_the_kind_of_file_are_passed_on() {
        assert_eq!(ending("Film.th.srt"), ".th.srt");
        assert_eq!(ending("Show.E1.tha.ass"), ".tha.ass");
        assert_eq!(ending("b.srt"), ".srt");
        assert_eq!(ending("ep2.srt"), ".srt");
        assert_eq!(ending("My.Film.2024.srt"), ".srt");
    }
}
