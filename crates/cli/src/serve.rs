//! `sayglyph serve` (experimental): speech recognition for other programs on
//! this computer, in the format of OpenAI's transcription API.
//!
//! ```text
//! GET  /v1/models
//! POST /v1/audio/transcriptions   multipart/form-data: file, language, response_format
//! ```
//!
//! It is off unless someone runs the command. It listens on 127.0.0.1 only,
//! wants a key with every request, and refuses anything a web page could
//! send (an `Origin` header, a foreign `Host`). It cannot use the
//! microphone, insert text, or read the history or the dictionary.
//! The HTTP part is small on purpose: one request per connection, a known
//! length, no chunked bodies.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use sayglyph_core::engine::FileTranscriber;
use sayglyph_core::settings::Settings;
use sayglyph_core::store::Store;
use sayglyph_core::{audit, models};

pub const DEFAULT_PORT: u16 = 17650;
/// Environment variable with a key of the user's own.
const KEY_VAR: &str = "SAYGLYPH_API_KEY";
const MIN_KEY: usize = 16;
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 200 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 8;
/// The whole request must have arrived within this time.
const REQUEST_TIME: Duration = Duration::from_secs(120);
/// What the converters of the platforms read.
const FORMATS: &[&str] = &[
    "wav", "m4a", "mp3", "aiff", "aif", "caf", "mp4", "flac", "ogg", "webm",
];

struct Server {
    port: u16,
    key: String,
    cleanup: bool,
    settings: Settings,
    transcriber: Mutex<FileTranscriber>,
}

pub fn run(port: u16, cleanup: bool, settings: Settings, json_out: bool) -> Result<()> {
    let (key, own) = match std::env::var(KEY_VAR) {
        Ok(k) if k.len() < MIN_KEY => bail!("{KEY_VAR} needs at least {MIN_KEY} characters"),
        Ok(k) => (k, true),
        Err(_) => (sayglyph_core::random_hex()?, false),
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .with_context(|| format!("port {port} on 127.0.0.1"))?;
    let port = listener.local_addr()?.port();
    let url = format!("http://127.0.0.1:{port}/v1");
    if json_out {
        // One line, so that a program that starts this can read it.
        println!("{}", json!({"url": url, "api_key": (!own).then_some(&key)}));
    } else {
        println!("Listening on {url} (this computer only). Stop with Ctrl+C.");
        if own {
            println!("API key: the one in {KEY_VAR}");
        } else {
            println!("API key: {key} (new at every start; set {KEY_VAR} to keep one)");
        }
    }
    std::io::stdout().flush()?;
    audit::log("local_server_started", json!({"port": port}));
    let server = Arc::new(Server {
        port,
        key,
        cleanup,
        transcriber: Mutex::new(FileTranscriber::new(settings.clone())),
        settings,
    });
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if open.load(Ordering::Acquire) >= MAX_CONNECTIONS {
            let _ = send(
                &mut stream,
                &Response::error(503, "too many requests at once"),
            );
            continue;
        }
        let slot = Slot::take(&open);
        let server = Arc::clone(&server);
        std::thread::Builder::new()
            .name("sayglyph-serve".into())
            .spawn(move || {
                let _slot = slot;
                server.connection(stream);
            })?;
    }
    Ok(())
}

/// Counts an open connection for as long as it lives.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(n))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[derive(Debug, PartialEq)]
struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

impl Response {
    fn json(status: u16, v: &Value) -> Self {
        Self {
            status,
            content_type: "application/json",
            body: v.to_string().into_bytes(),
        }
    }

    /// An error in the shape OpenAI clients read.
    fn error(status: u16, message: &str) -> Self {
        let kind = if status >= 500 {
            "server_error"
        } else {
            "invalid_request_error"
        };
        Self::json(
            status,
            &json!({"error": {"message": message, "type": kind, "param": null, "code": null}}),
        )
    }
}

fn send(stream: &mut TcpStream, r: &Response) -> std::io::Result<()> {
    let reason = match r.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    write!(
        stream,
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        r.status,
        r.content_type,
        r.body.len()
    )?;
    stream.write_all(&r.body)?;
    stream.flush()
}

/// Request line and headers.
#[derive(Debug, Default, PartialEq)]
struct Head {
    method: String,
    path: String,
    /// Names in lower case.
    headers: Vec<(String, String)>,
}

impl Head {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let (method, target, version) = (first.next()?, first.next()?, first.next()?);
        if !version.starts_with("HTTP/1.") || first.next().is_some() {
            return None;
        }
        let mut headers = Vec::new();
        for l in lines.filter(|l| !l.is_empty()) {
            let (name, value) = l.split_once(':')?;
            // A space before the colon is a known way to smuggle headers.
            if name.is_empty() || name.contains([' ', '\t']) {
                return None;
            }
            headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
        }
        Some(Self {
            method: method.into(),
            path: target.split('?').next().unwrap_or_default().into(),
            headers,
        })
    }

    /// The value of a header that may appear once; twice counts as absent.
    fn get(&self, name: &str) -> Option<&str> {
        let mut all = self.headers.iter().filter(|(n, _)| n == name);
        let v = all.next()?;
        all.next().is_none().then_some(v.1.as_str())
    }

    fn has(&self, name: &str) -> bool {
        self.headers.iter().any(|(n, _)| n == name)
    }
}

fn position(hay: &[u8], needle: &[u8]) -> Option<usize> {
    let first = *needle.first()?;
    let mut from = 0;
    while let Some(i) = hay.get(from..)?.iter().position(|b| *b == first) {
        if hay[from + i..].starts_with(needle) {
            return Some(from + i);
        }
        from += i + 1;
    }
    None
}

/// Compares without telling by the time taken where the first difference is.
fn same_key(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// One field of a multipart/form-data body.
#[derive(Debug, PartialEq)]
struct Part<'a> {
    name: String,
    filename: Option<String>,
    data: &'a [u8],
}

fn boundary(content_type: &str) -> Option<&str> {
    let (kind, params) = content_type.split_once(';')?;
    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    params.split(';').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        let v = v.trim().trim_matches('"');
        (k.trim().eq_ignore_ascii_case("boundary") && (1..=70).contains(&v.len())).then_some(v)
    })
}

fn multipart<'a>(body: &'a [u8], boundary: &str) -> Option<Vec<Part<'a>>> {
    let delimiter = format!("\r\n--{boundary}");
    let mut rest = body.strip_prefix(&delimiter.as_bytes()[2..])?;
    let mut parts = Vec::new();
    while !rest.starts_with(b"--") {
        rest = rest.strip_prefix(b"\r\n")?;
        let head_end = position(rest, b"\r\n\r\n")?;
        let head = std::str::from_utf8(&rest[..head_end]).ok()?;
        rest = &rest[head_end + 4..];
        let end = position(rest, delimiter.as_bytes())?;
        let disposition = head.split("\r\n").find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.eq_ignore_ascii_case("content-disposition").then_some(v)
        })?;
        let param = |key: &str| {
            let start = disposition.find(&format!("; {key}=\""))? + key.len() + 4;
            let v = &disposition[start..];
            Some(v[..v.find('"')?].to_string())
        };
        parts.push(Part {
            name: param("name")?,
            filename: param("filename"),
            data: &rest[..end],
        });
        rest = &rest[end + delimiter.len()..];
    }
    Some(parts)
}

impl Server {
    fn connection(&self, mut stream: TcpStream) {
        let response = match self.receive(&mut stream) {
            Ok((head, body)) => self.answer(&head, &body),
            Err(r) => r,
        };
        if send(&mut stream, &response).is_err() {
            return;
        }
        // A body that was refused unread would reset the connection before
        // the client sees the answer: take a little of it first.
        let _ = stream.shutdown(Shutdown::Write);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let mut sink = [0u8; 16 * 1024];
        for _ in 0..1024 {
            if !matches!(stream.read(&mut sink), Ok(n) if n > 0) {
                break;
            }
        }
    }

    /// Reads one request; the body only after the head was accepted.
    fn receive(&self, stream: &mut TcpStream) -> Result<(Head, Vec<u8>), Response> {
        let deadline = Instant::now() + REQUEST_TIME;
        let mut read = |stream: &mut TcpStream, buf: &mut Vec<u8>| -> Result<(), Response> {
            let late = || Response::error(408, "the request took too long");
            let left = deadline
                .checked_duration_since(Instant::now())
                .filter(|d| !d.is_zero())
                .ok_or_else(late)?;
            let _ = stream.set_read_timeout(Some(left.min(Duration::from_secs(30))));
            let mut chunk = [0u8; 64 * 1024];
            match stream.read(&mut chunk) {
                Ok(0) => Err(Response::error(400, "the request ended early")),
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    Ok(())
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => Ok(()),
                Err(_) => Err(late()),
            }
        };
        let mut buf = Vec::new();
        let end = loop {
            if let Some(i) = position(&buf, b"\r\n\r\n") {
                break i;
            }
            if buf.len() > MAX_HEAD {
                return Err(Response::error(431, "the headers are too long"));
            }
            read(stream, &mut buf)?;
        };
        let head = Head::parse(&buf[..end])
            .ok_or_else(|| Response::error(400, "this is not an HTTP/1.1 request"))?;
        self.accept(&head)?;
        let mut body = buf.split_off(end + 4);
        let length = match (head.has("transfer-encoding"), head.has("content-length")) {
            (true, _) => return Err(Response::error(411, "send a Content-Length")),
            (false, false) => 0,
            (false, true) => head
                .get("content-length")
                .filter(|v| v.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|v| v.parse::<usize>().ok())
                .ok_or_else(|| Response::error(400, "bad Content-Length"))?,
        };
        if length > MAX_BODY {
            return Err(Response::error(413, "the file is larger than 200 MB"));
        }
        if body.len() < length
            && head
                .get("expect")
                .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
        {
            let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        while body.len() < length {
            read(stream, &mut body)?;
        }
        body.truncate(length);
        Ok((head, body))
    }

    /// Who may ask: a program on this computer that has the key.
    fn accept(&self, head: &Head) -> Result<(), Response> {
        let host = head.get("host").unwrap_or_default();
        let port = self.port;
        let ours = ["127.0.0.1", "localhost"]
            .iter()
            .any(|h| host.eq_ignore_ascii_case(&format!("{h}:{port}")));
        // Browsers send Origin with every request that could do something
        // here; a foreign Host is a web page after DNS rebinding.
        if !ours || head.has("origin") {
            return Err(Response::error(
                403,
                "only programs on this computer may use this, not web pages",
            ));
        }
        let key = head
            .get("authorization")
            .and_then(|v| v.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map_or("", |(_, k)| k.trim());
        if !same_key(key.as_bytes(), self.key.as_bytes()) {
            return Err(Response::error(401, "wrong or missing API key"));
        }
        Ok(())
    }

    fn answer(&self, head: &Head, body: &[u8]) -> Response {
        match (head.method.as_str(), head.path.as_str()) {
            ("GET", "/v1/models") => {
                let data: Vec<Value> = models::MODELS
                    .iter()
                    .filter(|m| m.kind == models::Kind::Speech && models::installed(m))
                    .map(|m| json!({"id": m.id, "object": "model", "created": 0, "owned_by": "sayglyph"}))
                    .collect();
                Response::json(200, &json!({"object": "list", "data": data}))
            }
            ("POST", "/v1/audio/transcriptions") => {
                self.transcribe(head, body).unwrap_or_else(|r| r)
            }
            (_, "/v1/models" | "/v1/audio/transcriptions") => {
                Response::error(405, "wrong method for this address")
            }
            _ => Response::error(404, "there is no such address"),
        }
    }

    fn transcribe(&self, head: &Head, body: &[u8]) -> Result<Response, Response> {
        let bad = |m: &str| Response::error(400, m);
        let parts = head
            .get("content-type")
            .and_then(boundary)
            .and_then(|b| multipart(body, b))
            .ok_or_else(|| bad("send the audio as multipart/form-data"))?;
        let field = |name: &str| parts.iter().find(|p| p.name == name);
        let text = |name: &str| {
            field(name)
                .and_then(|p| std::str::from_utf8(p.data).ok())
                .map(str::trim)
                .filter(|t| !t.is_empty())
        };
        let file = field("file").ok_or_else(|| bad("the field `file` is missing"))?;
        // Only the ending of the name is used, and only a known one.
        let format = file
            .filename
            .as_deref()
            .and_then(|n| n.rsplit_once('.'))
            .and_then(|(_, e)| FORMATS.iter().find(|f| f.eq_ignore_ascii_case(e)))
            .ok_or_else(|| {
                bad(&format!(
                    "the file name must end in one of: {}",
                    FORMATS.join(", ")
                ))
            })?;
        let plain = match text("response_format").unwrap_or("json") {
            "json" => false,
            "text" => true,
            _ => return Err(bad("response_format must be `json` or `text`")),
        };
        if text("stream") == Some("true") {
            return Err(bad("streaming is not supported"));
        }
        let language = text("language");
        if language.is_some_and(|l| !sayglyph_core::lang::is_known(l)) {
            return Err(bad("unknown language; use a code such as `de`"));
        }
        let store = Store::open_default().ok();
        let read = |e: anyhow::Error| Response::error(500, &format!("{e:#}"));
        let (dictionary, snippets) = match &store {
            Some(st) => (st.dictionary().map_err(read)?, st.snippets().map_err(read)?),
            None => (Vec::new(), Vec::new()),
        };
        drop(store);
        let out = self
            .transcriber
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .transcribe(
                file.data,
                format,
                language.filter(|_| !self.language_fixed()),
                self.cleanup,
                &dictionary,
                &snippets,
            )
            .map_err(read)?;
        Ok(if plain {
            Response {
                status: 200,
                content_type: "text/plain; charset=utf-8",
                body: format!("{}\n", out.0).into_bytes(),
            }
        } else {
            Response::json(200, &json!({"text": out.0}))
        })
    }

    /// The organisation decides the language: a request cannot change it.
    fn language_fixed(&self) -> bool {
        sayglyph_core::policy::Policy::load().map_or(true, |p| {
            p.apply(self.settings.clone()).locked.contains(&"language")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef";

    fn server() -> Server {
        Server {
            port: 4242,
            key: KEY.into(),
            cleanup: false,
            settings: Settings::default(),
            transcriber: Mutex::new(FileTranscriber::new(Settings::default())),
        }
    }

    fn head(lines: &[&str]) -> Head {
        Head::parse(lines.join("\r\n").as_bytes()).unwrap()
    }

    #[test]
    fn only_local_programs_with_the_key_are_accepted() {
        let s = server();
        let auth = format!("Authorization: Bearer {KEY}");
        let status = |lines: &[&str]| s.accept(&head(lines)).map_err(|r| r.status);
        let get = "GET /v1/models HTTP/1.1";
        assert_eq!(status(&[get, "Host: 127.0.0.1:4242", &auth]), Ok(()));
        assert_eq!(status(&[get, "host: localhost:4242", &auth]), Ok(()));
        assert_eq!(status(&[get, "Host: 127.0.0.1:4242"]), Err(401));
        assert_eq!(
            status(&[get, "Host: 127.0.0.1:4242", "Authorization: Bearer nope"]),
            Err(401)
        );
        // Two keys: refused instead of guessing which one counts.
        assert_eq!(
            status(&[get, "Host: 127.0.0.1:4242", &auth, &auth]),
            Err(401)
        );
        // Web pages, with or without DNS rebinding, even with the key.
        for host in ["evil.example:4242", "127.0.0.1", "127.0.0.1:80", ""] {
            assert_eq!(status(&[get, &format!("Host: {host}"), &auth]), Err(403));
        }
        for origin in ["https://evil.example", "null", "http://127.0.0.1:4242"] {
            assert_eq!(
                status(&[
                    get,
                    "Host: 127.0.0.1:4242",
                    &auth,
                    &format!("Origin: {origin}")
                ]),
                Err(403)
            );
        }
    }

    #[test]
    fn broken_heads_are_refused() {
        for bad in [
            "",
            "GET /",
            "GET / HTTP/2",
            "GET / x HTTP/1.1",
            "GET / HTTP/1.1\r\nno colon",
            "GET / HTTP/1.1\r\nHost : x",
        ] {
            assert_eq!(Head::parse(bad.as_bytes()), None, "{bad:?}");
        }
        assert_eq!(Head::parse(b"GET /\xff HTTP/1.1"), None);
        assert_eq!(head(&["GET /v1/models?x=1 HTTP/1.1"]).path, "/v1/models");
    }

    #[test]
    fn multipart_bodies() {
        assert_eq!(boundary("multipart/form-data; boundary=ab"), Some("ab"));
        assert_eq!(
            boundary("Multipart/Form-Data; boundary=\"a b\""),
            Some("a b")
        );
        assert_eq!(boundary("application/json; boundary=ab"), None);
        assert_eq!(boundary("multipart/form-data; boundary="), None);
        let body = b"--ab\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\nde\r\n\
            --ab\r\ncontent-disposition: form-data; name=\"file\"; filename=\"x.wav\"\r\n\
            Content-Type: audio/wav\r\n\r\n\x00\r\n--a\r\n\xff\r\n--ab--\r\n";
        let parts = multipart(body, "ab").unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(
            (parts[0].name.as_str(), parts[0].data),
            ("language", &b"de"[..])
        );
        assert_eq!(parts[1].filename.as_deref(), Some("x.wav"));
        assert_eq!(parts[1].data, b"\x00\r\n--a\r\n\xff");
        // Cut off anywhere: refused, never a panic.
        for n in 0..body.len() - 4 {
            assert_eq!(multipart(&body[..n], "ab"), None, "{n}");
        }
    }

    #[test]
    fn requests_are_checked_before_a_model_is_loaded() {
        let s = server();
        let ask = |fields: &[(&str, &str)]| {
            let mut body = String::new();
            for (disposition, value) in fields {
                body += &format!(
                    "--ab\r\nContent-Disposition: form-data; {disposition}\r\n\r\n{value}\r\n"
                );
            }
            body += "--ab--\r\n";
            let h = head(&[
                "POST /v1/audio/transcriptions HTTP/1.1",
                "Content-Type: multipart/form-data; boundary=ab",
            ]);
            let r = s.answer(&h, body.as_bytes());
            (r.status, String::from_utf8(r.body).unwrap())
        };
        let wav = ("name=\"file\"; filename=\"a.wav\"", "x");
        for (fields, message) in [
            (vec![], "`file` is missing"),
            (
                vec![("name=\"file\"; filename=\"a.txt\"", "x")],
                "must end in",
            ),
            (vec![("name=\"file\"", "x")], "must end in"),
            (
                vec![wav, ("name=\"response_format\"", "srt")],
                "response_format",
            ),
            (
                vec![wav, ("name=\"language\"", "klingon")],
                "unknown language",
            ),
            (vec![wav, ("name=\"stream\"", "true")], "streaming"),
        ] {
            let (status, body) = ask(&fields);
            assert_eq!(status, 400, "{body}");
            assert!(body.contains(message), "{body}");
        }
        assert_eq!(
            s.answer(&head(&["GET /v1/audio/transcriptions HTTP/1.1"]), b"")
                .status,
            405
        );
        assert_eq!(s.answer(&head(&["GET / HTTP/1.1"]), b"").status, 404);
    }
}
