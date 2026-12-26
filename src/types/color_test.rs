use super::*;
use crate::go_test;

const WHITE: Color = Color {
    foreground: COLOR_FOREGROUND_WHITE,
    background: COLOR_BACKGROUND_BLACK,
    blink: false,
    highlight: false,
    is_reset: false,
};
const YELLOW: Color = Color {
    foreground: COLOR_FOREGROUND_YELLOW,
    background: COLOR_BACKGROUND_BLUE,
    ..WHITE
};

fn highlight(color: Color) -> Color {
    Color {
        highlight: true,
        ..color
    }
}

fn blink(color: Color) -> Color {
    Color {
        blink: true,
        ..color
    }
}

fn reset(color: Color) -> Color {
    Color {
        is_reset: true,
        ..color
    }
}

#[test]
fn test_color_bytes_with_pre_color() {
    let t = go_test!("TestColor_BytesWithPreColor");

    let tests: [(&str, Color, Color, &[u8]); 13] = [
        ("same color", DEFAULT_COLOR, DEFAULT_COLOR, b""),
        ("with highlight", highlight(WHITE), WHITE, b"\x1b[1m"),
        (
            "with no highlight",
            YELLOW,
            highlight(YELLOW),
            b"\x1b[0;33;44m",
        ),
        ("with blink", blink(WHITE), WHITE, b"\x1b[5m"),
        ("with no blink", YELLOW, blink(YELLOW), b"\x1b[0;33;44m"),
        ("reset", reset(WHITE), WHITE, b"\x1b[m"),
        ("pre-reset", WHITE, reset(WHITE), b""),
        (
            "with highlight/blink",
            blink(highlight(WHITE)),
            WHITE,
            b"\x1b[1;5m",
        ),
        (
            "with highlight/no blink",
            highlight(WHITE),
            blink(WHITE),
            b"\x1b[0;1m",
        ),
        (
            "with highlight/no blink (color)",
            highlight(YELLOW),
            blink(YELLOW),
            b"\x1b[0;1;33;44m",
        ),
        (
            "with blink/no highlight (color)",
            blink(YELLOW),
            highlight(YELLOW),
            b"\x1b[0;5;33;44m",
        ),
        (
            "with no blink/no highlight (color)",
            YELLOW,
            blink(highlight(YELLOW)),
            b"\x1b[0;33;44m",
        ),
        ("with both reset", reset(WHITE), reset(WHITE), b""),
    ];
    for (name, c, color, expected) in tests {
        t.run(name, || {
            assert_eq!(&c.bytes_with_pre_color(&color)[..], expected);
        });
    }
}
