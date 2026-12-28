use std::fs;
use std::path::{Component, Path, PathBuf};
use gtk::gio;
use gtk::glib;
use webkit6::{URISchemeRequest, URISchemeResponse};
use webkit6::soup::{MessageHeaders, MessageHeadersType};

pub fn create_app_scheme_handler() -> impl Fn(&URISchemeRequest) + 'static {
    move |request: &URISchemeRequest| {
        let uri = request.uri().unwrap_or_default();
        let path = request.path().unwrap_or_default();

        // Simple routing based on request path
        let (content, mime_type) = match path.as_str() {
        "/packages/available.json" => {

            let mut json = String::from("[");

            if let Ok(entries) = fs::read_dir("resources/fly_root/Applications") {
                for entry in entries.flatten() {
                    if let Ok(file_type) = entry.file_type() {
                        if file_type.is_dir() {
                            let folder_name = entry.file_name().to_string_lossy().into_owned();
                            let folder_name_escape = folder_name.replace(' ', "%20");
                            let push = format!(r#"{{ "id": "{folder_name}", "name": "{folder_name}", "icon": "pkg://{folder_name_escape}.app/icon.png" }},"#);
                            json.push_str(&*push);
                        }
                    }
                }
            }
            if json.pop().is_some() {
                json.push(']');
            }

            println!("Folder: {}", json.to_string());

            (json.to_string(), "application/json")
        },
        _ => (r#"{"status": "unknown"}"#.to_string(), "application/json"),
        };

        let bytes = glib::Bytes::from_owned(content.into_bytes());
        let stream = gio::MemoryInputStream::from_bytes(&bytes);

        let response = URISchemeResponse::new(&stream, bytes.len() as i64);
        response.set_status(200, Some("OK"));
        response.set_content_type("application/json; charset=utf-8");

        // 2. Build SoupMessageHeaders of type Response
        let headers = MessageHeaders::new(MessageHeadersType::Response);
        headers.append("Cache-Control", "no-cache");
        headers.append("Access-Control-Allow-Origin", "pkg://home.app");

        // 3. Attach headers and finish the request
        response.set_http_headers(headers);
        request.finish_with_response(&response);
    }
}