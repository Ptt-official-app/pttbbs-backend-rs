use super::dbcs::Lines;
use super::utils::index;
use crate::gocompat::Slice;
use crate::gocompat::strconv::atoi;
use crate::types::{Color, ColorMap, DEFAULT_COLOR, Rune};

const COLOR_START: &[u8] = b"\x1b[";

pub(super) fn dbcs_to_utf8(content_dbcs: &[u8]) -> Lines {
    if content_dbcs.is_empty() {
        return Slice::nil();
    }

    let content_dbcs = content_dbcs.strip_suffix(b"\n").unwrap_or(content_dbcs);
    let mut color0 = DEFAULT_COLOR;
    content_dbcs
        .split(|c| *c == b'\n')
        .map(|line| {
            let (line, new_color) = dbcs_to_utf8_per_line(line, color0);
            color0 = new_color;
            line
        })
        .collect()
}

fn new_rune(utf8: &[u8], dbcs_str: &[u8], color0: Color, color1: Color) -> Option<Rune> {
    Some(Rune {
        utf8: utf8.into(),
        dbcs_str: dbcs_str.into(),
        color0,
        color1,
        ..Rune::default()
    })
}

/// Separates the colors of a line from its text. PttBBS writes a character whose halves have
/// different colors as `<color0><color1>c`, where the numbers of `color1` are above 100.
pub(super) fn dbcs_to_utf8_per_line(
    content_dbcs: &[u8],
    color0: Color,
) -> (Slice<Option<Rune>>, Color) {
    let mut color0 = Color {
        is_reset: false,
        ..color0
    };
    let mut line = Vec::new();

    // The next rune has its text from `start_idx`, and its colors from `full_start_idx`.
    let mut full_start_idx = 0;
    let mut start_idx = 0;
    let mut esc_idx = 0;
    while let Some(idx) = find_color_start(content_dbcs, esc_idx) {
        let Some(idx_m) = dbcs_to_utf8_per_line_index_m(content_dbcs, idx) else {
            esc_idx = idx + 1;
            continue;
        };

        if start_idx < idx {
            let utf8 = &content_dbcs[start_idx..idx];
            let dbcs_str = &content_dbcs[full_start_idx..idx];
            line.push(new_rune(utf8, dbcs_str, color0, color0));
            full_start_idx = idx;
        }

        let (new_color, is_color1) =
            dbcs_to_utf8_per_line_parse_color(&content_dbcs[idx..=idx_m], color0);
        let mut color1 = new_color;
        let mut text_idx = idx_m + 1;
        if !is_color1 {
            color0 = new_color;
            start_idx = text_idx;
            esc_idx = text_idx;
            if !content_dbcs[text_idx..].starts_with(COLOR_START) {
                continue;
            }
            let Some(idx_m) = dbcs_to_utf8_per_line_index_m(content_dbcs, text_idx) else {
                esc_idx = text_idx + 1;
                continue;
            };
            let (new_color, is_color1) =
                dbcs_to_utf8_per_line_parse_color(&content_dbcs[text_idx..=idx_m], color0);
            text_idx = idx_m + 1;
            if !is_color1 {
                color0 = new_color;
                start_idx = text_idx;
                esc_idx = text_idx;
                continue;
            }
            color1 = new_color;
        }

        let the_utf8 = dbcs_to_utf8_per_line_next_utf8(&content_dbcs[text_idx..]);
        let end = text_idx + the_utf8.len();
        let dbcs_str = &content_dbcs[full_start_idx..end];
        line.push(new_rune(the_utf8, dbcs_str, color0, color1));
        color0 = color1;
        start_idx = end;
        esc_idx = end;
        full_start_idx = end;
    }

    if full_start_idx < content_dbcs.len() {
        let utf8 = &content_dbcs[start_idx..];
        let dbcs_str = &content_dbcs[full_start_idx..];
        line.push(new_rune(utf8, dbcs_str, color0, color0));
    }

    (line.into(), color0)
}

fn find_color_start(content_dbcs: &[u8], start: usize) -> Option<usize> {
    let rest = content_dbcs.get(start..)?;
    let idx = index(rest, COLOR_START)?;
    Some(start + idx)
}

/// `color_dbcs` includes `\x1b[` and `m`. The color is the second one of a character if any of its
/// numbers is above 100.
pub(super) fn dbcs_to_utf8_per_line_parse_color(
    color_dbcs: &[u8],
    orig_color: Color,
) -> (Color, bool) {
    let codes = &color_dbcs[COLOR_START.len()..color_dbcs.len() - 1];
    let mut color = Color {
        is_reset: false,
        ..orig_color
    };
    let mut is_color1 = false;
    let mut is_already_foreground = false;
    for (idx, code) in codes.split(|c| *c == b';').enumerate() {
        if idx == 0 && code.is_empty() {
            color = DEFAULT_COLOR;
            continue;
        }
        let Some(mut code) = str::from_utf8(code).ok().and_then(|code| atoi(code).ok()) else {
            continue;
        };

        // https://github.com/ptt/pttbbs/blob/master/daemon/boardd/convert.c#L63
        if code > 100 {
            is_color1 = true;
            code -= 100;
            // XXX hack that sometimes fg/bg is presented only with 0~7
            if code < 10 {
                code += if is_already_foreground { 40 } else { 30 };
                is_already_foreground = true;
            } else if code < 20 {
                code -= 10;
            }
        }

        match code {
            0 => color = DEFAULT_COLOR,
            1 => color.highlight = true,
            5 => color.blink = true,
            30..=37 => {
                color.foreground = ColorMap(code as i8);
                is_already_foreground = true;
            }
            40..=47 => color.background = ColorMap(code as i8),
            _ => tracing::warn!("invalid color-code: {code}: {}", color_dbcs.escape_ascii()),
        }
    }
    (color, is_color1)
}

/// The position of the `m` that ends the color at `idx`. None if it is not a color.
pub(super) fn dbcs_to_utf8_per_line_index_m(content_dbcs: &[u8], idx: usize) -> Option<usize> {
    let start = idx + COLOR_START.len();
    let is_code = |c: &u8| c.is_ascii_digit() || *c == b';';
    let len = content_dbcs[start..].iter().position(|c| !is_code(c))?;
    (content_dbcs[start + len] == b'm').then_some(start + len)
}

/// The next character, if it is not the start of another color. An invalid byte counts as one.
pub(super) fn dbcs_to_utf8_per_line_next_utf8(content_dbcs: &[u8]) -> &[u8] {
    if content_dbcs.is_empty() {
        return content_dbcs;
    }
    if content_dbcs.starts_with(COLOR_START)
        && dbcs_to_utf8_per_line_index_m(content_dbcs, 0).is_some()
    {
        return &[];
    }

    // A chunk runs up to the next invalid byte, and a character has at most four bytes.
    let next = &content_dbcs[..content_dbcs.len().min(4)];
    let first_char = next
        .utf8_chunks()
        .next()
        .and_then(|chunk| chunk.valid().chars().next());
    &content_dbcs[..first_char.map_or(1, char::len_utf8)]
}
