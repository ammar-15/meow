//! macOS hosts: `larp.exe` under Wine on a Mac (Apple Silicon through
//! Rosetta 2, D3D12 through a D3D12-to-Metal layer such as D3DMetal).
//!
//! What differs there is memory, not code: the GPU and the CPU share one
//! RAM (8 GB on a base M1), so a default sized for a PC with a card of its
//! own does not fit. A preset fills in the options the user has not chosen
//! anywhere else (`docs/macos.md`):
//!
//! | preset | for | output | frame cap | textures | layer |
//! |--------|-----|--------|-----------|----------|-------|
//! | `min`  | 8 GB (M1, M2 base) | 1080p, FSR from 2/3 | 24 | 2 levels down | smallest caches, one host copy of title buffers |
//! | `mid`  | 16 GB | 1080p, FSR from 2/3 | 30 | 1 level down | smaller caches |
//! | `high` | 24 GB and more | 1440p, FSR from 2/3 | 60 | full | defaults |
//!
//! `LARP_MAC_PRESET` picks one (`min`, `mid`, `high`), `auto` (the default)
//! picks by the Mac's memory when the host is macOS, and `off` turns the
//! presets off. A value goes in only where nothing else chose: not where
//! its variable is set, not where `settings.ini` has the option (a choice
//! made in the F10 menu wins at the next start), not for a budget the
//! command line or the menu gives.
//!
//! The presets never turn ray tracing off: the title needs it
//! (`larp_gpu` `require_ray_queries`), so a host without it still stops
//! unless `LARP_ALLOW_NO_RT` is set by hand.

use std::path::Path;

/// A preset: the Mac it is sized for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// 8 GB of memory: the least that is meant to run.
    Min,
    /// 16 GB.
    Mid,
    /// 24 GB and more.
    High,
}

/// What `LARP_MAC_PRESET` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    /// Unset, blank or `auto`: a preset by memory on a macOS host, none
    /// elsewhere.
    Auto,
    /// `off` (or `0`, `none`): no preset.
    Off,
    /// One preset, on any host (to try one under Wine on Linux too).
    Preset(Preset),
}

fn ask_from(value: Option<&str>) -> Ask {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ask::Auto;
    };
    match v.to_ascii_lowercase().as_str() {
        "auto" => Ask::Auto,
        "off" | "0" | "none" | "no" | "false" => Ask::Off,
        "min" | "low" | "mac-min" => Ask::Preset(Preset::Min),
        "mid" | "medium" | "mac-mid" => Ask::Preset(Preset::Mid),
        "high" | "mac-high" => Ask::Preset(Preset::High),
        _ => {
            println!(
                "settings       mac preset: LARP_MAC_PRESET={v} is not min, mid, high, auto or off; read as auto"
            );
            Ask::Auto
        }
    }
}

impl Preset {
    /// The preset for a Mac with `total` bytes of memory: under 12 GB min,
    /// under 24 GB mid, else high (the figures macOS reports are a little
    /// under the sizes sold, never over).
    pub fn for_memory(total: u64) -> Preset {
        const GB: u64 = 1 << 30;
        if total < 12 * GB {
            Preset::Min
        } else if total < 24 * GB {
            Preset::Mid
        } else {
            Preset::High
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Min => "min",
            Preset::Mid => "mid",
            Preset::High => "high",
        }
    }

    /// The title's options this preset gives: `settings.ini` key, the
    /// variable that fixes it, and the value (in a form both take).
    pub fn title_options(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Preset::Min => &[
                ("resolution", "LARP_RESOLUTION", "1920x1080"),
                ("frame_rate", "LARP_FRAME_RATE", "24"),
                ("upscaler", "LARP_UPSCALER", "fsr"),
                ("upscaler_mode", "LARP_UPSCALER_SCALE", "quality"),
                ("texture_detail", "LARP_TEXTURE_DETAIL", "2"),
            ],
            Preset::Mid => &[
                ("resolution", "LARP_RESOLUTION", "1920x1080"),
                ("frame_rate", "LARP_FRAME_RATE", "30"),
                ("upscaler", "LARP_UPSCALER", "fsr"),
                ("upscaler_mode", "LARP_UPSCALER_SCALE", "quality"),
                ("texture_detail", "LARP_TEXTURE_DETAIL", "1"),
            ],
            Preset::High => &[
                ("resolution", "LARP_RESOLUTION", "2560x1440"),
                ("frame_rate", "LARP_FRAME_RATE", "60"),
                ("upscaler", "LARP_UPSCALER", "fsr"),
                ("upscaler_mode", "LARP_UPSCALER_SCALE", "quality"),
            ],
        }
    }

    /// The layer's own variables this preset sets (no `settings.ini` key).
    pub fn layer_options(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Preset::Min => &[
                // No kept mip textures: a cache, and the first thing the budget drops anyway.
                ("LARP_KEPT_MIPS_MB", "0"),
                // Compiled pipelines stay on disk, not in memory as well.
                ("LARP_PIPELINE_BLOBS_MEMORY_MB", "256"),
                // Host copies of buffers the title freed go back once idle.
                ("LARP_MEMORY_ORPHANS", "1"),
                // One host copy of each title buffer: on unified memory a
                // copy "on the card" is a second one in the same RAM.
                ("LARP_CARD_COPIES_MB", "0"),
            ],
            Preset::Mid => &[
                ("LARP_KEPT_MIPS_MB", "256"),
                ("LARP_PIPELINE_BLOBS_MEMORY_MB", "512"),
                ("LARP_MEMORY_ORPHANS", "1"),
                ("LARP_CARD_COPIES_MB", "512"),
            ],
            Preset::High => &[],
        }
    }

    /// The streaming budget and the card's budget in MB, where the command
    /// line and the menu give none (`larp run --stream-budget`,
    /// `--card-budget`).
    pub fn budgets(self) -> (Option<u64>, Option<u64>) {
        match self {
            Preset::Min => (Some(1200), Some(3072)),
            Preset::Mid => (Some(2500), Some(6144)),
            Preset::High => (None, None),
        }
    }
}

/// Whether larp runs under Wine on macOS: Wine's ntdll names the host
/// system it runs on (`wine_get_host_version`), `Darwin` on a Mac.
#[cfg(windows)]
pub fn host_is_macos() -> bool {
    use std::ffi::{CStr, c_char};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    // SAFETY: plain lookups in ntdll, always loaded; Wine's export takes two
    // places for a pointer each and fills them with strings that live as
    // long as the process (`header.rs` reads it the same way).
    unsafe {
        let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
        if ntdll.is_null() {
            return false;
        }
        let Some(f) = GetProcAddress(ntdll, c"wine_get_host_version".as_ptr().cast()) else {
            return false;
        };
        type GetHost = unsafe extern "C" fn(*mut *const c_char, *mut *const c_char);
        let (mut system, mut release) = (std::ptr::null(), std::ptr::null());
        std::mem::transmute::<_, GetHost>(f)(&mut system, &mut release);
        !system.is_null()
            && CStr::from_ptr(system)
                .to_bytes()
                .eq_ignore_ascii_case(b"Darwin")
    }
}

#[cfg(not(windows))]
pub fn host_is_macos() -> bool {
    false
}

/// The memory the system reports, in bytes (under Wine: the Mac's).
#[cfg(windows)]
fn total_memory() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: fills the structure, whose size it is told.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut status) != 0).then_some(status.ullTotalPhys)
    }
}

#[cfg(not(windows))]
fn total_memory() -> Option<u64> {
    None
}

/// The preset for this run, if any.
fn chosen(ask: Ask, macos: bool, memory: Option<u64>) -> Option<Preset> {
    match ask {
        Ask::Off => None,
        Ask::Preset(p) => Some(p),
        // A Mac whose memory could not be read gets the smallest preset.
        Ask::Auto => macos.then(|| memory.map_or(Preset::Min, Preset::for_memory)),
    }
}

/// What a preset sets, given what already chose: `env_set(var)` whether
/// the environment sets `var`, `file_has(key)` whether `settings.ini` has
/// the title option `key`.
fn plan(
    preset: Preset,
    env_set: impl Fn(&str) -> bool,
    file_has: impl Fn(&str) -> bool,
) -> Vec<(&'static str, &'static str)> {
    let title = preset.title_options().iter().filter(|(key, var, _)| {
        // The output size is also fixed by the native-output variables.
        let fixed = env_set(var)
            || (*key == "resolution"
                && (env_set("LARP_NATIVE_OUTPUT") || env_set("LARP_NATIVE_SIZE")));
        !fixed && !file_has(key)
    });
    let title = title.map(|&(_, var, value)| (var, value));
    let layer = preset
        .layer_options()
        .iter()
        .copied()
        .filter(|(var, _)| !env_set(var));
    title.chain(layer).collect()
}

/// Applies the preset for this run, if any, and gives the budgets back with
/// the preset's filled in where none was given. Run at the start of `larp
/// run`, after the menu's start options and before anything reads the
/// variables.
pub fn apply(exe: &Path, stream: Option<u64>, card: Option<u64>) -> (Option<u64>, Option<u64>) {
    let macos = host_is_macos();
    let ask = ask_from(std::env::var("LARP_MAC_PRESET").ok().as_deref());
    let memory = if macos || matches!(ask, Ask::Preset(_)) {
        total_memory()
    } else {
        None
    };
    let Some(preset) = chosen(ask, macos, memory) else {
        if macos {
            println!("settings       mac preset: off (LARP_MAC_PRESET)");
        }
        return (stream, card);
    };
    let settings = crate::run::settings_file(exe);
    let env_set = |var: &str| larp_hle::settings::env_chooses(std::env::var_os(var).as_deref());
    let file_has = |key: &str| {
        settings
            .as_deref()
            .is_some_and(|s| larp_hle::settings::title_value(s, key).is_some())
    };
    let set = plan(preset, env_set, file_has);
    for &(var, value) in &set {
        // SAFETY: at the start, before any thread of ours reads the
        // environment (as `run::menu_choices` sets the menu's choices).
        unsafe { std::env::set_var(var, value) };
    }
    let (stream_default, card_default) = preset.budgets();
    let stream = stream.or(stream_default);
    let card = card.or(card_default);
    let memory_text = memory.map_or_else(
        || "memory unknown".to_owned(),
        |m| format!("{} MB of memory", m >> 20),
    );
    println!(
        "settings       mac preset: {} ({}{}){}",
        preset.name(),
        if macos {
            "macOS host, "
        } else {
            "chosen by LARP_MAC_PRESET, "
        },
        memory_text,
        if set.is_empty() {
            "; nothing to set, every option was chosen elsewhere".to_owned()
        } else {
            format!(
                ": {}",
                set.iter()
                    .map(|(var, value)| format!("{var}={value}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }
    );
    if stream_default.is_some() || card_default.is_some() {
        let mb = |v: Option<u64>| v.map_or_else(|| "default".to_owned(), |v| format!("{v} MB"));
        println!(
            "settings       mac preset: stream budget {}, card budget {}",
            mb(stream),
            mb(card)
        );
    }
    (stream, card)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn the_preset_variable_takes_names_auto_and_off() {
        assert_eq!(ask_from(None), Ask::Auto);
        assert_eq!(ask_from(Some("  ")), Ask::Auto);
        assert_eq!(ask_from(Some("AUTO")), Ask::Auto);
        assert_eq!(ask_from(Some("off")), Ask::Off);
        assert_eq!(ask_from(Some("0")), Ask::Off);
        assert_eq!(ask_from(Some("min")), Ask::Preset(Preset::Min));
        assert_eq!(ask_from(Some("Mac-Mid")), Ask::Preset(Preset::Mid));
        assert_eq!(ask_from(Some("high")), Ask::Preset(Preset::High));
        assert_eq!(ask_from(Some("ultra")), Ask::Auto);
    }

    #[test]
    fn auto_is_by_memory_and_only_on_a_mac() {
        // An 8 GB M1 reports a little under 8 GiB.
        assert_eq!(
            chosen(Ask::Auto, true, Some(8 * GB - (300 << 20))),
            Some(Preset::Min)
        );
        assert_eq!(chosen(Ask::Auto, true, Some(16 * GB)), Some(Preset::Mid));
        assert_eq!(chosen(Ask::Auto, true, Some(24 * GB)), Some(Preset::High));
        assert_eq!(chosen(Ask::Auto, true, None), Some(Preset::Min));
        assert_eq!(chosen(Ask::Auto, false, Some(8 * GB)), None);
        assert_eq!(chosen(Ask::Off, true, Some(8 * GB)), None);
        assert_eq!(
            chosen(Ask::Preset(Preset::High), false, None),
            Some(Preset::High)
        );
    }

    #[test]
    fn the_min_preset_is_the_m1_target() {
        let set = plan(Preset::Min, |_| false, |_| false);
        for want in [
            ("LARP_RESOLUTION", "1920x1080"),
            ("LARP_FRAME_RATE", "24"),
            ("LARP_UPSCALER", "fsr"),
            ("LARP_UPSCALER_SCALE", "quality"),
            ("LARP_TEXTURE_DETAIL", "2"),
            ("LARP_CARD_COPIES_MB", "0"),
        ] {
            assert!(set.contains(&want), "{want:?} not in {set:?}");
        }
        assert!(!set.iter().any(|(var, _)| *var == "LARP_ALLOW_NO_RT"));
        assert_eq!(Preset::Min.budgets(), (Some(1200), Some(3072)));
    }

    #[test]
    fn a_choice_made_elsewhere_wins() {
        let set = plan(
            Preset::Min,
            |var| var == "LARP_FRAME_RATE" || var == "LARP_KEPT_MIPS_MB",
            |key| key == "texture_detail",
        );
        assert!(!set.iter().any(|(var, _)| matches!(
            *var,
            "LARP_FRAME_RATE" | "LARP_KEPT_MIPS_MB" | "LARP_TEXTURE_DETAIL"
        )));
        assert!(set.contains(&("LARP_RESOLUTION", "1920x1080")));
        let native = plan(Preset::Min, |var| var == "LARP_NATIVE_OUTPUT", |_| false);
        assert!(!native.iter().any(|(var, _)| *var == "LARP_RESOLUTION"));
    }

    #[test]
    fn every_title_option_names_a_real_setting() {
        for preset in [Preset::Min, Preset::Mid, Preset::High] {
            for (key, var, _) in preset.title_options() {
                let setting = larp_game::settings::SETTINGS
                    .iter()
                    .find(|s| s.key == *key)
                    .unwrap_or_else(|| panic!("{key}: no such setting"));
                assert_eq!(setting.env, Some(*var), "{key}");
            }
        }
    }
}
