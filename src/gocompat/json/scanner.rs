//! Syntax checking with the error texts of `encoding/json`'s scanner.

use super::super::strconv::quote;

const MAX_NESTING_DEPTH: usize = 10_000;

#[derive(Debug, PartialEq, Eq)]
pub enum ScanError {
    /// The input ended inside or before a value.
    End,
    Syntax(String),
}

enum Container {
    Array,
    Object,
}

struct Scanner<'a> {
    data: &'a [u8],
    pos: usize,
    stack: Vec<Container>,
}

/// Returns the offset just past the first JSON value in `data`.
pub fn first_value_end(data: &[u8]) -> Result<usize, ScanError> {
    let mut scanner = Scanner {
        data,
        pos: 0,
        stack: Vec::new(),
    };
    scanner.value()?;
    Ok(scanner.pos)
}

pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

pub fn invalid_character(c: u8, context: &str) -> String {
    // Unlike strconv.Quote, a double quote is not escaped and a single quote is.
    let quoted = match c {
        b'\'' => "'\\''".to_string(),
        b'"' => "'\"'".to_string(),
        _ => {
            let quoted = quote(&char::from(c).to_string());
            format!("'{}'", &quoted[1..quoted.len() - 1])
        }
    };
    format!("invalid character {quoted} {context}")
}

impl Scanner<'_> {
    fn next(&mut self) -> Result<u8, ScanError> {
        let c = *self.data.get(self.pos).ok_or(ScanError::End)?;
        self.pos += 1;
        Ok(c)
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn next_non_space(&mut self) -> Result<u8, ScanError> {
        loop {
            let c = self.next()?;
            if !is_space(c) {
                return Ok(c);
            }
        }
    }

    fn error<T>(&self, c: u8, context: &str) -> Result<T, ScanError> {
        Err(ScanError::Syntax(invalid_character(c, context)))
    }

    fn value(&mut self) -> Result<(), ScanError> {
        let mut c = self.next_non_space()?;
        loop {
            let opened = self.begin_value(c)?;
            let ended = if opened {
                match self.after_open()? {
                    Some(next) => {
                        c = next;
                        continue;
                    }
                    None => self.stack.is_empty(),
                }
            } else {
                self.stack.is_empty()
            };
            if ended {
                return Ok(());
            }
            match self.after_value()? {
                Some(next) => c = next,
                None => return Ok(()),
            }
        }
    }

    /// Consumes a scalar, or opens a container and returns true.
    fn begin_value(&mut self, c: u8) -> Result<bool, ScanError> {
        match c {
            b'{' => self.open(c, Container::Object)?,
            b'[' => self.open(c, Container::Array)?,
            b'"' => return self.string().map(|()| false),
            b'-' | b'0'..=b'9' => return self.number(c).map(|()| false),
            b't' => return self.literal("true").map(|()| false),
            b'f' => return self.literal("false").map(|()| false),
            b'n' => return self.literal("null").map(|()| false),
            _ => return self.error(c, "looking for beginning of value"),
        }
        Ok(true)
    }

    fn open(&mut self, c: u8, container: Container) -> Result<(), ScanError> {
        self.stack.push(container);
        if self.stack.len() > MAX_NESTING_DEPTH {
            return self.error(c, "exceeded max depth");
        }
        Ok(())
    }

    /// Returns the first byte of the first element, or None when the container is empty.
    fn after_open(&mut self) -> Result<Option<u8>, ScanError> {
        let c = self.next_non_space()?;
        match (self.stack.last(), c) {
            (Some(Container::Array), b']') | (Some(Container::Object), b'}') => {
                self.stack.pop();
                Ok(None)
            }
            (Some(Container::Object), c) => self.key(c).map(Some),
            _ => Ok(Some(c)),
        }
    }

    /// Returns the first byte of the next value, or None once the outermost value is closed.
    fn after_value(&mut self) -> Result<Option<u8>, ScanError> {
        loop {
            let c = self.next_non_space()?;
            match (self.stack.last(), c) {
                (Some(Container::Array), b',') => return self.next_non_space().map(Some),
                (Some(Container::Object), b',') => {
                    let c = self.next_non_space()?;
                    return self.key(c).map(Some);
                }
                (Some(Container::Array), b']') | (Some(Container::Object), b'}') => {
                    self.stack.pop();
                    if self.stack.is_empty() {
                        return Ok(None);
                    }
                }
                (Some(Container::Object), _) => {
                    return self.error(c, "after object key:value pair");
                }
                _ => return self.error(c, "after array element"),
            }
        }
    }

    /// Consumes `"key" :` and returns the first byte of the value.
    fn key(&mut self, c: u8) -> Result<u8, ScanError> {
        if c != b'"' {
            return self.error(c, "looking for beginning of object key string");
        }
        self.string()?;
        let c = self.next_non_space()?;
        if c != b':' {
            return self.error(c, "after object key");
        }
        self.next_non_space()
    }

    fn string(&mut self) -> Result<(), ScanError> {
        loop {
            match self.next()? {
                b'"' => return Ok(()),
                b'\\' => self.escape()?,
                c if c < 0x20 => return self.error(c, "in string literal"),
                _ => {}
            }
        }
    }

    fn escape(&mut self) -> Result<(), ScanError> {
        match self.next()? {
            b'b' | b'f' | b'n' | b'r' | b't' | b'\\' | b'/' | b'"' => Ok(()),
            b'u' => {
                for _ in 0..4 {
                    let c = self.next()?;
                    if !c.is_ascii_hexdigit() {
                        return self.error(c, "in \\u hexadecimal character escape");
                    }
                }
                Ok(())
            }
            c => self.error(c, "in string escape code"),
        }
    }

    fn literal(&mut self, literal: &str) -> Result<(), ScanError> {
        for expected in literal.bytes().skip(1) {
            let c = self.next()?;
            if c != expected {
                let context = format!("in literal {literal} (expecting '{}')", expected as char);
                return self.error(c, &context);
            }
        }
        Ok(())
    }

    fn number(&mut self, first: u8) -> Result<(), ScanError> {
        let mut c = first;
        if c == b'-' {
            c = self.next()?;
            if !c.is_ascii_digit() {
                return self.error(c, "in numeric literal");
            }
        }
        if c != b'0' {
            self.digits();
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            self.one_digit("after decimal point in numeric literal")?;
            self.digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.one_digit("in exponent of numeric literal")?;
            self.digits();
        }
        Ok(())
    }

    fn one_digit(&mut self, context: &str) -> Result<(), ScanError> {
        let c = self.next()?;
        if c.is_ascii_digit() {
            Ok(())
        } else {
            self.error(c, context)
        }
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
    }
}
