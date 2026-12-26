//! `http.DetectContentType`, for files whose name does not tell the type.

/// Only this many bytes at the beginning count.
pub const SNIFF_LENGTH: usize = 512;

const HTML_TAGS: [&[u8]; 17] = [
    b"<!DOCTYPE HTML",
    b"<HTML",
    b"<HEAD",
    b"<SCRIPT",
    b"<IFRAME",
    b"<H1",
    b"<DIV",
    b"<FONT",
    b"<TABLE",
    b"<A",
    b"<STYLE",
    b"<TITLE",
    b"<B",
    b"<BODY",
    b"<BR",
    b"<P",
    b"<!--",
];

/// The first one counts. A `?` in the pattern of [`matches`] stands for any byte.
const SIGNATURES: [(&[u8], &str); 14] = [
    (b"%PDF-", "application/pdf"),
    (b"%!PS-Adobe-", "application/postscript"),
    (b"\xfe\xff??", "text/plain; charset=utf-16be"),
    (b"\xff\xfe??", "text/plain; charset=utf-16le"),
    (b"\xef\xbb\xbf?", "text/plain; charset=utf-8"),
    (b"\x00\x00\x01\x00", "image/x-icon"),
    (b"\x00\x00\x02\x00", "image/x-icon"),
    (b"BM", "image/bmp"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"RIFF????WEBPVP", "image/webp"),
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"FORM????AIFF", "audio/aiff"),
];

const MEDIA_SIGNATURES: [(&[u8], &str); 5] = [
    (b"ID3", "audio/mpeg"),
    (b"OggS\x00", "application/ogg"),
    (b"MThd\x00\x00\x00\x06", "audio/midi"),
    (b"RIFF????AVI ", "video/avi"),
    (b"RIFF????WAVE", "audio/wave"),
];

const LATER_SIGNATURES: [(&[u8], &str); 12] = [
    (b"\x1a\x45\xdf\xa3", "video/webm"),
    (
        b"??????????????????????????????????LP",
        "application/vnd.ms-fontobject",
    ),
    (b"\x00\x01\x00\x00", "font/ttf"),
    (b"OTTO", "font/otf"),
    (b"ttcf", "font/collection"),
    (b"wOFF", "font/woff"),
    (b"wOF2", "font/woff2"),
    (b"\x1f\x8b\x08", "application/x-gzip"),
    (b"PK\x03\x04", "application/zip"),
    (b"Rar!\x1a\x07\x00", "application/x-rar-compressed"),
    (b"Rar!\x1a\x07\x01\x00", "application/x-rar-compressed"),
    (b"\x00asm", "application/wasm"),
];

pub fn detect_content_type(content: &[u8]) -> &'static str {
    let content = &content[..content.len().min(SNIFF_LENGTH)];
    let start = content.iter().position(|c| !b"\t\n\x0c\r ".contains(c));
    let text = &content[start.unwrap_or(content.len())..];
    if HTML_TAGS.iter().any(|tag| is_tag(text, tag)) {
        return "text/html; charset=utf-8";
    }
    if text.starts_with(b"<?xml") {
        return "text/xml; charset=utf-8";
    }
    let find = |signatures: &[(&[u8], &'static str)]| {
        let mut signatures = signatures.iter();
        let found = signatures.find(|(pattern, _)| matches(content, pattern));
        found.map(|(_, content_type)| *content_type)
    };
    find(&SIGNATURES)
        .or_else(|| find(&MEDIA_SIGNATURES))
        .or_else(|| is_mp4(content).then_some("video/mp4"))
        .or_else(|| find(&LATER_SIGNATURES))
        .unwrap_or(if text.iter().any(|c| is_binary(*c)) {
            "application/octet-stream"
        } else {
            "text/plain; charset=utf-8"
        })
}

fn matches(content: &[u8], pattern: &[u8]) -> bool {
    content.len() >= pattern.len()
        && pattern
            .iter()
            .zip(content)
            .all(|(expected, c)| *expected == b'?' || expected == c)
}

fn is_tag(text: &[u8], tag: &[u8]) -> bool {
    let Some((name, rest)) = text.split_at_checked(tag.len()) else {
        return false;
    };
    name.eq_ignore_ascii_case(tag) && matches!(rest.first(), Some(b' ' | b'>'))
}

fn is_mp4(content: &[u8]) -> bool {
    let Some(size) = content.first_chunk() else {
        return false;
    };
    let size = u32::from_be_bytes(*size) as usize;
    if content.len() < 12 || content.len() < size || !size.is_multiple_of(4) {
        return false;
    }
    let brands = content[..size].chunks(4).skip(2).enumerate();
    // The second one is a version number.
    let mut brands = brands.filter(|(i, _)| *i != 1);
    content[4..8] == *b"ftyp" && brands.any(|(_, brand)| brand.starts_with(b"mp4"))
}

fn is_binary(c: u8) -> bool {
    matches!(c, 0..=0x08 | 0x0b | 0x0e..=0x1a | 0x1c..=0x1f)
}
