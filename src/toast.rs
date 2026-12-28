use gtk::cairo;
use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, CssProvider, Label, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::time::Duration;

thread_local! {
    static ACTIVE_TOAST: RefCell<Option<Window>> = const { RefCell::new(None) };
    static CSS_LOADED: Cell<bool> = const { Cell::new(false) };
}

fn ensure_css() {
    CSS_LOADED.with(|loaded| {
        if loaded.get() {
            return;
        }
        let provider = CssProvider::new();
        provider.load_from_data(
            "
            window.toast-window {
                background-color: transparent;
            }
            .toast {
                background-color: rgba(28, 28, 30, 0.5);
                color: #ffffff;
                padding: 12px 24px;
                border-radius: 2px;
                font-size: 16px;
                font-weight: 600;
                box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
                opacity: 0;
                transform: translateY(100px);
                transition: opacity 200ms ease-in-out, transform 200ms;
            }
            .toast.visible {
                opacity: 1;
                transform: translateY(0px);
            }
            ",
        );

        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            loaded.set(true);
        }
    });
}

/// Displays a toast anchored to the bottom-center of the screen.
pub fn show(app: &Application, message: &str, duration_secs: u64) {
    if !gtk4_layer_shell::is_supported() {
        eprintln!("[Toast fallback] {message}");
        return;
    }

    ensure_css();

    // Replace any currently visible toast
    ACTIVE_TOAST.with(|cell| {
        if let Some(old_win) = cell.borrow_mut().take() {
            old_win.close();
        }
    });

    let toast_win = Window::builder()
        .application(app)
        .decorated(false)
        .can_focus(false)
        .focusable(false)
        .build();

    toast_win.add_css_class("toast-window");

    // Configure Wayland Layer Shell
    toast_win.init_layer_shell();
    toast_win.set_namespace(Option::from("toast"));
    toast_win.set_layer(Layer::Overlay);
    toast_win.set_keyboard_mode(KeyboardMode::None);
    toast_win.set_anchor(Edge::Bottom, true);
    toast_win.set_margin(Edge::Bottom, 56);
    toast_win.set_exclusive_zone(-1);

    // Make click-through so mouse clicks pass underneath
    toast_win.connect_realize(|win| {
        if let Some(surface) = win.surface() {
            let empty_region = cairo::Region::create();
            surface.set_input_region(Option::from(&empty_region));
        }
    });

    let label = Label::new(Some(message));
    label.add_css_class("toast");
    toast_win.set_child(Some(&label));

    ACTIVE_TOAST.with(|cell| {
        *cell.borrow_mut() = Some(toast_win.clone());
    });

    toast_win.present();

    // Trigger fade-in
    let label_in = label.clone();
    glib::idle_add_local_once(move || {
        label_in.add_css_class("visible");
    });

    // Trigger fade-out and close
    let win_out = toast_win.clone();
    let label_out = label.clone();
    glib::timeout_add_local_once(Duration::from_secs(duration_secs), move || {
        label_out.remove_css_class("visible");

        glib::timeout_add_local_once(Duration::from_millis(250), move || {
            ACTIVE_TOAST.with(|cell| {
                if cell.borrow().as_ref() == Some(&win_out) {
                    cell.borrow_mut().take();
                }
            });
            win_out.close();
        });
    });
}
