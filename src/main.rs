use std::path::{Path, PathBuf};
use gtk::*;
use webkit6::prelude::*;
use webkit6::{WebContext, WebView};
use compositor;
use compositor::config::Config;
use compositor::run;
use std::{env, fs, io, thread};
use std::time::Duration;
use std::sync::mpsc;
use url::Url;
use const_format::concatcp;
use webkit6::ffi::WebKitSettings;

mod toast;
mod bridge;
pub mod protocol;
pub mod wallpaper;

fn main() {
    unsafe {
        std::env::set_var("GDK_BACKEND", "wayland"); // no X11 PLEASE
    }

    let cfg = match Config::parse_args(std::env::args()) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return,
        Err(err) => {
            eprintln!("error: {err}");
            return;
        }
    };

    let (tx, rx) = mpsc::channel::<Result<String, String>>();

    let handle = thread::spawn(move || {
        match run(cfg, tx) {
            Ok(()) => {
                println!("COMPOSITOR UP!");
            },
            Err(err) => {
                eprintln!("error: {err}");
            }
        }
    });

    let socket = rx.recv().unwrap().unwrap();
    println!("Display: {socket}");

    unsafe { std::env::set_var("WAYLAND_DISPLAY", socket); }

    //thread::sleep(Duration::from_secs(2));

    let app = Application::builder()
        .application_id("me.fly.flygui")
        .build();


    app.connect_activate(|app| {
        wallpaper::init(app);
        let context = WebContext::default().expect("Failed to get default WebContext");

        // 1. Optional: Allow fetch(), XHR, and secure-context Web APIs on "app://"
        if let Some(security_manager) = context.security_manager() {
            security_manager.register_uri_scheme_as_secure("pkg");
            security_manager.register_uri_scheme_as_cors_enabled("pkg");
        }

        // 2. Register the custom "app://" protocol
        context.register_uri_scheme("pkg", protocol::create_app_scheme_handler("resources/fly_root/Applications"));

        let window = ApplicationWindow::builder()
            .application(app)
            .title("WebKit output")
            .default_width(1200)
            .default_height(800)
            .decorated(false)
            .fullscreened(true)
            .build();

        let provider = CssProvider::new();
        // Note: `load_from_string` is used in GTK 4.12+ (replaces deprecated `load_from_data`)
        provider.load_from_path("resources/windows.css");

        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("Could not connect to a display."),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        toast::show(&app.clone(), "Link copied!", 3);

        let ucm = bridge::create_user_content_manager();

        let settings = webkit6::Settings::new();

        settings.set_enable_developer_extras(true);
        settings.set_enable_webgl(true);
        settings.set_default_font_size(16);
        settings.set_user_agent(Some("MyCustomBrowser/1.0"));
        settings.set_enable_smooth_scrolling(true);
        settings.set_javascript_can_access_clipboard(false);

        let webview = webkit6::WebView::builder()
            .user_content_manager(&ucm)
            .settings(&settings)
            .build();

        webview.set_background_color(&gdk::RGBA::TRANSPARENT);

        /*
        let prefix = "file://";
        let suffix = "/resources/fly_root/Applications/Home/index.html";

        let cwd = env::current_dir().unwrap();
        let result = format!("{prefix}{}{suffix}", cwd.display());

        println!("{}", result);

        webview.load_uri(result.as_str());
        */

        webview.load_uri("pkg://Home.app/index.html");

        window.set_child(Some(&webview));
        window.present();
    });



    app.run_with_args(&Vec::<String>::new());
}




