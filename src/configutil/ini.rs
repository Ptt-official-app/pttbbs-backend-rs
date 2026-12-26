//! The INI dialect of gopkg.in/ini.v1 with default options, which viper reads the config with.
//!
//! Ported instead of taken from a crate because existing config files depend on its details: a
//! `#` or `;` anywhere cuts the value, quotes, `\` continuations and `%(name)s` references.

use crate::gocompat::strconv::quote;

const DEFAULT_SECTION: &str = "DEFAULT";
const KEY_DELIMITERS: [char; 2] = ['=', ':'];
const MAX_REFERENCE_DEPTH: usize = 99;

#[derive(Debug, Default)]
pub struct IniFile {
    sections: Vec<Section>,
}

#[derive(Debug, Default)]
struct Section {
    name: String,
    keys: Vec<(String, String)>,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    section: &'a str,
    key: &'a str,
    value: &'a str,
}

impl Section {
    fn get(&self, name: &str) -> Option<Entry<'_>> {
        let (key, value) = self.keys.iter().find(|(key, _)| key == name)?;
        Some(Entry {
            section: &self.name,
            key,
            value,
        })
    }

    fn set(&mut self, name: String, value: String) {
        match self.keys.iter_mut().find(|(key, _)| *key == name) {
            Some((_, old)) => *old = value,
            None => self.keys.push((name, value)),
        }
    }
}

struct Lines<'a> {
    rest: &'a str,
    is_eof: bool,
}

impl<'a> Lines<'a> {
    /// The next line with its line break; an empty string at the end of the file.
    fn read(&mut self) -> &'a str {
        let end = match self.rest.find('\n') {
            Some(at) => at + 1,
            None => {
                self.is_eof = true;
                self.rest.len()
            }
        };
        let (line, rest) = self.rest.split_at(end);
        self.rest = rest;
        line
    }
}

impl IniFile {
    pub fn parse(content: &[u8]) -> Result<Self, String> {
        let content = strip_bom(content);
        let text = String::from_utf8_lossy(content);
        let mut lines = Lines {
            rest: &text,
            is_eof: false,
        };
        let mut file = IniFile::default();
        let mut current = file.section_index(DEFAULT_SECTION)?;
        let mut auto_key = 1;

        while !lines.is_eof {
            let line = lines.read().trim_start();
            if line.is_empty() || line.starts_with(['#', ';']) {
                continue;
            }
            if let Some(header) = line.strip_prefix('[') {
                let end = header
                    .rfind(']')
                    .ok_or_else(|| format!("unclosed section: {line}"))?;
                current = file.section_index(&header[..end])?;
                auto_key = 1;
                continue;
            }

            let (mut name, value_start) = read_key_name(line)?;
            if name == "-" {
                name = format!("#{auto_key}");
                auto_key += 1;
            }
            let value = read_value(&line[value_start..], &mut lines)?;
            if name.is_empty() {
                return Err("error creating new key: empty key name".to_string());
            }
            file.sections[current].set(name, value);
        }
        Ok(file)
    }

    fn section_index(&mut self, name: &str) -> Result<usize, String> {
        if name.is_empty() {
            return Err("empty section name".to_string());
        }
        if let Some(index) = self.sections.iter().position(|s| s.name == name) {
            return Ok(index);
        }
        self.sections.push(Section {
            name: name.to_string(),
            keys: Vec::new(),
        });
        Ok(self.sections.len() - 1)
    }

    /// Every `(section, key, value)` with the references in the values resolved.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str, String)> {
        self.sections.iter().flat_map(move |section| {
            section.keys.iter().map(move |(key, value)| {
                let resolved = self.resolve(&section.name, key, value, &mut Vec::new());
                (section.name.as_str(), key.as_str(), resolved)
            })
        })
    }

    /// Looks in the section, then in its parents: `a.b.c`, `a.b`, `a`.
    fn lookup(&self, section: &str, key: &str) -> Option<Entry<'_>> {
        let mut name = section;
        loop {
            let found = self
                .sections
                .iter()
                .find(|s| s.name == name)
                .and_then(|s| s.get(key));
            if found.is_some() {
                return found;
            }
            name = &name[..name.rfind('.')?];
        }
    }

    fn resolve<'a>(
        &'a self,
        section: &'a str,
        key: &'a str,
        value: &str,
        active: &mut Vec<(&'a str, &'a str)>,
    ) -> String {
        let mut value = value.to_string();
        active.push((section, key));
        for _ in 0..MAX_REFERENCE_DEPTH {
            let Some((reference, name)) = find_reference(&value) else {
                break;
            };
            let target = self
                .lookup(section, name)
                .filter(|found| !(found.section == section && found.key == key))
                .or_else(|| self.lookup(DEFAULT_SECTION, name));
            // Values that refer to each other in a circle have no end.
            let Some(found) = target.filter(|t| !active.contains(&(t.section, t.key))) else {
                break;
            };
            let replacement = self.resolve(found.section, found.key, found.value, active);
            value = value.replace(reference, &replacement);
        }
        active.pop();
        value
    }
}

/// The first match of `%\(([^)]+)\)s`: the whole reference and the name in it.
fn find_reference(value: &str) -> Option<(&str, &str)> {
    let mut from = 0;
    while let Some(at) = value[from..].find("%(") {
        let start = from + at;
        let name_start = start + 2;
        let end = name_start + value[name_start..].find(')')?;
        if end > name_start && value[end + 1..].starts_with('s') {
            return Some((&value[start..end + 2], &value[name_start..end]));
        }
        from = name_start;
    }
    None
}

fn strip_bom(content: &[u8]) -> &[u8] {
    [&b"\xfe\xff"[..], b"\xff\xfe", b"\xef\xbb\xbf"]
        .iter()
        .find_map(|bom| content.strip_prefix(*bom))
        .unwrap_or(content)
}

/// Returns the key and the position where the value starts.
fn read_key_name(line: &str) -> Result<(String, usize), String> {
    let not_found = || format!("key-value delimiter not found: {line}");
    let quote = if line.len() > 6 && line.starts_with(r#"""""#) {
        r#"""""#
    } else if line.starts_with('"') {
        "\""
    } else if line.starts_with('`') {
        "`"
    } else {
        ""
    };
    if quote.is_empty() {
        return match line.find(KEY_DELIMITERS) {
            None => Err(not_found()),
            Some(0) => Err(format!("empty key name: {line}")),
            Some(end) => Ok((line[..end].trim().to_string(), end + 1)),
        };
    }

    let start = quote.len();
    let end = line[start..]
        .find(quote)
        .map(|at| at + start)
        .ok_or_else(|| format!("missing closing key quote: {line}"))?;
    let after_quote = end + start;
    let delimiter = line[after_quote..]
        .find(KEY_DELIMITERS)
        .ok_or_else(not_found)?;
    Ok((
        line[start..end].trim().to_string(),
        after_quote + delimiter + 1,
    ))
}

fn read_value(text: &str, lines: &mut Lines<'_>) -> Result<String, String> {
    let line = text.trim_start();
    if line.is_empty() {
        return Ok(String::new());
    }
    let quote = if line.len() > 3 && line.starts_with(r#"""""#) {
        r#"""""#
    } else if line.starts_with('`') {
        "`"
    } else {
        ""
    };
    if !quote.is_empty() {
        let value = &line[quote.len()..];
        return match value.rfind(quote) {
            Some(end) => Ok(value[..end].to_string()),
            None => read_multiline_value(line, value, quote, lines),
        };
    }

    let line = line.trim_end();
    if let Some(value) = line.strip_suffix('\\') {
        return Ok(read_continuation_lines(value, lines));
    }
    let line = match line.find(['#', ';']) {
        Some(comment) => line[..comment].trim(),
        None => line,
    };
    let unquoted = ['\'', '"'].iter().find_map(|q| {
        line.strip_prefix(*q)?
            .strip_suffix(*q)
            .filter(|v| !v.contains(*q))
    });
    Ok(unquoted.unwrap_or(line).to_string())
}

fn read_multiline_value(
    line: &str,
    start: &str,
    closing: &str,
    lines: &mut Lines<'_>,
) -> Result<String, String> {
    let mut value = start.to_string();
    loop {
        let next = lines.read();
        if let Some(at) = next.rfind(closing) {
            let after = &next[at + closing.len()..];
            if after.trim().ends_with('\\') {
                value.push_str(next);
                continue;
            }
            value.push_str(&next[..at]);
            return Ok(value);
        }
        value.push_str(next);
        if lines.is_eof {
            return Err(format!(
                "missing closing key quote from {} to {}",
                quote(line),
                quote(next)
            ));
        }
    }
}

fn read_continuation_lines(start: &str, lines: &mut Lines<'_>) -> String {
    let mut value = start.to_string();
    loop {
        let next = lines.read().trim();
        if next.is_empty() {
            return value;
        }
        value.push_str(next);
        if !value.ends_with('\\') {
            return value;
        }
        value.pop();
    }
}
