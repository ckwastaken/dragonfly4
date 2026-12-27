use std::collections::HashMap;
use std::env;
use std::process::{Command, Stdio};

use crate::config::{Config, ResolvedBackend};
use crate::crt::{CrtAnimator, DisplayPower};
use crate::signals::SignalPipe;
use crate::wallpaper::TileImage;

/// Deep slate desktop backdrop color (premultiplied RGBA).
pub const DESKTOP_BG: [f32; 4] = [0.09, 0.11, 0.15, 1.0];
/// Accent border for the currently focused toplevel window.
pub const BORDER_FOCUSED: [f32; 4] = [0.32, 0.58, 0.89, 1.0];
/// Subtle border for unfocused toplevel windows.
pub const BORDER_UNFOCUSED: [f32; 4] = [0.22, 0.25, 0.31, 1.0];
/// Width of compositor-drawn server-side window borders (in logical px).
pub const BORDER_WIDTH: i32 = 2;

/// Minimum window dimensions during interactive resize.
pub const MIN_WINDOW_WIDTH: i32 = 160;
pub const MIN_WINDOW_HEIGHT: i32 = 120;

/// Detected backend kind for an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Drm,
    Wayland,
    Headless,
    Other,
}

impl OutputKind {
    pub fn label(self) -> &'static str {
        match self {
            OutputKind::Drm => "DRM/KMS",
            OutputKind::Wayland => "Wayland-nested",
            OutputKind::Headless => "Headless",
            OutputKind::Other => "Other",
        }
    }
}

/// Scene node(s) backing an output's desktop wallpaper.
#[derive(Debug)]
pub enum OutputBackdrop {
    None,
    Solid(wlr::NodeId),
    TiledBuffer { id: wlr::BufferId, size: (i32, i32) },
}

/// Bookkeeping for a live `wlr::Output`.
#[derive(Debug)]
pub struct OutputRecord {
    pub name: String,
    pub kind: OutputKind,
    pub layout_box: wlr::Box2D,
    pub usable_box: wlr::Box2D,
    pub backdrop: OutputBackdrop,
}

/// Four compositor-drawn border rects parented inside a toplevel's scene tree.
#[derive(Debug, Clone, Copy)]
pub struct WindowBorders {
    pub top: wlr::RectId,
    pub bottom: wlr::RectId,
    pub left: wlr::RectId,
    pub right: wlr::RectId,
}

/// Bookkeeping for an `xdg_toplevel` window.
#[derive(Debug)]
pub struct WindowRecord {
    pub title: String,
    pub app_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub restore_box: Option<wlr::Box2D>,
    pub maximized: bool,
    pub fullscreen: bool,
    pub tiled: wlr::Edges,
    pub mapped: bool,
    pub borders: Option<WindowBorders>,
}

/// Bookkeeping for a `wlr-layer-shell` surface (panels, wallpapers, launchers).
#[derive(Debug)]
pub struct LayerRecord {
    pub id: wlr::LayerSurfaceId,
    pub output: Option<wlr::OutputId>,
    pub layer: wlr::Layer,
    pub anchor: wlr::Anchor,
    pub exclusive_zone: i32,
    pub margin: wlr::LayerMargin,
    pub desired_size: (u32, u32),
    pub configured_size: (u32, u32),
    pub wants_keyboard: bool,
    pub mapped: bool,
}

/// Active interactive pointer grab (move or resize).
#[derive(Debug, Clone, Copy, Default)]
pub enum GrabMode {
    #[default]
    None,
    Move {
        id: wlr::ToplevelId,
        /// Offset from cursor position to window origin at grab start.
        grab_dx: f64,
        grab_dy: f64,
    },
    Resize {
        id: wlr::ToplevelId,
        edges: wlr::Edges,
        start_cursor: (f64, f64),
        start_box: wlr::Box2D,
    },
}

/// Core compositor state passed to `wlr::Backend::run_all`.
pub struct Compositor {
    pub runtime: wlr::Runtime,
    pub config: Config,
    pub resolved_backend: ResolvedBackend,
    pub wayland_socket: String,
    pub xwayland_display: Option<String>,
    pub signal_source: Option<wlr::SourceId>,
    pub wallpaper_tile: Option<TileImage>,

    pub outputs: HashMap<wlr::OutputId, OutputRecord>,
    pub output_order: Vec<wlr::OutputId>,

    pub windows: HashMap<wlr::ToplevelId, WindowRecord>,
    /// Mapped toplevel stacking/focus order (last element is topmost/focused).
    pub focus_order: Vec<wlr::ToplevelId>,
    pub focused: Option<wlr::ToplevelId>,

    pub layers: HashMap<wlr::LayerSurfaceId, LayerRecord>,
    pub grab: GrabMode,
    pub cascade_step: i32,

    pub logo_held: bool,
    pub pointer_buttons_down: u32,
    pub display_power: DisplayPower,
    pub crt: CrtAnimator,
    pub quit: bool,
}

impl Compositor {
    pub fn new(
        runtime: wlr::Runtime,
        config: Config,
        resolved_backend: ResolvedBackend,
        wayland_socket: String,
        signal_source: Option<wlr::SourceId>,
        wallpaper_tile: Option<TileImage>,
    ) -> Self {
        Self {
            runtime,
            config,
            resolved_backend,
            wayland_socket,
            xwayland_display: None,
            signal_source,
            wallpaper_tile,
            outputs: HashMap::new(),
            output_order: Vec::new(),
            windows: HashMap::new(),
            focus_order: Vec::new(),
            focused: None,
            layers: HashMap::new(),
            grab: GrabMode::None,
            cascade_step: 0,
            logo_held: false,
            pointer_buttons_down: 0,
            display_power: DisplayPower::Awake,
            crt: CrtAnimator::default(),
            quit: false,
        }
    }

    /// Returns the output currently containing the pointer, or the primary output.
    pub fn active_output_id(&self) -> Option<wlr::OutputId> {
        let (cx, cy) = self.runtime.cursor_position();
        for &id in &self.output_order {
            if let Some(out) = self.outputs.get(&id)
                && out.layout_box.contains_point(cx, cy)
            {
                return Some(id);
            }
        }
        self.output_order.first().copied()
    }

    /// Full layout box of the active output (falling back to 1280x720 if none yet).
    pub fn active_output_box(&self) -> wlr::Box2D {
        self.active_output_id()
            .and_then(|id| self.outputs.get(&id))
            .map(|o| o.layout_box)
            .filter(|b| !b.empty())
            .unwrap_or_else(|| wlr::Box2D::new(0, 0, 1280, 720))
    }

    /// Usable work area of the active output (excluding layer-shell exclusive zones).
    pub fn active_usable_box(&self) -> wlr::Box2D {
        self.active_output_id()
            .and_then(|id| self.outputs.get(&id))
            .map(|o| o.usable_box)
            .filter(|b| !b.empty())
            .unwrap_or_else(|| self.active_output_box())
    }

    /// Spawn a shell command attached to this compositor's `WAYLAND_DISPLAY`.
    pub fn spawn_command(&self, cmd: &str) {
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(cmd)
            .env("WAYLAND_DISPLAY", &self.wayland_socket)
            .env("XDG_SESSION_TYPE", "wayland")
            .env("XDG_CURRENT_DESKTOP", "wlr-compisitor")
            .stdin(Stdio::null());

        if let Some(ref xdisp) = self.xwayland_display {
            command.env("DISPLAY", xdisp);
        } else {
            command.env_remove("DISPLAY");
        }

        match command.spawn() {
            Ok(child) => {
                eprintln!("[compositor] spawned '{cmd}' (pid {})", child.id());
            }
            Err(err) => {
                eprintln!("[compositor] failed to spawn '{cmd}': {err}");
            }
        }
    }

    /// Launch a Wayland-capable terminal emulator.
    pub fn spawn_terminal(&self) {
        if let Ok(term) = env::var("TERMINAL")
            && !term.trim().is_empty()
        {
            self.spawn_command(&term);
            return;
        }

        let candidates = [
            "foot",
            "alacritty",
            "kitty",
            "wezterm",
            "ghostty",
            "konsole",
            "gnome-terminal",
            "weston-terminal",
            "xterm",
        ];

        for bin in candidates {
            if command_exists(bin) {
                self.spawn_command(bin);
                return;
            }
        }

        eprintln!(
            "[compositor] no terminal found in PATH (tried $TERMINAL and {:?})",
            candidates
        );
    }
}

fn command_exists(name: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

impl wlr::FdHandler for Compositor {
    fn fd_ready(
        &mut self,
        source: wlr::SourceId,
        fd: std::os::fd::BorrowedFd<'_>,
        _readiness: wlr::Readiness,
    ) {
        if self.signal_source == Some(source) {
            if let Some(sig) = SignalPipe::drain(fd) {
                eprintln!("[compositor] received signal {sig}, shutting down cleanly");
            }
            self.quit = true;
        }
    }
}

impl wlr::LoopHandler for Compositor {
    fn should_stop(&mut self) -> bool {
        self.quit
    }
}
