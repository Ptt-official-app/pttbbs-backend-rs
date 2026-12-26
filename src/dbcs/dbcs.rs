use super::consts::DEFAULT_LINE_BYTES;
use super::state::{DBCS_STATE_LEAD, DBCS_STATE_NONE, DBCS_STATE_TAIL};
use super::utils::index_byte;
use crate::gocompat::strconv::atoi;
use crate::gocompat::{Bytes, Slice};
use crate::types::{
    COLOR_INVALID, Color, ColorMap, DEFAULT_COLOR, INVALID_COLOR, IS_CARRIAGE_RETURN, RESET_COLOR,
    Rune,
};

/// The lines of a text, as runes that each have one color per half of a character.
pub(super) type Lines = Slice<Slice<Option<Rune>>>;

const NIL_RUNE: &str = "invalid memory address or nil pointer dereference: a nil rune";

pub(super) fn rune(each: &Option<Rune>) -> &Rune {
    each.as_ref().expect(NIL_RUNE)
}

/// Keeps the converted bytes in the runes, so that a second call does not convert them again.
pub fn utf8_to_dbcs(utf8: &mut [Slice<Option<Rune>>]) -> Slice<Bytes> {
    let mut color = DEFAULT_COLOR;
    utf8.iter_mut()
        .map(|line| {
            let (line_dbcs, new_color) = utf8_to_dbcs_by_line(line, color);
            color = new_color;
            line_dbcs
        })
        .collect()
}

pub(super) fn utf8_to_dbcs_by_line(line: &mut [Option<Rune>], color: Color) -> (Bytes, Color) {
    let mut line_dbcs = Vec::with_capacity(DEFAULT_LINE_BYTES);
    let mut new_color = color;
    let n_runes = line.len();
    for (idx, each) in line.iter_mut().enumerate() {
        let is_add_cr = IS_CARRIAGE_RETURN.get() && idx == n_runes - 1;
        let each = each.as_mut().expect(NIL_RUNE);
        let (each_dbcs, color) = utf8_to_dbcs_by_rune(each, new_color, is_add_cr);
        line_dbcs.extend_from_slice(each_dbcs);
        new_color = color;
    }
    (line_dbcs.into(), new_color)
}

pub(super) fn utf8_to_dbcs_by_rune(
    the_rune: &mut Rune,
    orig_color: Color,
    is_add_cr: bool,
) -> (&Bytes, Color) {
    the_rune.utf8_to_dbcs(&orig_color, is_add_cr);
    (&the_rune.dbcs, the_rune.color1)
}

pub(super) fn dbcs_to_big5(dbcs: &[u8]) -> Lines {
    let dbcs = dbcs.strip_suffix(b"\n").unwrap_or(dbcs);
    if dbcs.is_empty() {
        return Slice::nil();
    }

    let mut color0 = DEFAULT_COLOR;
    dbcs.split(|c| *c == b'\n')
        .map(|line| {
            let (big5, new_color) = dbcs_to_big5_per_line(line, color0);
            color0 = new_color;
            big5
        })
        .collect()
}

pub(super) fn big5_to_utf8(mut lines: Lines) -> Lines {
    for line in lines.iter_mut() {
        for each in line.iter_mut() {
            each.as_mut().expect(NIL_RUNE).big5_to_utf8();
        }
    }
    lines
}

fn new_rune(dbcs: &[u8], color0: Color, color1: Color) -> Option<Rune> {
    Some(Rune {
        big5: dbcs_to_big5_purify_color(dbcs),
        dbcs: dbcs.into(),
        color0,
        color1,
        ..Rune::default()
    })
}

/// Separates the colors of a line from its Big5 text. Text of the same color becomes one rune.
///
/// Inspired by <https://github.com/ptt/pttbbs/blob/master/mbbsd/pfterm.c#L838>.
///
/// A color between the two bytes of a character colors its second half. Such a character is a rune
/// of its own, with the color of the first half as `color0` and of the second half as `color1`.
pub(super) fn dbcs_to_big5_per_line(
    dbcs: &[u8],
    mut color0: Color,
) -> (Slice<Option<Rune>>, Color) {
    let mut big5 = Vec::new();
    if dbcs.is_empty() {
        return (big5.into(), color0);
    }
    let (dbcs, is_carriage) = match dbcs.strip_suffix(b"\r") {
        Some(dbcs) => (dbcs, true),
        None => (dbcs, false),
    };

    let mut state = DBCS_STATE_NONE;
    let mut start_idx = 0;
    let mut color1 = color0;
    let mut lead_idx = 0;
    let mut idx = 0;
    while idx < dbcs.len() {
        let ch = dbcs[idx];
        if ch != b'\x1b' {
            if state == DBCS_STATE_LEAD {
                state = DBCS_STATE_TAIL;
                idx += 1;
                continue;
            }
            if state == DBCS_STATE_TAIL {
                if color1.foreground != COLOR_INVALID {
                    big5.push(new_rune(&dbcs[start_idx..idx], color0, color1));
                    start_idx = idx;
                    color0 = color1;
                }
                state = DBCS_STATE_NONE;
                color1 = INVALID_COLOR;
            }
            if ch >= 0x80 {
                state = DBCS_STATE_LEAD;
                lead_idx = idx;
                color1 = INVALID_COLOR;
            }
            idx += 1;
            continue;
        }

        match state {
            DBCS_STATE_LEAD => {
                if color1.foreground == COLOR_INVALID {
                    color1 = color0;
                }
                if start_idx < lead_idx {
                    big5.push(new_rune(&dbcs[start_idx..lead_idx], color0, color1));
                    color0 = color1;
                }
                start_idx = lead_idx;
            }
            DBCS_STATE_TAIL => {
                if color1.foreground == COLOR_INVALID {
                    color1 = color0;
                }
                big5.push(new_rune(&dbcs[start_idx..idx], color0, color1));
                start_idx = idx;
                color0 = color1;
                state = DBCS_STATE_NONE;
            }
            _ => {
                if start_idx < idx {
                    big5.push(new_rune(&dbcs[start_idx..idx], color0, color0));
                }
                start_idx = idx;
            }
        }

        let (color, n_bytes) = dbcs_parse_color(&dbcs[idx..]);
        if state == DBCS_STATE_LEAD {
            color1 = dbcs_integrate_color(color1, color);
        } else {
            color0 = dbcs_integrate_color(color0, color);
            color1 = color0;
        }
        idx += n_bytes;
    }

    let has_color1 = state == DBCS_STATE_TAIL && color1.foreground != COLOR_INVALID;
    if !has_color1 {
        color1 = color0;
    }
    if start_idx < dbcs.len() {
        big5.push(new_rune(&dbcs[start_idx..], color0, color1));
    }
    color0 = color1;

    if is_carriage {
        if big5.is_empty() {
            big5.push(new_rune(&[], color0, color0));
        }
        if let Some(Some(last_rune)) = big5.last_mut() {
            last_rune.dbcs.push(b'\r');
        }
    }

    (big5.into(), color0)
}

/// The text without colors. Nil if nothing is left. A sequence that is not a color loses only its
/// first one or two bytes.
pub(super) fn dbcs_to_big5_purify_color(dbcs: &[u8]) -> Bytes {
    let mut purified = Bytes::nil();
    let mut rest = dbcs;
    while let Some(idx) = index_byte(rest, b'\x1b') {
        purified.extend_from_slice(&rest[..idx]);
        rest = &rest[idx..];
        rest = &rest[escape_len(rest).0..];
    }
    purified.extend_from_slice(rest);
    purified
}

/// The length of the escape sequence that the text starts with, and whether it is a color.
fn escape_len(text: &[u8]) -> (usize, bool) {
    if text.len() < 3 || text[1] != b'[' {
        return (1, false);
    }
    match index_byte(text, b'm') {
        Some(idx_m) => (idx_m + 1, true),
        None => (2, false),
    }
}

pub(super) fn dbcs_integrate_color(orig_color: Color, new_color: Color) -> Color {
    if new_color.is_reset {
        return Color {
            is_reset: false,
            ..new_color
        };
    }

    let or_orig = |new: ColorMap, orig: ColorMap| if new == COLOR_INVALID { orig } else { new };
    Color {
        foreground: or_orig(new_color.foreground, orig_color.foreground),
        background: or_orig(new_color.background, orig_color.background),
        blink: orig_color.blink || new_color.blink,
        highlight: orig_color.highlight || new_color.highlight,
        ..orig_color
    }
}

/// Reads the escape sequences at the start as one color, and returns their length.
pub(super) fn dbcs_parse_color(dbcs: &[u8]) -> (Color, usize) {
    let mut color = INVALID_COLOR;
    let mut n_bytes = 0;
    while let rest = &dbcs[n_bytes..]
        && rest.starts_with(b"\x1b")
    {
        let (len, is_color) = escape_len(rest);
        n_bytes += len;
        if !is_color {
            continue;
        }

        for (idx, code) in rest[2..len - 1].split(|c| *c == b';').enumerate() {
            if idx == 0 && code.is_empty() {
                color = RESET_COLOR;
                continue;
            }
            let Some(code) = str::from_utf8(code).ok().and_then(|code| atoi(code).ok()) else {
                continue;
            };
            match code {
                0 => color = RESET_COLOR,
                1 => color.highlight = true,
                5 => color.blink = true,
                30..=37 => color.foreground = ColorMap(code as i8),
                40..=47 => color.background = ColorMap(code as i8),
                _ => {}
            }
        }
    }
    (color, n_bytes)
}
