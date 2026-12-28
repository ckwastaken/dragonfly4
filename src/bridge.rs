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

            match dispatch_rust_fn(&payload) {
                Ok(json_result) => {
                    if let Some(ctx) = js_value.context() {
                        let ret_val = javascriptcore::Value::from_json(&ctx, &json_result);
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

    // 3. Inject the JS wrapper API at page load start
    let bridge_js = r#"
        window.rust = {
            invoke: (fn, args = {}) => {
                return window.webkit.messageHandlers.rustBridge.postMessage(
                    JSON.stringify({ fn, args })
                );
            },
            greet: (name) => window.rust.invoke("greet", { name }),
        };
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
    // Replace with serde_json deserialization for your actual functions
    if payload.contains("\"greet\"") {
        Ok(r#""Hello from Rust!""#.to_string())
    } else {
        Err(format!("Unknown function call: {}", payload))
    }
}
