//! Which graphics card Sayglyph uses, if any (Windows and Linux, Vulkan).
//!
//! One package runs everywhere: the Vulkan loader is not linked but opened
//! at run time (`loader.c`), and only when [`choose`] found a card worth
//! using. The list comes from a separate process (`sayglyph-llm
//! --gpu-devices`), because asking for it loads the graphics drivers.

use serde::{Deserialize, Serialize};

/// A Vulkan device as its driver describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub driver: String,
    pub kind: Kind,
    /// `VkDriverId`.
    pub driver_id: u32,
    pub driver_version: u32,
    /// Vulkan version, as (major, minor).
    pub api: (u32, u32),
    /// Bytes of the largest memory heap on the device.
    pub memory: u64,
    /// 16-bit values in storage buffers, which ggml cannot do without.
    pub storage_16bit: bool,
    /// 32 hex digits.
    pub uuid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Discrete,
    Integrated,
    Virtual,
    Cpu,
    Other,
}

/// What `SAYGLYPH_GPU` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// A graphics card with its own memory, large enough for both models.
    #[default]
    Auto,
    /// Any real graphics device, also one in the processor or a small one.
    On,
    /// The processor.
    Off,
    /// A software device, for tests of the Vulkan path without a card.
    Software,
}

impl Mode {
    /// Unknown values mean [`Mode::Auto`]. `tests`: whether test hooks are
    /// on; only then is a software device accepted.
    pub fn parse(value: Option<&str>, tests: bool) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("off" | "0") => Mode::Off,
            Some("on" | "1") => Mode::On,
            Some("software") if tests => Mode::Software,
            _ => Mode::Auto,
        }
    }
}

/// The least memory for [`Mode::Auto`]: Whisper Large v3 Turbo (Q5) and Qwen3
/// 4B with their buffers take about 4.5 GB. Cards sold with 6 GB report a
/// little less than that.
pub const MIN_MEMORY: u64 = 5 * 1024 * 1024 * 1024 + 512 * 1024 * 1024;

/// `VkDriverId` of drivers that compute on the processor or pass the work on
/// to another API: SwiftShader, llvmpipe (lavapipe), Dozen (Direct3D 12).
const SOFTWARE_DRIVERS: [u32; 2] = [10, 13];
const DOZEN: u32 = 23;

impl Device {
    /// A device that is the processor in disguise.
    pub fn is_software(&self) -> bool {
        let name = self.name.to_ascii_lowercase();
        self.kind == Kind::Cpu
            || SOFTWARE_DRIVERS.contains(&self.driver_id)
            || ["llvmpipe", "lavapipe", "swiftshader", "basic render"]
                .iter()
                .any(|s| name.contains(s))
    }

    /// What ggml's Vulkan back end needs at least.
    fn runs_ggml(&self) -> bool {
        self.api >= (1, 2) && self.storage_16bit && self.driver_id != DOZEN
    }

    /// Names the device to the model host and to the loader.
    pub fn id(&self) -> String {
        format!("{}:{}", self.uuid, self.driver_id)
    }
}

/// The device to use, or `None` for the processor. Among several: a card of
/// its own before one in the processor, then the one with the most memory,
/// then the first in the driver's order.
pub fn choose(devices: &[Device], mode: Mode) -> Option<&Device> {
    let usable = |d: &&Device| {
        d.runs_ggml()
            && match mode {
                Mode::Off => false,
                Mode::Software => d.is_software(),
                Mode::On => {
                    !d.is_software()
                        && matches!(d.kind, Kind::Discrete | Kind::Integrated | Kind::Virtual)
                }
                Mode::Auto => {
                    !d.is_software() && d.kind == Kind::Discrete && d.memory >= MIN_MEMORY
                }
            }
    };
    let rank = |d: &Device| (d.kind == Kind::Discrete, d.memory);
    devices
        .iter()
        .filter(usable)
        .reduce(|best, d| if rank(d) > rank(best) { d } else { best })
}

/// Reads the list the model host prints.
pub fn parse_devices(json: &str) -> Result<Vec<Device>, String> {
    serde_json::from_str(json).map_err(|e| format!("unreadable device list: {e}"))
}

/// The list as the model host prints it: one line of JSON.
pub fn encode_devices(devices: &[Device]) -> String {
    serde_json::to_string(devices).unwrap_or_else(|_| "[]".into())
}

/// The parts of [`Device::id`].
fn parse_id(id: &str) -> Option<([u8; 16], u32)> {
    let (uuid, driver) = id.split_once(':')?;
    if uuid.len() != 32 || !uuid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; 16];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&uuid[2 * i..2 * i + 2], 16).ok()?;
    }
    Some((bytes, driver.parse().ok()?))
}

/// Lists this computer's Vulkan devices; empty without Vulkan or in a build
/// without the feature. Loads the graphics drivers into this process.
pub fn list() -> Vec<Device> {
    imp::list()
}

/// Lets ggml in this process use the device with this [`Device::id`]. Must
/// run before ggml is first used: it lists its devices once. `false`: the
/// processor computes.
pub fn enable(id: &str) -> bool {
    parse_id(id).is_some_and(|(uuid, driver)| imp::enable(&uuid, driver))
}

#[cfg(all(feature = "vulkan", not(target_os = "macos")))]
mod imp {
    use super::{Device, Kind};
    use std::ffi::{CStr, c_char, c_int};

    const MAX: usize = 16;

    /// `struct sayglyph_vk_device` in loader.c.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Raw {
        name: [c_char; 256],
        driver: [c_char; 256],
        memory: u64,
        kind: u32,
        driver_id: u32,
        driver_version: u32,
        api_version: u32,
        storage_16bit: u32,
        uuid: [u8; 16],
    }

    unsafe extern "C" {
        fn sayglyph_vk_list(out: *mut Raw, max: c_int) -> c_int;
        fn sayglyph_vk_enable(uuid: *const u8, driver_id: u32) -> c_int;
    }

    fn text(s: &[c_char; 256]) -> String {
        // SAFETY: loader.c zeroes the struct and copies at most 255 bytes,
        // so there is a terminating zero within the array.
        unsafe { CStr::from_ptr(s.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn list() -> Vec<Device> {
        const EMPTY: Raw = Raw {
            name: [0; 256],
            driver: [0; 256],
            memory: 0,
            kind: 0,
            driver_id: 0,
            driver_version: 0,
            api_version: 0,
            storage_16bit: 0,
            uuid: [0; 16],
        };
        let mut raw = [EMPTY; MAX];
        // SAFETY: `raw` has room for MAX entries of the C struct.
        let n = unsafe { sayglyph_vk_list(raw.as_mut_ptr(), MAX as c_int) };
        raw[..usize::try_from(n).unwrap_or(0).min(MAX)]
            .iter()
            .map(|r| Device {
                name: text(&r.name),
                driver: text(&r.driver),
                kind: match r.kind {
                    1 => Kind::Integrated,
                    2 => Kind::Discrete,
                    3 => Kind::Virtual,
                    4 => Kind::Cpu,
                    _ => Kind::Other,
                },
                driver_id: r.driver_id,
                driver_version: r.driver_version,
                api: ((r.api_version >> 22) & 0x7f, (r.api_version >> 12) & 0x3ff),
                memory: r.memory,
                storage_16bit: r.storage_16bit != 0,
                uuid: r.uuid.iter().map(|b| format!("{b:02x}")).collect(),
            })
            .collect()
    }

    pub fn enable(uuid: &[u8; 16], driver: u32) -> bool {
        // SAFETY: reads 16 bytes. ggml is not in use yet (see `enable`), so
        // nothing reads the loader's state at the same time.
        unsafe { sayglyph_vk_enable(uuid.as_ptr(), driver) != 0 }
    }
}

#[cfg(not(all(feature = "vulkan", not(target_os = "macos"))))]
mod imp {
    pub fn list() -> Vec<super::Device> {
        Vec::new()
    }

    pub fn enable(_uuid: &[u8; 16], _driver: u32) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn device(name: &str, kind: Kind, gb: u64) -> Device {
        Device {
            name: name.into(),
            driver: "driver".into(),
            kind,
            driver_id: 4,
            driver_version: 1,
            api: (1, 3),
            memory: gb * GB,
            storage_16bit: true,
            uuid: "00112233445566778899aabbccddeeff".into(),
        }
    }

    fn llvmpipe() -> Device {
        Device {
            driver_id: 13,
            ..device("llvmpipe (LLVM 15.0.7, 256 bits)", Kind::Cpu, 16)
        }
    }

    fn name(devices: &[Device], mode: Mode) -> Option<&str> {
        choose(devices, mode).map(|d| d.name.as_str())
    }

    #[test]
    fn no_device_means_the_processor() {
        for mode in [Mode::Auto, Mode::On, Mode::Off, Mode::Software] {
            assert_eq!(choose(&[], mode), None);
        }
    }

    #[test]
    fn a_software_device_is_never_a_graphics_card() {
        let mut disguised = vec![llvmpipe()];
        // By driver and by name, too, should one not call itself a CPU.
        disguised.push(Device {
            driver_id: 10,
            ..device("Google", Kind::Discrete, 16)
        });
        for n in ["SwiftShader Device", "Microsoft Basic Render Driver"] {
            disguised.push(device(n, Kind::Discrete, 16));
        }
        for d in disguised {
            assert!(d.is_software(), "{}", d.name);
            assert_eq!(choose(std::slice::from_ref(&d), Mode::Auto), None);
            assert_eq!(choose(&[d], Mode::On), None);
        }
        assert!(name(&[llvmpipe()], Mode::Software).is_some());
        let card = device("card", Kind::Discrete, 8);
        assert_eq!(name(&[llvmpipe(), card.clone()], Mode::Auto), Some("card"));
        assert_eq!(name(&[card], Mode::Software), None);
    }

    #[test]
    fn auto_takes_only_a_card_that_holds_both_models() {
        let igpu = device("in the processor", Kind::Integrated, 32);
        let small = device("small", Kind::Discrete, 4);
        let vm = device("virtual", Kind::Virtual, 16);
        let list = [igpu, small, vm];
        assert_eq!(name(&list, Mode::Auto), None);
        assert_eq!(name(&list, Mode::On), Some("small"));
        assert_eq!(name(&list[..1], Mode::On), Some("in the processor"));
        let six = Device {
            memory: 6 * GB - 200 * 1024 * 1024,
            ..device("six", Kind::Discrete, 0)
        };
        assert_eq!(name(&[six], Mode::Auto), Some("six"));
    }

    #[test]
    fn the_largest_card_wins_and_the_first_of_equals() {
        let list = [
            device("a", Kind::Discrete, 8),
            device("b", Kind::Discrete, 16),
            device("c", Kind::Discrete, 16),
            device("igpu", Kind::Integrated, 64),
        ];
        assert_eq!(name(&list, Mode::Auto), Some("b"));
        assert_eq!(name(&list, Mode::On), Some("b"));
        assert_eq!(name(&list, Mode::Off), None);
    }

    #[test]
    fn devices_ggml_cannot_use_are_left_out() {
        let ok = device("ok", Kind::Discrete, 8);
        for bad in [
            Device {
                api: (1, 1),
                ..ok.clone()
            },
            Device {
                storage_16bit: false,
                ..ok.clone()
            },
            Device {
                driver_id: DOZEN,
                ..ok.clone()
            },
        ] {
            assert_eq!(choose(&[bad], Mode::On), None);
        }
        assert!(choose(&[ok], Mode::On).is_some());
    }

    #[test]
    fn modes_are_parsed() {
        assert_eq!(Mode::parse(None, true), Mode::Auto);
        assert_eq!(Mode::parse(Some("nonsense"), true), Mode::Auto);
        assert_eq!(Mode::parse(Some(" OFF "), false), Mode::Off);
        assert_eq!(Mode::parse(Some("on"), false), Mode::On);
        assert_eq!(Mode::parse(Some("software"), false), Mode::Auto);
        assert_eq!(Mode::parse(Some("software"), true), Mode::Software);
    }

    #[test]
    fn the_list_and_the_id_survive_the_way_between_the_processes() {
        let list = vec![llvmpipe(), device("card \"x\"", Kind::Discrete, 8)];
        assert_eq!(parse_devices(&encode_devices(&list)).unwrap(), list);
        assert!(parse_devices("").is_err());
        assert!(parse_devices("[{}]").is_err());
        let (uuid, driver) = parse_id(&list[1].id()).unwrap();
        assert_eq!((uuid[0], uuid[1], uuid[15], driver), (0, 0x11, 0xff, 4));
        for bad in [
            "",
            "00:1",
            "zz112233445566778899aabbccddeeff:1",
            "00112233445566778899aabbccddeeff",
        ] {
            assert!(parse_id(bad).is_none() && !enable(bad), "{bad}");
        }
    }

    #[test]
    fn listing_never_fails() {
        // Without the feature: empty. With it: whatever the machine has.
        for d in list() {
            assert!(!d.name.is_empty());
        }
    }
}
