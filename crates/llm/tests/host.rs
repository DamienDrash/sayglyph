//! The model host as a process: the protocol without a model (ping, errors
//! for malformed, over-long and non-UTF-8 lines, a model that cannot be
//! loaded, generating before loading). Generating text needs a GGUF model and
//! is covered by the live end-to-end test (scripts/e2e-live.sh).

use std::io::Write;
use std::process::{Command, Stdio};

use sayglyph_llm_protocol::{MAX_LINE, Response, parse_response};

/// The host binary. With placeholder sidecars (`scripts/sidecars.sh --placeholder`),
/// building the app crate copies an empty file over it: say so instead of failing
/// with "Permission denied".
fn bin() -> &'static str {
    let path = env!("CARGO_BIN_EXE_sayglyph-llm");
    let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    assert!(
        len > 0,
        "{path} is an empty placeholder sidecar copied there by the app's build; \
         run `cargo test -p sayglyph-model-host` before building the app crate"
    );
    path
}

fn host(input: &[u8]) -> Vec<Response> {
    let mut child = Command::new(bin())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| parse_response(l).unwrap())
        .collect()
}

#[test]
fn prints_its_version() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("sayglyph-llm {}\n", env!("CARGO_PKG_VERSION"))
    );
}

/// The app reads this list to decide whether to use a graphics card. On a
/// machine without Vulkan, and in a build without it, it is empty.
#[test]
fn lists_the_graphics_devices() {
    let out = Command::new(bin()).arg("--gpu-devices").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(sayglyph_gpu::parse_devices(text.trim()).is_ok(), "{text}");
}

#[test]
fn refuses_a_device_it_cannot_use() {
    let out = Command::new(bin())
        .args(["--gpu", "not-a-device"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn answers_every_line_without_a_model() {
    let missing = std::env::temp_dir().join("sayglyph-llm-test-no-such-model.gguf");
    let mut input = Vec::new();
    input.extend_from_slice(b"{\"op\":\"ping\",\"id\":1}\n\n   \n");
    input.extend_from_slice(b"not json\n");
    input.extend_from_slice(b"\xff\xfe\n");
    input.extend(std::iter::repeat_n(b'a', MAX_LINE + 1));
    input.push(b'\n');
    input.extend_from_slice(
        b"{\"op\":\"generate\",\"id\":2,\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}\n",
    );
    input.extend_from_slice(
        format!(
            "{{\"op\":\"load\",\"id\":3,\"model\":{}}}\n",
            serde_json_string(missing.to_str().unwrap())
        )
        .as_bytes(),
    );
    // Not a GGUF file.
    let junk = std::env::temp_dir().join(format!("sayglyph-llm-test-{}.gguf", std::process::id()));
    std::fs::write(&junk, b"not a model").unwrap();
    input.extend_from_slice(
        format!(
            "{{\"op\":\"load\",\"id\":5,\"model\":{}}}\n",
            serde_json_string(junk.to_str().unwrap())
        )
        .as_bytes(),
    );
    input.extend_from_slice(b"{\"op\":\"ping\",\"id\":4}");
    let r = host(&input);
    let _ = std::fs::remove_file(&junk);
    assert_eq!(r.len(), 8, "{r:?}");
    assert_eq!((r[0].id, r[0].ok), (1, true));
    for (resp, what) in [
        (&r[1], "bad request"),
        (&r[2], "not UTF-8"),
        (&r[3], "too long"),
    ] {
        assert_eq!((resp.id, resp.ok), (0, false));
        assert!(resp.error.as_deref().unwrap().contains(what), "{resp:?}");
    }
    assert_eq!(r[4].id, 2);
    assert_eq!(r[4].error.as_deref(), Some("no model loaded"));
    assert_eq!((r[5].id, r[5].ok), (3, false));
    assert!(
        r[5].error.as_deref().unwrap().contains("no such file"),
        "{:?}",
        r[5]
    );
    assert_eq!((r[6].id, r[6].ok), (5, false));
    // A last line without a newline is still answered.
    assert_eq!((r[7].id, r[7].ok), (4, true));
}

fn serde_json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
