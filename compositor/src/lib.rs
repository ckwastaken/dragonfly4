pub mod config;
mod crt;
mod input;
mod keys;
mod output;
mod signals;
mod state;
mod wallpaper;
mod wm;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use config::Config;
use signals::SignalPipe;
use state::Compositor;
use wallpaper::TileImage;
use std::sync::mpsc::*;

pub fn run(cfg: Config, tx: Sender<Result<String, String>>) -> Result<(), String> {
    match env::var("FLY_PRINT_COMPOSITOR_LOGS") {
        Ok(val) => {
            wlr::init_logging::<fn(wlr::LogLevel, &str)>(cfg.log_level, None);
        },
        Err(e) => {
            println!("WLRoots logs are disabled.. enable them with ENV var FLY_PRINT_COMPOSITOR_LOGS=1")
        },
    }

    // SAFETY: called at startup on the main thread before any background thread
    // or wlroots backend is initialized.
    let resolved_backend = unsafe { cfg.configure_backend_env()? };

    let (maj, min) = wlr::wlroots_version();
    eprintln!(
        "[compositor] starting {} {} on wlroots {maj}.{min} | mode: {resolved_backend}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );

    let (_signal_pipe, signal_read_fd) = SignalPipe::install()?;

    let display = wlr::Display::new().map_err(|e| format!("Display::new failed: {e}"))?;
    let backend = wlr::Backend::autocreate(&display.event_loop()).map_err(|e| {
        format!(
            "Backend::autocreate failed in {resolved_backend} mode: {e}\n\
             Hint: For nested Wayland desktop mode, run with `--backend wayland` inside a Wayland session.\n\
                   For DRM bare-metal mode, run with `--backend drm` from a Linux TTY with seatd/logind access.\n\
                   For headless testing, run with `--backend headless`."
        )
    })?;

    let runtime = wlr::Runtime::new().map_err(|e| format!("Runtime::new failed: {e}"))?;
    runtime
        .init_graphics(&display, &backend)
        .map_err(|e| format!("Runtime::init_graphics failed: {e}"))?;

    // Core desktop protocols.
    runtime
        .create_xdg_shell(&display, 6)
        .map_err(|e| format!("create_xdg_shell failed: {e}"))?;
    runtime
        .create_xdg_decoration_manager(&display)
        .map_err(|e| format!("create_xdg_decoration_manager failed: {e}"))?;
    runtime
        .create_layer_shell(&display, 4)
        .map_err(|e| format!("create_layer_shell failed: {e}"))?;
    runtime
        .create_seat(&display, "seat0")
        .map_err(|e| format!("create_seat failed: {e}"))?;

    // Modern desktop UX protocols (best-effort where optional).
    let _ = runtime.create_cursor_shape_manager(&display);
    let _ = runtime.create_primary_selection_manager(&display);
    let _ = runtime.create_data_control_manager(&display);
    let _ = runtime.create_viewporter(&display);
    let _ = runtime.create_fractional_scale_manager(&display);
    let _ = runtime.create_single_pixel_buffer_manager(&display);
    let _ = runtime.create_xdg_output_manager(&display);
    let _ = runtime.create_output_manager(&display);
    let _ = runtime.create_power_manager(&display);
    let _ = runtime.create_gamma_control_manager(&display);
    let _ = runtime.create_screencopy_manager(&display);
    let _ = runtime.create_xdg_activation_manager(&display);
    let _ = runtime.create_relative_pointer_manager(&display);
    let _ = runtime.create_pointer_gestures_manager(&display);
    let _ = runtime.create_pointer_constraints_manager(&display);
    let _ = runtime.create_idle_notifier(&display);
    let _ = runtime.create_idle_inhibit_manager(&display);
    if runtime.create_presentation(&display, &backend).is_ok() {
        let _ = runtime.set_scene_presentation();
    }

    if cfg.xwayland {
        match runtime.create_xwayland(&display, true) {
            Ok(()) => {
                runtime.set_xwayland_seat();
                if let Some(name) = runtime.xwayland_display_name() {
                    eprintln!("[xwayland] reserved DISPLAY={name} (lazy)");
                }
            }
            Err(err) => {
                eprintln!("[xwayland] failed to initialize: {err}");
            }
        }
    }

    let signal_source = Some(runtime.add_fd(signal_read_fd, wlr::Interest::READABLE));

    let socket = display
        .add_socket_auto()
        .map_err(|e| format!("add_socket_auto failed (is XDG_RUNTIME_DIR set?): {e}"))?;
    eprintln!("[compositor] listening on WAYLAND_DISPLAY={socket}");

    println!("New wayland socket at: {}", socket); // WAYLAND_DISPLAY

    let _ = tx.send(Ok(socket.clone()));

    let wallpaper_tile = if cfg.no_background_image {
        None
    } else {
        let path = cfg
            .background_image
            .as_ref()
            .map(PathBuf::from)
            .or_else(TileImage::find_default_path);
        match path {
            Some(p) => match TileImage::load_png(&p) {
                Ok(img) => {
                    eprintln!(
                        "[compositor] loaded tiled background '{}' ({}x{})",
                        p.display(),
                        img.width,
                        img.height
                    );
                    Some(img)
                }
                Err(err) => {
                    eprintln!("[compositor] {err}; falling back to solid background");
                    None
                }
            },
            None => None,
        }
    };

    let startup_cmd = cfg.startup_cmd.clone();
    let mut compositor = Compositor::new(
        runtime.clone(),
        cfg,
        resolved_backend,
        socket,
        signal_source,
        wallpaper_tile,
    );

    if let Some(ref cmd) = startup_cmd {
        compositor.spawn_command(cmd);
    }

    backend
        .run_all(&display, &mut compositor, &runtime, wlr::Until::Stop)
        .map_err(|e| format!("compositor event loop error: {e}"))?;

    eprintln!("[compositor] exited cleanly");
    Ok(())
}


// reused in src/main.rs to start the DRM gui
/*

fn main() -> ExitCode {
    let cfg = match Config::parse_args(env::args()) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    match run(cfg) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
*/