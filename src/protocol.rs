use std::path::{Component, Path, PathBuf};
use gtk::gio;
use gtk::glib;
use webkit6::{URISchemeRequest, URISchemeResponse};

/// Returns a URI scheme handler closure configured with a base folder for `.app` subdomains.
pub fn create_app_scheme_handler(base_dir: impl AsRef<Path>) -> impl Fn(&URISchemeRequest) + 'static {
    let base_dir = base_dir.as_ref().to_path_buf();

    move |request: &URISchemeRequest| {
        let Some(uri_str) = request.uri() else {
            return send_response(request, 400, "text/plain", b"Missing URI");
        };

        let Ok(parsed) = glib::Uri::parse(&uri_str, glib::UriFlags::NONE) else {
            return send_response(request, 400, "text/plain", b"Invalid URI");
        };

        // Extract subdomain folder: "example.app" -> "example"
        let host = parsed.host().unwrap_or_default();
        let Some(domain_folder) = host.strip_suffix(".app") else {
            return send_response(request, 404, "text/plain", b"Host must end with .app");
        };

        if domain_folder.is_empty() || domain_folder.contains(['/', '\\', '.']) {
            return send_response(request, 400, "text/plain", b"Invalid domain name");
        }

        // Default "/" to "index.html"
        let raw_path = parsed.path();
        let rel_path = match raw_path.as_str() {
            "" | "/" => "index.html",
            p => p.trim_start_matches('/'),
        };

        // Safely resolve path inside ./<base_dir>/<domain_folder>/
        let domain_root = base_dir.join(domain_folder);
        let Some(file_path) = safe_join(&domain_root, rel_path) else {
            return send_response(request, 403, "text/plain", b"Forbidden path");
        };

        match std::fs::read(&file_path) {
            Ok(data) => send_response(request, 200, guess_mime(&file_path), &data),
            Err(_) => send_response(request, 404, "text/plain", b"File not found"),
        }
    }
}

fn send_response(request: &URISchemeRequest, status: u32, mime_type: &str, data: &[u8]) {
    let bytes = glib::Bytes::from(data);
    let stream = gio::MemoryInputStream::from_bytes(&bytes);

    let response = URISchemeResponse::new(&stream, data.len() as i64);
    response.set_status(status, None);
    response.set_content_type(mime_type);

    request.finish_with_response(&response);
}

fn safe_join(root: &Path, req_path: &str) -> Option<PathBuf> {
    let mut full = root.to_path_buf();
    for component in Path::new(req_path).components() {
        match component {
            Component::Normal(part) => full.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(full)
}

fn guess_mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}