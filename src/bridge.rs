use crate::toast;
use gio::Application;
use webkit6::prelude::*;
use webkit6::{
    javascriptcore, UserContentInjectedFrames, UserContentManager, UserScript,
    UserScriptInjectionTime,
};

pub fn create_user_content_manager() -> UserContentManager {
    let ucm = UserContentManager::new();

    // 1. Connect the message handler before registering it
    ucm.connect_script_message_with_reply_received(
        Some("rustBridge"),

        |_ucm, js_value, reply| {
            let payload = js_value.to_str();
            println!("{}", payload);

            match dispatch_rust_fn(&payload) {
                Ok(result_str) => {
                    if let Some(ctx) = js_value.context() {
                        // Use from_str instead of from_json since we are returning plain strings
                        let ret_val = javascriptcore::Value::new_string(&ctx, Some(&result_str));
                        reply.return_value(&ret_val);
                    } else {
                        reply.return_error_message("Missing JavaScript context");
                    }
                }
                Err(err) => {
                    reply.return_error_message(&err);
                }
            }

            true
        },
    );

    // 2. Register the handler name
    ucm.register_script_message_handler_with_reply("rustBridge", None);

    // 3. Inject the JS wrapper API using comma-separated strings
    let bridge_js = r#"
        window.f = {
            invoke: (fn, ...args) => {
                const payload = [fn, ...args].join(",");
                return window.webkit.messageHandlers.rustBridge.postMessage(payload);
            },
            greet: (name) => window.f.invoke("greet", name),
            toast: (msg) => window.f.invoke("toast", msg),
            example: (name) => window.f.invoke("example", name),
        };

        window.fly = window.f;
    "#;

    let script = UserScript::new(
        bridge_js,
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    );
    ucm.add_script(&script);

    ucm
}

fn dispatch_rust_fn(payload: &str) -> Result<String, String> {
    let app = gio::Application::default()
        .and_downcast::<gtk::Application>()
        .expect("Application must be initialized");

    // Split on the first comma to get (fn_name, rest_of_args)
    // If there are no args (e.g., "ping"), args defaults to ""
    let (func, raw_args) = payload.split_once(',').unwrap_or((payload, ""));

    match func {
        "toast" => {
            let parts: Vec<&str> = raw_args.split(',').collect();
            toast::show(&app, parts[0], 2);
            println!("{}", parts[0]);
            Ok(format!("new toast: {}", raw_args))
        }

        "greet" => {
            Ok(format!("Hello, {}!", raw_args))
        }

        // Example handling multiple comma-separated arguments (e.g., "add,5,10")
        "add" => {
            let parts: Vec<&str> = raw_args.split(',').collect();
            if parts.len() != 2 {
                return Err("Expected 2 arguments for 'add'".to_string());
            }
            Ok(format!("Got args: {} and {}", parts[0], parts[1]))
        }

        unknown => Err(format!("Unknown function: '{}'", unknown)),
    }
}
