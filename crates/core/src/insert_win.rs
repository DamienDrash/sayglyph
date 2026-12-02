//! Windows clipboard and Ctrl+V.
//!
//! The snapshot keeps every format whose data lives in global memory (text in
//! every encoding, RTF, HTML, file lists, DIB images, app formats); GDI
//! handle formats (CF_BITMAP, metafiles, palettes) are left out, Windows
//! synthesises CF_BITMAP from the DIB again. The dictated text is marked
//! with the formats Windows documents for clipboard history and cloud
//! clipboard, so neither keeps it, and clipboard monitors are told to ignore
//! it.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use enigo::{Direction, Key, Keyboard};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::HSTRING;

const CF_UNICODETEXT: u32 = 13;
/// Formats that hold GDI handles, not global memory.
const HANDLE_FORMATS: [u32; 8] = [2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E];
/// Virtual key of V: shortcuts match the key, whatever the layout types.
const VK_V: u32 = 0x56;

pub struct Snapshot(Vec<(u32, Vec<u8>)>);

/// The clipboard is shared; another app may hold it for a moment.
struct Open;

impl Open {
    fn new() -> Result<Self> {
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Open);
            }
            sleep(Duration::from_millis(10));
        }
        bail!("the clipboard is in use by another app")
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn snapshot() -> Option<Snapshot> {
    let _open = Open::new().ok()?;
    let mut items = Vec::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if HANDLE_FORMATS.contains(&format) {
            continue;
        }
        let Ok(h) = (unsafe { GetClipboardData(format) }) else {
            continue;
        };
        let g = HGLOBAL(h.0);
        let size = unsafe { GlobalSize(g) };
        let ptr = unsafe { GlobalLock(g) };
        if ptr.is_null() || size == 0 {
            continue;
        }
        // SAFETY: GlobalLock returned a pointer to `size` readable bytes.
        let bytes = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size) }.to_vec();
        let _ = unsafe { GlobalUnlock(g) };
        items.push((format, bytes));
    }
    Some(Snapshot(items))
}

/// Copies `bytes` into global memory and hands it to the clipboard (which
/// owns it from then on). The clipboard must be open.
fn put(format: u32, bytes: &[u8]) -> Result<()> {
    let g = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) }
        .map_err(|e| anyhow!("clipboard memory: {e}"))?;
    let ptr = unsafe { GlobalLock(g) };
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(Some(g)) };
        bail!("clipboard memory could not be locked");
    }
    // SAFETY: the block holds at least `bytes.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len()) };
    let _ = unsafe { GlobalUnlock(g) };
    if let Err(e) = unsafe { SetClipboardData(format, Some(HANDLE(g.0))) } {
        let _ = unsafe { GlobalFree(Some(g)) };
        bail!("set clipboard data: {e}");
    }
    Ok(())
}

pub fn restore(s: &Snapshot) {
    let Ok(_open) = Open::new() else { return };
    let _ = unsafe { EmptyClipboard() };
    for (format, bytes) in &s.0 {
        if let Err(e) = put(*format, bytes) {
            log::debug!("restore clipboard format {format}: {e:#}");
        }
    }
}

fn registered(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) }
}

/// Writes the text, kept out of clipboard history, cloud clipboard and
/// clipboard monitors. Returns the clipboard sequence number after the write.
pub fn write_transient(text: &str) -> Result<u32> {
    {
        let _open = Open::new()?;
        unsafe { EmptyClipboard() }.map_err(|e| anyhow!("empty clipboard: {e}"))?;
        let utf16: Vec<u8> = text
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        put(CF_UNICODETEXT, &utf16)?;
        // Documented by Windows: a DWORD 0 keeps the data out of the history
        // (Win+V) and the cloud clipboard; the presence of the third format
        // tells clipboard monitors to skip it.
        for (name, data) in [
            ("CanIncludeInClipboardHistory", &0u32.to_le_bytes()[..]),
            ("CanUploadToCloudClipboard", &0u32.to_le_bytes()[..]),
            ("ExcludeClipboardContentFromMonitorProcessing", &[0u8][..]),
        ] {
            let f = registered(name);
            if f != 0 {
                put(f, data)?;
            }
        }
    }
    Ok(unsafe { GetClipboardSequenceNumber() })
}

pub fn unchanged_since(ours: &u32) -> bool {
    unsafe { GetClipboardSequenceNumber() == *ours }
}

pub fn press_paste() -> Result<()> {
    let mut e = super::enigo()?;
    let r = (|| {
        e.key(Key::Control, Direction::Press)?;
        e.key(Key::Other(VK_V), Direction::Click)?;
        e.key(Key::Control, Direction::Release)
    })();
    r.map_err(|err| anyhow!("send Ctrl+V: {err}"))
}
