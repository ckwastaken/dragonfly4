# wlr-compisitor

A Wayland compositor written in Rust using the safe [`wlr`](https://crates.io/crates/wlr) (`0.20`) bindings to `wlroots-0.20`, supporting both **Wayland nested desktop** mode and **DRM/KMS bare-metal** mode (plus a **headless** mode for testing).

## Build

Requires `wlroots-0.20`, `wayland-server`, `libinput`, `xkbcommon`, and `pixman-1` development libraries.

```bash
cargo build --release
```

## Running

### 1. Auto Mode (Default)
Automatically selects **Wayland nested desktop** when `WAYLAND_DISPLAY` is set, or **DRM bare-metal** when launched from a Linux virtual terminal:

```bash
cargo run --release
```

### 2. Wayland Nested Desktop Mode
Runs inside an existing Wayland desktop (KDE Plasma, GNOME, Sway, Hyprland, etc.) in a nested window:

```bash
cargo run --release -- --backend wayland --width 1280 --height 720 --startup foot
```

Or launch apps against the printed `WAYLAND_DISPLAY` socket from another terminal:

```bash
WAYLAND_DISPLAY=wayland-2 foot
```

Multiple nested outputs are supported via `--outputs 2`.

### 3. DRM / KMS Bare-Metal Mode
Switch to a free Linux TTY (e.g. `Ctrl+Alt+F3`) with `systemd-logind` or `seatd` running:

```bash
./target/release/wlr-compisitor --backend drm --startup foot
```

Optional DRM flags:
- `--drm-devices /dev/dri/card0:/dev/dri/card1`
- `--width 1920 --height 1080 --refresh 60` (defaults to each monitor's native preferred mode)
- `--scale 1.5` / `--transform 90`
- `--xwayland` (enables lazy XWayland for X11 apps)

### 4. Headless Mode (Testing / CI)

```bash
./target/release/wlr-compisitor --backend headless --width 1280 --height 720
```

## Keybindings

| Shortcut | Action |
|---|---|
| `Super + Return` | Launch terminal (`$TERMINAL`, `foot`, `alacritty`, `kitty`, `weston-terminal`, etc.) |
| `Super + Q` | Close focused window |
| `Super + Tab` / `Alt + Tab` / `Alt + F1` | Cycle window focus |
| `Super + F` | Toggle fullscreen |
| `Super + M` / `Super + Up` | Toggle maximize |
| `Super + Left` / `Super + Right` | Snap window to left / right half |
| `Super + Down` | Restore floating window geometry |
| `Super + Left-Drag` | Interactive window move |
| `Super + Right-Drag` | Interactive window resize (nearest corner) |
| `Power button` / `Super + Shift + P` | Put display to sleep (CRT turn-off animation; press any key/button to wake) |
| `Super + Shift + Q` / `Alt + Escape` / `Ctrl + Alt + Backspace` | Exit compositor cleanly |

## Supported Wayland Protocols

- `wl_compositor` v6, `wl_subcompositor`, `wl_shm`, `linux-dmabuf-v1`, `wl_data_device_manager`
- `xdg-shell` v6 (toplevels, popups, interactive move/resize, maximize, fullscreen, tiling)
- `xdg-decoration-unstable-v1` (server-side borders by default; `--csd` to prefer client-side)
- `wlr-layer-shell-unstable-v1` (panels, wallpapers, launchers, exclusive zones)
- `wlr-output-management-unstable-v1` (`wlr-randr`), `wlr-output-power-management-unstable-v1` (DPMS), `wlr-gamma-control-unstable-v1`, `wlr-screencopy-unstable-v1`
- `cursor-shape-v1`, `primary-selection-v1`, `wlr-data-control-v1`, `xdg-activation-v1`, `xdg-output-v1`
- `viewporter`, `fractional-scale-v1`, `single-pixel-buffer-v1`, `presentation-time`
- `relative-pointer-v1`, `pointer-gestures-v1`, `pointer-constraints-v1`, `ext-idle-notify-v1`, `idle-inhibit-v1`
- Optional XWayland (`--xwayland`)
