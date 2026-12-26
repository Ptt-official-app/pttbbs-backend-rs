use super::consts::{COLOR_POSTFIX_BYTES, COLOR_PREFIX_BYTES, COLOR_RESET_BYTES};
use crate::gocompat::Bytes;
use crate::{go_newtype, go_struct};

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ColorMap(pub i8) with ColorMap::string;
}

go_struct! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Color {
        pub foreground: ColorMap => Foreground json:"foreground" bson:"f";
        pub background: ColorMap => Background json:"background" bson:"b";
        pub blink: bool => Blink json:"blink" bson:"k";
        pub highlight: bool => Highlight json:"highlight" bson:"h";
        pub is_reset: bool => IsReset json:"reset" bson:"r";
    }
}

pub const COLOR_FOREGROUND_BLACK: ColorMap = ColorMap(30);
pub const COLOR_FOREGROUND_RED: ColorMap = ColorMap(31);
pub const COLOR_FOREGROUND_GREEN: ColorMap = ColorMap(32);
pub const COLOR_FOREGROUND_YELLOW: ColorMap = ColorMap(33);
pub const COLOR_FOREGROUND_BLUE: ColorMap = ColorMap(34);
pub const COLOR_FOREGROUND_MAGENTA: ColorMap = ColorMap(35);
pub const COLOR_FOREGROUND_CYAN: ColorMap = ColorMap(36);
pub const COLOR_FOREGROUND_WHITE: ColorMap = ColorMap(37);

pub const COLOR_BACKGROUND_BLACK: ColorMap = ColorMap(40);
pub const COLOR_BACKGROUND_RED: ColorMap = ColorMap(41);
pub const COLOR_BACKGROUND_GREEN: ColorMap = ColorMap(42);
pub const COLOR_BACKGROUND_YELLOW: ColorMap = ColorMap(43);
pub const COLOR_BACKGROUND_BLUE: ColorMap = ColorMap(44);
pub const COLOR_BACKGROUND_MAGENTA: ColorMap = ColorMap(45);
pub const COLOR_BACKGROUND_CYAN: ColorMap = ColorMap(46);
pub const COLOR_BACKGROUND_WHITE: ColorMap = ColorMap(47);

pub const COLOR_INVALID: ColorMap = ColorMap(-1);

const NO_COLOR: Color = Color {
    foreground: COLOR_INVALID,
    background: COLOR_INVALID,
    blink: false,
    highlight: false,
    is_reset: false,
};

pub const DEFAULT_COLOR: Color = Color {
    foreground: COLOR_FOREGROUND_WHITE,
    background: COLOR_BACKGROUND_BLACK,
    ..NO_COLOR
};
pub const INVALID_COLOR: Color = NO_COLOR;
pub const RESET_COLOR: Color = Color {
    is_reset: true,
    ..DEFAULT_COLOR
};

impl ColorMap {
    pub fn string(&self) -> String {
        match *self {
            COLOR_FOREGROUND_BLACK => "f-black",
            COLOR_FOREGROUND_RED => "f-red",
            COLOR_FOREGROUND_GREEN => "f-green",
            COLOR_FOREGROUND_YELLOW => "f-yellow",
            COLOR_FOREGROUND_BLUE => "f-blue",
            COLOR_FOREGROUND_MAGENTA => "f-magenta",
            COLOR_FOREGROUND_CYAN => "f-cyan",
            COLOR_FOREGROUND_WHITE => "f-white",
            COLOR_BACKGROUND_BLACK => "b-black",
            COLOR_BACKGROUND_RED => "b-red",
            COLOR_BACKGROUND_GREEN => "b-green",
            COLOR_BACKGROUND_YELLOW => "b-yellow",
            COLOR_BACKGROUND_BLUE => "b-blue",
            COLOR_BACKGROUND_MAGENTA => "b-magenta",
            COLOR_BACKGROUND_CYAN => "b-cyan",
            COLOR_BACKGROUND_WHITE => "b-white",
            COLOR_INVALID => "invalid",
            _ => "unknown",
        }
        .to_string()
    }

    /// The number in an escape sequence. Empty for an unknown color, which still gets its `;`.
    fn code(self) -> String {
        match self.0 {
            30..=37 | 40..=47 => self.0.to_string(),
            _ => String::new(),
        }
    }
}

impl Color {
    /// The escape sequence that changes the color from `color` to this one.
    pub fn bytes_with_pre_color(&self, color: &Color) -> Bytes {
        if self == color {
            return Bytes::nil();
        }
        if self.is_reset {
            return COLOR_RESET_BYTES.into();
        }
        let mut color = if color.is_reset {
            DEFAULT_COLOR
        } else {
            *color
        };
        if *self == color {
            return Bytes::nil();
        }

        let mut codes = Vec::new();
        if color.highlight && !self.highlight || color.blink && !self.blink {
            codes.push("0".to_string());
            color = DEFAULT_COLOR;
        }
        if self.highlight && !color.highlight {
            codes.push("1".to_string());
        }
        if self.blink && !color.blink {
            codes.push("5".to_string());
        }
        if self.foreground != color.foreground {
            codes.push(self.foreground.code());
        }
        if self.background != color.background {
            codes.push(self.background.code());
        }
        [
            COLOR_PREFIX_BYTES,
            codes.join(";").as_bytes(),
            COLOR_POSTFIX_BYTES,
        ]
        .concat()
        .into()
    }
}
