//! The protocol between Sayglyph and `sayglyph-llm`, its language-model host:
//! one JSON object per line on the host's stdin (requests) and stdout
//! (responses), UTF-8, `\n`-terminated.
//!
//! Its own crate without native code, so that the app, the host (which must
//! not link whisper.cpp) and the fuzz targets share one implementation.
//! Both sides read lines with [`read_line`], which never buffers more than
//! [`MAX_LINE`] bytes: an over-long, partial or non-UTF-8 line is reported,
//! never a reason to panic, hang or run out of memory.
//!
//! ```text
//! → {"op":"load","id":1,"model":"/…/qwen3-4b.gguf","ctx":4096}
//! ← {"id":1,"ok":true,"ms":812}
//! → {"op":"generate","id":2,"messages":[{"role":"user","content":"…"}],"max_tokens":512}
//! ← {"id":2,"ok":true,"text":"…","tokens":17,"ms":640}
//! ← {"id":0,"ok":false,"error":"bad request: …"}   (a line that is not a request)
//! ```

use std::io::{self, BufRead};

use serde::{Deserialize, Serialize};

/// Longest line either side accepts (4 MiB). Dictation clean-up needs a few
/// kilobytes; a selection rewritten in command mode stays far below this.
pub const MAX_LINE: usize = 4 * 1024 * 1024;

/// Most messages in one `generate` request.
pub const MAX_MESSAGES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Ping {
        id: u64,
    },
    Load {
        id: u64,
        /// Absolute path of a GGUF file.
        model: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ctx: Option<u32>,
    },
    Generate {
        id: u64,
        messages: Vec<Message>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_tokens: Option<u32>,
    },
}

impl Request {
    pub fn id(&self) -> u64 {
        match self {
            Request::Ping { id } | Request::Load { id, .. } | Request::Generate { id, .. } => *id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    /// The request's id; 0 when the line was not a readable request.
    pub id: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
}

impl Response {
    pub fn ok(id: u64) -> Self {
        Self {
            id,
            ok: true,
            ..Self::default()
        }
    }

    pub fn error(id: u64, message: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            error: Some(message.into()),
            ..Self::default()
        }
    }
}

/// Parses one request line. Errors are short and contain no input text
/// beyond what serde quotes (at most a token), so they are safe to return.
pub fn parse_request(line: &str) -> Result<Request, String> {
    let req: Request = serde_json::from_str(line).map_err(|e| format!("bad request: {e}"))?;
    if let Request::Generate { messages, .. } = &req
        && messages.len() > MAX_MESSAGES
    {
        return Err(format!("bad request: more than {MAX_MESSAGES} messages"));
    }
    Ok(req)
}

/// Parses one response line.
pub fn parse_response(line: &str) -> Result<Response, String> {
    serde_json::from_str(line).map_err(|e| format!("unreadable answer from the model host: {e}"))
}

/// One line as JSON, without the newline.
pub fn encode<T: Serialize>(value: &T) -> String {
    // Serialising these types cannot fail: no maps with non-string keys.
    serde_json::to_string(value).unwrap_or_else(|_| "{}".into())
}

/// What [`read_line`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A complete line without its `\n` (and without a `\r` before it).
    Text(String),
    /// Longer than the limit; the rest of it was read and dropped, so the
    /// next call starts at the next line.
    TooLong,
    /// Not UTF-8.
    NotUtf8,
    /// End of the stream. A last line without `\n` is returned as text first.
    Eof,
}

/// Reads one line of at most `max` bytes. Never holds more than `max` bytes
/// of one line in memory, whatever the other side sends.
pub fn read_line(reader: &mut impl BufRead, max: usize) -> io::Result<Line> {
    let mut buf: Vec<u8> = Vec::new();
    let mut too_long = false;
    let mut any = false;
    loop {
        let chunk = match reader.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            if !any {
                return Ok(Line::Eof);
            }
            break;
        }
        any = true;
        let (part, used, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (&chunk[..i], i + 1, true),
            None => (chunk, chunk.len(), false),
        };
        if !too_long {
            if buf.len() + part.len() > max {
                too_long = true;
                buf = Vec::new();
            } else {
                buf.extend_from_slice(part);
            }
        }
        reader.consume(used);
        if done {
            break;
        }
    }
    if too_long {
        return Ok(Line::TooLong);
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
    Ok(match String::from_utf8(buf) {
        Ok(s) => Line::Text(s),
        Err(_) => Line::NotUtf8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(input: &[u8], max: usize) -> Vec<Line> {
        let mut r = io::BufReader::with_capacity(3, input);
        let mut out = Vec::new();
        loop {
            let l = read_line(&mut r, max).unwrap();
            if l == Line::Eof {
                return out;
            }
            out.push(l);
        }
    }

    #[test]
    fn reads_bounded_lines() {
        assert_eq!(
            lines(b"ab\r\ncdefgh\nij\n\xff\nkl", 4),
            vec![
                Line::Text("ab".into()),
                Line::TooLong,
                Line::Text("ij".into()),
                Line::NotUtf8,
                Line::Text("kl".into()),
            ]
        );
        assert_eq!(lines(b"", 4), vec![]);
        assert_eq!(lines(b"\n\n", 4), vec![Line::Text(String::new()); 2]);
    }

    #[test]
    fn requests_round_trip() {
        let reqs = [
            Request::Ping { id: 1 },
            Request::Load {
                id: 2,
                model: "/m.gguf".into(),
                ctx: Some(4096),
            },
            Request::Generate {
                id: 3,
                messages: vec![Message {
                    role: "user".into(),
                    content: "hallo\n\"x\"".into(),
                }],
                max_tokens: None,
            },
        ];
        for r in reqs {
            let line = encode(&r);
            assert!(!line.contains('\n'));
            assert_eq!(parse_request(&line).unwrap(), r);
        }
    }

    #[test]
    fn wire_format_is_stable() {
        assert_eq!(
            encode(&Request::Load {
                id: 1,
                model: "/m".into(),
                ctx: Some(4096)
            }),
            r#"{"op":"load","id":1,"model":"/m","ctx":4096}"#
        );
        assert_eq!(
            encode(&Response {
                id: 2,
                ok: true,
                text: Some("x".into()),
                tokens: Some(1),
                ms: Some(5),
                ..Response::default()
            }),
            r#"{"id":2,"ok":true,"text":"x","tokens":1,"ms":5}"#
        );
        assert_eq!(
            encode(&Response::error(0, "bad")),
            r#"{"id":0,"ok":false,"error":"bad"}"#
        );
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "",
            "{",
            "null",
            r#"{"op":"nope","id":1}"#,
            r#"{"op":"ping"}"#,
            r#"{"op":"ping","id":-1}"#,
            r#"{"op":"generate","id":1,"messages":"x"}"#,
        ] {
            assert!(parse_request(bad).is_err(), "{bad}");
        }
        let many = format!(
            r#"{{"op":"generate","id":1,"messages":[{}]}}"#,
            vec![r#"{"role":"user","content":""}"#; MAX_MESSAGES + 1].join(",")
        );
        assert!(parse_request(&many).is_err());
        assert!(parse_response(r#"{"id":1}"#).is_err());
        assert!(parse_response(r#"{"id":1,"ok":true}"#).is_ok());
    }
}
