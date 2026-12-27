use std::env;
use std::fmt;

/// Requested backend mode for the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendMode {
    /// Use Wayland nested desktop if `WAYLAND_DISPLAY` is set, otherwise DRM bare-metal.
    Auto,
    /// Nested desktop window running inside an existing Wayland compositor.
    Wayland,
    /// Bare-metal DRM/KMS + libinput session on a Linux virtual terminal.
    Drm,
    /// Virtual headless backend (useful for automated tests and CI).
    Headless,
}

/// Concrete backend mode selected after environment inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedBackend {
    Wayland,
    Drm,
    Headless,
}

impl fmt::Display for ResolvedBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolvedBackend::Wayland => write!(f, "wayland (nested desktop)"),
            ResolvedBackend::Drm => write!(f, "drm+libinput (bare-metal KMS)"),
            ResolvedBackend::Headless => write!(f, "headless (virtual)"),
        }
    }
}

/// Parsed compositor configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub backend: BackendMode,
    /// Host `WAYLAND_DISPLAY` to connect to in nested Wayland mode.
    pub host_wayland_display: Option<String>,
    /// Colon-separated DRM device list (e.g. `/dev/dri/card0:/dev/dri/card1`).
    pub drm_devices: Option<String>,
    /// Number of outputs to request in Wayland nested or headless modes.
    pub outputs: u32,
    /// Optional explicit output width.
    pub width: Option<i32>,
    /// Optional explicit output height.
    pub height: Option<i32>,
    /// Optional refresh rate in mHz (used only with explicit width/height).
    pub refresh_mhz: i32,
    /// Optional output scale factor (e.g. `1.0`, `1.5`, `2.0`).
    pub scale: Option<f32>,
    /// Output transform (rotation/flip).
    pub transform: Option<wlr::Transform>,
    /// Optional command to launch once the Wayland socket is ready.
    pub startup_cmd: Option<String>,
    /// Enable XWayland support (lazy-started).
    pub xwayland: bool,
    /// Prefer client-side decorations instead of server-side borders.
    pub prefer_csd: bool,
    /// Optional explicit path to a PNG image tiled as the desktop background.
    pub background_image: Option<String>,
    /// Disable the tiled background image and use a solid color instead.
    pub no_background_image: bool,
    /// wlroots log verbosity.
    pub log_level: wlr::LogLevel,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            backend: BackendMode::Auto,
            host_wayland_display: None,
            drm_devices: None,
            outputs: 1,
            width: None,
            height: None,
            refresh_mhz: 0,
            scale: None,
            transform: None,
            startup_cmd: None,
            xwayland: false,
            prefer_csd: false,
            background_image: None,
            no_background_image: false,
            log_level: wlr::LogLevel::Info,
        }
    }
}

impl Config {
    pub fn parse_args<I>(args: I) -> Result<Option<Self>, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut cfg = Self::default();
        let mut iter = args.into_iter();
        let _prog = iter.next();

        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    print_help();
                    return Ok(None);
                }
                "-V" | "--version" => {
                    let (maj, min) = wlr::wlroots_version();
                    println!(
                        "{} {} (wlroots {maj}.{min})",
                        env!("CARGO_PKG_NAME"),
                        env!("CARGO_PKG_VERSION")
                    );
                    return Ok(None);
                }
                "-b" | "--backend" => {
                    let val = next_val(&mut iter, "--backend")?;
                    cfg.backend = match val.to_ascii_lowercase().as_str() {
                        "auto" => BackendMode::Auto,
                        "wayland" | "wl" | "nested" => BackendMode::Wayland,
                        "drm" | "kms" | "bare-metal" => BackendMode::Drm,
                        "headless" => BackendMode::Headless,
                        other => {
                            return Err(format!(
                                "unknown backend '{other}' (expected: auto, wayland, drm, headless)"
                            ));
                        }
                    };
                }
                "--wayland-display" => {
                    cfg.host_wayland_display = Some(next_val(&mut iter, "--wayland-display")?);
                }
                "--drm-devices" => {
                    cfg.drm_devices = Some(next_val(&mut iter, "--drm-devices")?);
                }
                "-o" | "--outputs" => {
                    let val = next_val(&mut iter, "--outputs")?;
                    let n: u32 = val
                        .parse()
                        .map_err(|_| format!("invalid --outputs value '{val}'"))?;
                    if n == 0 || n > 16 {
                        return Err("--outputs must be between 1 and 16".to_string());
                    }
                    cfg.outputs = n;
                }
                "--width" => {
                    let val = next_val(&mut iter, "--width")?;
                    let w: i32 = val
                        .parse()
                        .map_err(|_| format!("invalid --width value '{val}'"))?;
                    if w < 160 {
                        return Err("--width must be at least 160".to_string());
                    }
                    cfg.width = Some(w);
                }
                "--height" => {
                    let val = next_val(&mut iter, "--height")?;
                    let h: i32 = val
                        .parse()
                        .map_err(|_| format!("invalid --height value '{val}'"))?;
                    if h < 120 {
                        return Err("--height must be at least 120".to_string());
                    }
                    cfg.height = Some(h);
                }
                "--refresh" => {
                    let val = next_val(&mut iter, "--refresh")?;
                    let hz: f64 = val
                        .parse()
                        .map_err(|_| format!("invalid --refresh value '{val}'"))?;
                    if !(1.0..=1000.0).contains(&hz) {
                        return Err("--refresh must be in Hz between 1 and 1000".to_string());
                    }
                    cfg.refresh_mhz = (hz * 1000.0).round() as i32;
                }
                "--scale" => {
                    let val = next_val(&mut iter, "--scale")?;
                    let s: f32 = val
                        .parse()
                        .map_err(|_| format!("invalid --scale value '{val}'"))?;
                    if !(0.25..=8.0).contains(&s) {
                        return Err("--scale must be between 0.25 and 8.0".to_string());
                    }
                    cfg.scale = Some(s);
                }
                "--transform" => {
                    let val = next_val(&mut iter, "--transform")?;
                    cfg.transform = Some(match val.to_ascii_lowercase().as_str() {
                        "normal" | "0" => wlr::Transform::Normal,
                        "90" => wlr::Transform::R90,
                        "180" => wlr::Transform::R180,
                        "270" => wlr::Transform::R270,
                        "flipped" => wlr::Transform::Flipped,
                        "flipped-90" => wlr::Transform::Flipped90,
                        "flipped-180" => wlr::Transform::Flipped180,
                        "flipped-270" => wlr::Transform::Flipped270,
                        other => {
                            return Err(format!(
                                "invalid --transform '{other}' (expected normal, 90, 180, 270, flipped, flipped-90, flipped-180, flipped-270)"
                            ));
                        }
                    });
                }
                "-s" | "--startup" => {
                    cfg.startup_cmd = Some(next_val(&mut iter, "--startup")?);
                }
                "--xwayland" => {
                    cfg.xwayland = true;
                }
                "--csd" => {
                    cfg.prefer_csd = true;
                }
                "--background" => {
                    cfg.background_image = Some(next_val(&mut iter, "--background")?);
                }
                "--no-background" => {
                    cfg.no_background_image = true;
                }
                "--log-level" => {
                    let val = next_val(&mut iter, "--log-level")?;
                    cfg.log_level = match val.to_ascii_lowercase().as_str() {
                        "silent" => wlr::LogLevel::Silent,
                        "error" => wlr::LogLevel::Error,
                        "info" => wlr::LogLevel::Info,
                        "debug" => wlr::LogLevel::Debug,
                        other => {
                            return Err(format!(
                                "invalid --log-level '{other}' (expected silent, error, info, debug)"
                            ));
                        }
                    };
                }
                other => {
                    return Err(format!("unrecognized argument '{other}' (try --help)"));
                }
            }
        }

        if cfg.width.is_some() != cfg.height.is_some() {
            return Err("--width and --height must be specified together".to_string());
        }

        Ok(Some(cfg))
    }

    /// Resolve the effective backend mode and configure wlroots backend
    /// environment variables before `wlr::Backend::autocreate` runs.
    ///
    /// # Safety
    /// Must be called from `main` while the process is still single-threaded.
    pub unsafe fn configure_backend_env(&self) -> Result<ResolvedBackend, String> {
        let resolved = match self.backend {
            BackendMode::Wayland => ResolvedBackend::Wayland,
            BackendMode::Drm => ResolvedBackend::Drm,
            BackendMode::Headless => ResolvedBackend::Headless,
            BackendMode::Auto => {
                if self.host_wayland_display.is_some()
                    || env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
                {
                    ResolvedBackend::Wayland
                } else {
                    ResolvedBackend::Drm
                }
            }
        };

        match resolved {
            ResolvedBackend::Wayland => {
                if let Some(ref host_display) = self.host_wayland_display {
                    unsafe { env::set_var("WAYLAND_DISPLAY", host_display) };
                } else if env::var_os("WAYLAND_DISPLAY").is_none_or(|v| v.is_empty()) {
                    return Err(
                        "Wayland nested mode requires WAYLAND_DISPLAY to be set (or pass --wayland-display <socket>)"
                            .to_string(),
                    );
                }
                unsafe {
                    env::set_var("WLR_BACKENDS", "wayland");
                    env::set_var("WLR_WL_OUTPUTS", self.outputs.to_string());
                    env::remove_var("DISPLAY");
                }
            }
            ResolvedBackend::Drm => {
                unsafe {
                    env::set_var("WLR_BACKENDS", "drm,libinput");
                    if let Some(ref devices) = self.drm_devices {
                        env::set_var("WLR_DRM_DEVICES", devices);
                    }
                    // Ensure wlroots does not accidentally bind a nested X11/Wayland display
                    // when DRM bare-metal mode was explicitly chosen.
                    env::remove_var("WAYLAND_DISPLAY");
                    env::remove_var("DISPLAY");
                }
            }
            ResolvedBackend::Headless => {
                unsafe {
                    env::set_var("WLR_BACKENDS", "headless");
                    env::set_var("WLR_HEADLESS_OUTPUTS", self.outputs.to_string());
                    env::remove_var("WAYLAND_DISPLAY");
                    env::remove_var("DISPLAY");
                }
            }
        }

        Ok(resolved)
    }

    /// Return the desired initial resolution if explicitly set, or a default
    /// for nested/headless modes (`1280x720`). For DRM outputs, `None` tells
    /// the output handler to use the monitor's native preferred mode.
    pub fn requested_size(&self) -> Option<(i32, i32)> {
        match (self.width, self.height) {
            (Some(w), Some(h)) => Some((w, h)),
            _ => None,
        }
    }
}

fn next_val<I: Iterator<Item = String>>(iter: &mut I, flag: &str) -> Result<String, String> {
    iter.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn print_help() {
    println!(
        "\
wlr-compisitor — Wayland compositor in Rust (powered by the `wlr` crate / wlroots)

USAGE:
    wlr-compisitor [OPTIONS]

OPTIONS:
    -b, --backend <MODE>         Backend mode: auto (default), wayland, drm, headless
        --wayland-display <NAME> Host Wayland socket for nested desktop mode
        --drm-devices <PATHS>    Colon-separated DRM nodes (e.g. /dev/dri/card0)
    -o, --outputs <N>            Number of outputs in wayland/headless mode [default: 1]
        --width <PX>             Output width (must be paired with --height)
        --height <PX>            Output height (must be paired with --width)
        --refresh <HZ>           Refresh rate in Hz when setting explicit mode
        --scale <FACTOR>         Output HiDPI scale factor (e.g. 1.0, 1.5, 2.0)
        --transform <ROT>        Output transform: normal, 90, 180, 270, flipped*
    -s, --startup <CMD>          Shell command to spawn once compositor is listening
        --xwayland               Enable lazy XWayland support for X11 applications
        --csd                    Prefer client-side decorations over server-side borders
        --background <PNG>       PNG image to tile as desktop background [default: resources/tiledbackground.png]
        --no-background          Use solid desktop color instead of tiled background image
        --log-level <LEVEL>      wlroots log level: silent, error, info, debug
    -h, --help                   Show this help message
    -V, --version                Show version information

KEYBINDINGS:
    Super + Return               Launch terminal ($TERMINAL, foot, alacritty, kitty, weston-terminal)
    Super + Q                    Close focused window
    Super + Tab / Alt + Tab      Cycle focus to next window
    Super + F                    Toggle fullscreen
    Super + M                    Toggle maximize
    Super + Left / Right         Snap window to left / right half of output
    Super + Down                 Restore floating window geometry
    Super + Left-Drag            Move window interactively
    Super + Right-Drag           Resize window interactively
    Power button / Super+Shift+P Put display to sleep (CRT turn-off animation; press anything to wake)
    Super + Shift + Q            Exit compositor
    Alt + Escape                 Exit compositor
    Ctrl + Alt + Backspace       Exit compositor (emergency TTY exit)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Config>, String> {
        let mut full = vec!["wlr-compisitor".to_string()];
        full.extend(args.iter().map(|s| (*s).to_string()));
        Config::parse_args(full)
    }

    #[test]
    fn parses_wayland_and_drm_modes() {
        let wl = parse(&["--backend", "wayland", "--width", "1600", "--height", "900"])
            .unwrap()
            .unwrap();
        assert_eq!(wl.backend, BackendMode::Wayland);
        assert_eq!(wl.requested_size(), Some((1600, 900)));

        let drm = parse(&["-b", "drm", "--drm-devices", "/dev/dri/card0", "--scale", "2"])
            .unwrap()
            .unwrap();
        assert_eq!(drm.backend, BackendMode::Drm);
        assert_eq!(drm.drm_devices.as_deref(), Some("/dev/dri/card0"));
        assert_eq!(drm.scale, Some(2.0));
    }

    #[test]
    fn rejects_partial_dimensions() {
        assert!(parse(&["--width", "1280"]).is_err());
        assert!(parse(&["--height", "720"]).is_err());
    }
}
