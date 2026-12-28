use std::fs;
use std::path::{Component, Path, PathBuf};
use gtk::gio;
use gtk::glib;
use webkit6::{URISchemeRequest, URISchemeResponse};
use webkit6::soup::{MessageHeaders, MessageHeadersType};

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
            Err(_) => {
                println!("Not found -> {:?}", file_path);
                if (request.path().unwrap().to_string() == "/icon.png") {
                    send_response(request, 404, "image/svg+xml", br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#)
                } else {
                    send_response(request, 404, "text/plain", b"File not found")
                }
            },
        }
    }
}

fn send_response(request: &URISchemeRequest, status: u32, mime_type: &str, data: &[u8]) {
    let bytes = glib::Bytes::from(data);
    let stream = gio::MemoryInputStream::from_bytes(&bytes);

    let response = URISchemeResponse::new(&stream, data.len() as i64);
    response.set_status(status, None);
    response.set_content_type(mime_type);

    let headers = MessageHeaders::new(MessageHeadersType::Response);

    headers.append(
        "Content-Security-Policy",
        "default-src * 'unsafe-inline' data: blob: filesystem: system-data:;",
    );

    // Enforce ACAO: allow only itself (pkg://) and HTTPS
    headers.append("Access-Control-Allow-Origin", "pkg://");

    response.set_http_headers(headers);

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
        // Text & Web
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8", // RFC 9239 standard
        Some("ts" | "mts") => "text/typescript; charset=utf-8",
        Some("txt" | "log") => "text/plain; charset=utf-8",
        Some("md" | "markdown") => "text/markdown; charset=utf-8",
        Some("csv") => "text/csv; charset=utf-8",
        Some("xml") => "application/xml",
        Some("json") => "application/json",
        Some("map") => "application/json", // Source maps
        Some("webmanifest") => "application/manifest+json",
        Some("wasm") => "application/wasm",

        // Images
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("bmp") => "image/bmp",
        Some("tiff" | "tif") => "image/tiff",

        // Fonts
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("eot") => "application/vnd.ms-fontobject",

        // Audio & Video
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("flac") => "audio/flac",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("avi") => "video/x-msvideo",

        // Documents & Archives
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("gz" | "tgz") => "application/gzip",
        Some("tar") => "application/x-tar",
        Some("7z") => "application/x-7z-compressed",
        Some("rar") => "application/vnd.rar",

        // Fallback
        _ => "application/octet-stream",
    }
}