//! The parts of Go's `strconv` whose results or error texts reach clients or stored data.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumErrorKind {
    Syntax,
    Range,
}

/// `strconv.NumError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumError {
    pub func: &'static str,
    pub num: String,
    pub kind: NumErrorKind,
}

impl fmt::Display for NumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.kind {
            NumErrorKind::Syntax => "invalid syntax",
            NumErrorKind::Range => "value out of range",
        };
        write!(
            f,
            "strconv.{}: parsing {}: {}",
            self.func,
            quote(&self.num),
            reason
        )
    }
}

impl std::error::Error for NumError {}

fn num_error(func: &'static str, num: &str, kind: NumErrorKind) -> NumError {
    NumError {
        func,
        num: num.to_string(),
        kind,
    }
}

/// `strconv.ParseBool`.
pub fn parse_bool(s: &str) -> Result<bool, NumError> {
    match s {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Ok(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Ok(false),
        _ => Err(num_error("ParseBool", s, NumErrorKind::Syntax)),
    }
}

/// `strconv.ParseUint`. `base` is 0 (prefix decides, underscores allowed) or 10.
pub fn parse_uint(s: &str, base: u32, bits: u32) -> Result<u64, NumError> {
    parse_magnitude(s, base, bits).map_err(|kind| num_error("ParseUint", s, kind))
}

/// `strconv.ParseInt`. `base` is 0 (prefix decides, underscores allowed) or 10.
pub fn parse_int(s: &str, base: u32, bits: u32) -> Result<i64, NumError> {
    let error = |kind| num_error("ParseInt", s, kind);
    let bits = if bits == 0 { 64 } else { bits };

    let (negative, digits) = match s.as_bytes().first() {
        None => return Err(error(NumErrorKind::Syntax)),
        Some(b'+') => (false, &s[1..]),
        Some(b'-') => (true, &s[1..]),
        Some(_) => (false, s),
    };

    let magnitude = parse_magnitude(digits, base, bits).map_err(error)?;
    let cutoff = 1u64 << (bits - 1);
    match (negative, magnitude) {
        (false, m) if m < cutoff => Ok(m as i64),
        (true, m) if m <= cutoff => Ok((m as i64).wrapping_neg()),
        _ => Err(error(NumErrorKind::Range)),
    }
}

/// `strconv.Atoi`.
pub fn atoi(s: &str) -> Result<isize, NumError> {
    parse_int(s, 10, 64)
        .map(|value| value as isize)
        .map_err(|e| NumError { func: "Atoi", ..e })
}

fn parse_magnitude(s: &str, base: u32, bits: u32) -> Result<u64, NumErrorKind> {
    let bits = if bits == 0 { 64 } else { bits };
    if s.is_empty() {
        return Err(NumErrorKind::Syntax);
    }

    let (radix, digits) = if base != 0 {
        (base, s)
    } else {
        split_base_prefix(s)
    };
    if digits.is_empty() || (base == 0 && !underscore_ok(s)) {
        return Err(NumErrorKind::Syntax);
    }

    let mut value = 0u64;
    let mut overflow = false;
    for c in digits.chars() {
        if c == '_' && base == 0 {
            continue;
        }
        let digit = c.to_digit(radix).ok_or(NumErrorKind::Syntax)?;
        match value
            .checked_mul(u64::from(radix))
            .and_then(|v| v.checked_add(u64::from(digit)))
        {
            Some(v) => value = v,
            // Go stops at the first overflow, before looking at later characters.
            None => {
                overflow = true;
                break;
            }
        }
        if bits < 64 && value >= 1u64 << bits {
            overflow = true;
            break;
        }
    }

    if overflow {
        Err(NumErrorKind::Range)
    } else {
        Ok(value)
    }
}

fn split_base_prefix(s: &str) -> (u32, &str) {
    let bytes = s.as_bytes();
    if bytes[0] != b'0' {
        return (10, s);
    }
    if bytes.len() >= 3 {
        match bytes[1].to_ascii_lowercase() {
            b'b' => return (2, &s[2..]),
            b'o' => return (8, &s[2..]),
            b'x' => return (16, &s[2..]),
            _ => {}
        }
    }
    if bytes.len() == 1 {
        (10, s)
    } else {
        (8, &s[1..])
    }
}

/// Underscores must separate digits, or a base prefix and a digit.
fn underscore_ok(s: &str) -> bool {
    let mut bytes = s.as_bytes();
    let mut previous = b'^';
    let mut hex = false;
    if bytes.len() >= 2
        && bytes[0] == b'0'
        && matches!(bytes[1].to_ascii_lowercase(), b'b' | b'o' | b'x')
    {
        hex = bytes[1].eq_ignore_ascii_case(&b'x');
        previous = b'0';
        bytes = &bytes[2..];
    }
    for &c in bytes {
        if c.is_ascii_digit() || (hex && c.is_ascii_hexdigit()) {
            previous = b'0';
        } else if c == b'_' {
            if previous != b'0' {
                return false;
            }
            previous = b'_';
        } else {
            if previous == b'_' {
                return false;
            }
            previous = b'!';
        }
    }
    previous != b'_'
}

/// `math.NaN()`, whose bits differ from `f64::NAN`. BSON stores them.
const GO_NAN: f64 = f64::from_bits(0x7ff8_0000_0000_0001);

/// `strconv.ParseFloat`, without hexadecimal floats: no parameter or setting uses them.
pub fn parse_float(s: &str, bits: u32) -> Result<f64, NumError> {
    let error = |kind| num_error("ParseFloat", s, kind);
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    let is_named = unsigned.starts_with(|c: char| matches!(c.to_ascii_lowercase(), 'i' | 'n'));
    let is_signed_nan = unsigned.len() < s.len() && unsigned.eq_ignore_ascii_case("nan");
    if is_signed_nan || !underscore_ok(unsigned) {
        return Err(error(NumErrorKind::Syntax));
    }

    let digits = s.replace('_', "");
    let value = if bits == 32 {
        digits.parse::<f32>().map(f64::from)
    } else {
        digits.parse::<f64>()
    }
    .map_err(|_| error(NumErrorKind::Syntax))?;

    if value.is_infinite() && !is_named {
        return Err(error(NumErrorKind::Range));
    }
    Ok(if value.is_nan() { GO_NAN } else { value })
}

fn digits_and_exponent(value: f64, bits: u32) -> (String, i32) {
    let text = if bits == 32 {
        format!("{:e}", value as f32)
    } else {
        format!("{value:e}")
    };
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    (mantissa.to_string(), exponent.parse().unwrap_or(0))
}

fn format_exponent(value: f64, bits: u32) -> String {
    let (mantissa, exponent) = digits_and_exponent(value, bits);
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.abs())
}

/// How `encoding/json` prints a float: `1e+21`, `1e-7`, otherwise plain digits.
pub fn format_json_float(value: f64, bits: u32) -> String {
    let abs = value.abs();
    let use_exponent = abs != 0.0
        && if bits == 32 {
            (abs as f32) < 1e-6 || (abs as f32) >= 1e21
        } else {
            !(1e-6..1e21).contains(&abs)
        };
    if !use_exponent {
        return format_plain(value, bits);
    }
    // encoding/json shortens e-09 to e-9.
    format_exponent(value, bits).replace("e-0", "e-")
}

fn format_plain(value: f64, bits: u32) -> String {
    if bits == 32 {
        format!("{}", value as f32)
    } else {
        format!("{value}")
    }
}

/// How `fmt.Sprint` prints a float: `%v`, which is `%g`.
pub fn format_fmt_float(value: f64, bits: u32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "+Inf" } else { "-Inf" }.to_string();
    }
    let (_, exponent) = digits_and_exponent(value, bits);
    if value != 0.0 && !(-4..6).contains(&exponent) {
        format_exponent(value, bits)
    } else {
        format_plain(value, bits)
    }
}

static PRINTABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \p{L}\p{M}\p{N}\p{P}\p{S}]$").expect("the pattern is a constant")
});

/// `strconv.IsPrint`.
pub fn is_print(c: char) -> bool {
    if c.is_ascii() {
        return (' '..='~').contains(&c);
    }
    PRINTABLE.is_match(c.encode_utf8(&mut [0; 4]))
}

/// `strconv.Quote`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        push_escaped(&mut out, c);
    }
    out.push('"');
    out
}

/// `strconv.Quote` for a string that may hold invalid UTF-8.
pub fn quote_bytes(s: &[u8]) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for chunk in s.utf8_chunks() {
        for c in chunk.valid().chars() {
            push_escaped(&mut out, c);
        }
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out.push('"');
    out
}

fn push_escaped(out: &mut String, c: char) {
    match c {
        '"' | '\\' => {
            out.push('\\');
            out.push(c);
        }
        '\x07' => out.push_str("\\a"),
        '\x08' => out.push_str("\\b"),
        '\x0c' => out.push_str("\\f"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\x0b' => out.push_str("\\v"),
        c if is_print(c) => out.push(c),
        c if c < ' ' || c == '\x7f' => out.push_str(&format!("\\x{:02x}", c as u32)),
        c if (c as u32) < 0x10000 => out.push_str(&format!("\\u{:04x}", c as u32)),
        c => out.push_str(&format!("\\U{:08x}", c as u32)),
    }
}
