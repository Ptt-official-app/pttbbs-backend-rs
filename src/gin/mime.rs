//! `mime.TypeByExtension`: a list in the program, and what the files of the system add to it.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::oidcop::op::media_type;

/// The first one that exists is read, and no other file.
pub(super) const GLOBS_FILES: [&str; 2] =
    ["/usr/local/share/mime/globs2", "/usr/share/mime/globs2"];
const TYPES_FILES: [&str; 4] = [
    "/etc/mime.types",
    "/etc/apache2/mime.types",
    "/etc/apache/mime.types",
    "/etc/httpd/conf/mime.types",
];

const BUILTIN_TYPES: &[(&str, &str)] = &[
    (".ai", "application/postscript"),
    (".apk", "application/vnd.android.package-archive"),
    (".apng", "image/apng"),
    (".avif", "image/avif"),
    (".bin", "application/octet-stream"),
    (".bmp", "image/bmp"),
    (".com", "application/octet-stream"),
    (".css", "text/css; charset=utf-8"),
    (".csv", "text/csv; charset=utf-8"),
    (".doc", "application/msword"),
    (
        ".docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    (".ehtml", "text/html; charset=utf-8"),
    (".eml", "message/rfc822"),
    (".eps", "application/postscript"),
    (".exe", "application/octet-stream"),
    (".flac", "audio/flac"),
    (".gif", "image/gif"),
    (".gz", "application/gzip"),
    (".htm", "text/html; charset=utf-8"),
    (".html", "text/html; charset=utf-8"),
    (".ico", "image/vnd.microsoft.icon"),
    (".ics", "text/calendar; charset=utf-8"),
    (".jfif", "image/jpeg"),
    (".jpeg", "image/jpeg"),
    (".jpg", "image/jpeg"),
    (".js", "text/javascript; charset=utf-8"),
    (".json", "application/json"),
    (".m4a", "audio/mp4"),
    (".mjs", "text/javascript; charset=utf-8"),
    (".mp3", "audio/mpeg"),
    (".mp4", "video/mp4"),
    (".oga", "audio/ogg"),
    (".ogg", "audio/ogg"),
    (".ogv", "video/ogg"),
    (".opus", "audio/ogg"),
    (".pdf", "application/pdf"),
    (".pjp", "image/jpeg"),
    (".pjpeg", "image/jpeg"),
    (".png", "image/png"),
    (".ppt", "application/vnd.ms-powerpoint"),
    (
        ".pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    (".ps", "application/postscript"),
    (".rdf", "application/rdf+xml"),
    (".rtf", "application/rtf"),
    (".shtml", "text/html; charset=utf-8"),
    (".svg", "image/svg+xml"),
    (".text", "text/plain; charset=utf-8"),
    (".tif", "image/tiff"),
    (".tiff", "image/tiff"),
    (".txt", "text/plain; charset=utf-8"),
    (".vtt", "text/vtt; charset=utf-8"),
    (".wasm", "application/wasm"),
    (".wav", "audio/wav"),
    (".webm", "audio/webm"),
    (".webp", "image/webp"),
    (".xbl", "text/xml; charset=utf-8"),
    (".xbm", "image/x-xbitmap"),
    (".xht", "application/xhtml+xml"),
    (".xhtml", "application/xhtml+xml"),
    (".xls", "application/vnd.ms-excel"),
    (
        ".xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    (".xml", "text/xml; charset=utf-8"),
    (".xsl", "text/xml; charset=utf-8"),
    (".zip", "application/zip"),
];

static TYPES: LazyLock<Types> = LazyLock::new(|| {
    let mut types = Types::builtin();
    let globs = GLOBS_FILES.iter().find_map(|file| std::fs::read(file).ok());
    if let Some(globs) = globs {
        types.add_globs(&String::from_utf8_lossy(&globs));
        return types;
    }
    for file in TYPES_FILES {
        if let Ok(list) = std::fs::read(file) {
            types.add_list(&String::from_utf8_lossy(&list));
        }
    }
    types
});

/// The type for an extension such as `.js`.
pub fn type_by_extension(extension: &str) -> Option<&'static str> {
    TYPES.get(extension)
}

#[derive(Default)]
pub(super) struct Types {
    exact: HashMap<String, String>,
    lower_case: HashMap<String, String>,
}

impl Types {
    pub(super) fn builtin() -> Self {
        let mut types = Types::default();
        for (extension, content_type) in BUILTIN_TYPES {
            types.insert(extension, content_type.to_string());
        }
        types
    }

    pub(super) fn get(&self, extension: &str) -> Option<&str> {
        let found = self.exact.get(extension);
        let found = found.or_else(|| self.lower_case.get(&extension.to_lowercase()));
        found.map(String::as_str)
    }

    /// Lines such as `50:text/x-python:*.py`, those that count more first.
    pub(super) fn add_globs(&mut self, globs: &str) {
        for line in globs.lines().filter(|line| !line.starts_with('#')) {
            let fields: Vec<&str> = line.split(':').collect();
            let [weight, content_type, glob, ..] = fields[..] else {
                continue;
            };
            let Some(extension) = glob.strip_prefix('*') else {
                continue;
            };
            let is_extension = extension.starts_with('.')
                && extension.len() > 1
                && !extension.contains(['?', '*', '[']);
            if !weight.is_empty() && is_extension && !self.exact.contains_key(extension) {
                self.add(extension, content_type);
            }
        }
    }

    /// Lines such as `text/x-python py`.
    pub(super) fn add_list(&mut self, list: &str) {
        for line in list
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
        {
            let mut fields = line.split_whitespace();
            let Some(content_type) = fields.next() else {
                continue;
            };
            for extension in fields.take_while(|field| !field.starts_with('#')) {
                self.add(&format!(".{extension}"), content_type);
            }
        }
    }

    fn add(&mut self, extension: &str, content_type: &str) {
        let Ok((media_type, _)) = media_type::parse(content_type.as_bytes()) else {
            return;
        };
        let content_type = if content_type.starts_with("text/") {
            format!("{media_type}; charset=utf-8")
        } else {
            content_type.to_string()
        };
        self.insert(extension, content_type);
    }

    fn insert(&mut self, extension: &str, content_type: String) {
        let lower_case = extension.to_lowercase();
        self.exact
            .insert(extension.to_string(), content_type.clone());
        self.lower_case.insert(lower_case, content_type);
    }
}
