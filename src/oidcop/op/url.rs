//! Go's `net/url`, as far as redirect URIs show it to clients.

use std::fmt;
use std::net::IpAddr;

use crate::gocompat::binding::{Values, parse_query};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::query;
use crate::gocompat::strconv::quote;

/// Which characters may stay unescaped depends on the part of the URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Path,
    Host,
    Zone,
    UserPassword,
    Fragment,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Url {
    pub scheme: String,
    opaque: String,
    user: Option<UserInfo>,
    host: Vec<u8>,
    pub path: Vec<u8>,
    raw_path: String,
    omit_host: bool,
    force_query: bool,
    pub raw_query: String,
    fragment: Vec<u8>,
    raw_fragment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UserInfo {
    username: Vec<u8>,
    password: Option<Vec<u8>>,
}

impl Part {
    fn keeps(self, c: u8) -> bool {
        match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => true,
            b'$' | b'&' | b'+' | b'=' => true,
            b',' | b';' => true,
            b':' => self != Part::UserPassword,
            b'!' | b'(' | b')' | b'*' => self != Part::Path && self != Part::UserPassword,
            b'"' | b'\'' | b'<' | b'>' | b'[' | b']' => matches!(self, Part::Host | Part::Zone),
            b'/' | b'@' => matches!(self, Part::Path | Part::Fragment),
            b'?' => self == Part::Fragment,
            _ => false,
        }
    }

    /// `validEncoded`: whether an escaped text can be printed as it was written.
    fn is_valid(self, text: &str) -> bool {
        const ALLOWED: &[u8] = b"!$&'()*+,;=:@[]%";
        text.bytes().all(|c| ALLOWED.contains(&c) || self.keeps(c))
    }

    fn escape(self, text: &[u8]) -> String {
        let mut out = String::with_capacity(text.len());
        for &c in text {
            if self.keeps(c) {
                out.push(char::from(c));
            } else {
                out.push_str(&format!("%{c:02X}"));
            }
        }
        out
    }

    fn unescape(self, text: &str) -> Result<Vec<u8>> {
        let is_host = matches!(self, Part::Host | Part::Zone);
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut rest = bytes;
        while let Some((&c, tail)) = rest.split_first() {
            if c != b'%' {
                if is_host && c.is_ascii() && !self.keeps(c) {
                    return Err(Error::from_display(format!(
                        "invalid character {} in host name",
                        quote(&char::from(c).to_string())
                    )));
                }
                out.push(c);
                rest = tail;
                continue;
            }
            let escape = &rest[..rest.len().min(3)];
            let digit = |at: usize| escape.get(at).and_then(|c| char::from(*c).to_digit(16));
            let decoded = match (digit(1), digit(2)) {
                (Some(high), Some(low)) => Some((high << 4 | low) as u8),
                _ => None,
            };
            let is_allowed = |decoded: u8| match self {
                Part::Host => !decoded.is_ascii() || escape == b"%25",
                Part::Zone => escape == b"%25" || decoded == b' ' || Part::Host.keeps(decoded),
                _ => true,
            };
            let Some(decoded) = decoded.filter(|decoded| is_allowed(*decoded)) else {
                return Err(Error::from_display(format!(
                    "invalid URL escape {}",
                    quote(&decode_utf8(escape))
                )));
            };
            out.push(decoded);
            rest = &rest[3..];
        }
        Ok(out)
    }
}

impl Url {
    /// `url.Parse`. The error holds the URL.
    pub fn parse(raw_url: &str) -> Result<Url> {
        let fail =
            |url: &str, error: Error| Error::from_display(format!("parse {}: {error}", quote(url)));
        let (base, fragment) = raw_url.split_once('#').unwrap_or((raw_url, ""));
        let mut url = Url::parse_base(base).map_err(|e| fail(base, e))?;
        if !fragment.is_empty() {
            url.fragment = Part::Fragment
                .unescape(fragment)
                .map_err(|e| fail(raw_url, e))?;
            url.raw_fragment = fragment.to_string();
        }
        Ok(url)
    }

    fn parse_base(raw_url: &str) -> Result<Url> {
        if raw_url.bytes().any(|c| c.is_ascii_control()) {
            return Err(Error::new("net/url: invalid control character in URL"));
        }
        let mut url = Url::default();
        if raw_url == "*" {
            url.path = b"*".to_vec();
            return Ok(url);
        }

        let (scheme, mut rest) = split_scheme(raw_url)?;
        url.scheme = scheme.to_ascii_lowercase();
        if let Some(before) = rest
            .strip_suffix('?')
            .filter(|before| !before.contains('?'))
        {
            url.force_query = true;
            rest = before;
        } else if let Some((before, query)) = rest.split_once('?') {
            url.raw_query = query.to_string();
            rest = before;
        }

        if !rest.starts_with('/') {
            if !url.scheme.is_empty() {
                url.opaque = rest.to_string();
                return Ok(url);
            }
            if first_segment(rest).contains(':') {
                return Err(Error::new("first path segment in URL cannot contain colon"));
            }
        }

        let has_authority = !url.scheme.is_empty() || !rest.starts_with("///");
        if let Some(authority) = rest.strip_prefix("//").filter(|_| has_authority) {
            let (authority, path) = authority.split_at(first_segment(authority).len());
            url.parse_authority(authority)?;
            rest = path;
        } else if !url.scheme.is_empty() && rest.starts_with('/') {
            url.omit_host = true;
        }

        url.path = Part::Path.unescape(rest)?;
        url.raw_path = rest.to_string();
        Ok(url)
    }

    fn parse_authority(&mut self, authority: &str) -> Result<()> {
        let (userinfo, host) = match authority.rsplit_once('@') {
            Some((userinfo, host)) => (Some(userinfo), host),
            None => (None, authority),
        };
        self.host = parse_host(&self.scheme, host)?;
        let Some(userinfo) = userinfo else {
            return Ok(());
        };
        let is_valid = |c: char| c.is_ascii_alphanumeric() || "-._:~!$&'()*+,;=%@".contains(c);
        if !userinfo.chars().all(is_valid) {
            return Err(Error::new("net/url: invalid userinfo"));
        }
        let (username, password) = match userinfo.split_once(':') {
            Some((username, password)) => (username, Some(password)),
            None => (userinfo, None),
        };
        let unescape = |text: &str| Part::UserPassword.unescape(text);
        self.user = Some(UserInfo {
            username: unescape(username)?,
            password: password.map(unescape).transpose()?,
        });
        Ok(())
    }

    pub fn has_host(&self) -> bool {
        !self.host.is_empty()
    }

    pub fn has_fragment(&self) -> bool {
        !self.fragment.is_empty()
    }

    /// `u.Hostname()`: without the port and the brackets of an IPv6 address.
    pub fn hostname(&self) -> &[u8] {
        let host = match self.host.iter().rposition(|c| *c == b':') {
            Some(colon) if is_optional_port(&self.host[colon..]) => &self.host[..colon],
            _ => &self.host,
        };
        host.strip_prefix(b"[")
            .and_then(|host| host.strip_suffix(b"]"))
            .unwrap_or(host)
    }

    /// `mergeQueryParams`, which drops what is malformed in the query.
    pub fn add_query(&mut self, values: Values) {
        let mut query = parse_query(self.raw_query.as_bytes()).0;
        for (name, items) in values {
            query.entry(name).or_default().extend(items);
        }
        self.raw_query = query::encode(&query);
    }

    /// Puts the parameters of a response in the fragment.
    pub fn set_fragment(&mut self, values: &Values) {
        self.raw_fragment = query::encode(values);
        self.fragment = Part::Fragment
            .unescape(&self.raw_fragment)
            .unwrap_or_default();
    }

    /// The text of `raw` if it stands for `decoded` without needing more escapes.
    fn escaped(part: Part, raw: &str, decoded: &[u8]) -> String {
        if !raw.is_empty() && part.is_valid(raw) {
            return raw.to_string();
        }
        part.escape(decoded)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
        }
        if !self.opaque.is_empty() {
            out.push_str(&self.opaque);
        } else {
            self.write_authority(&mut out);
            let path = if self.path == b"*" {
                "*".to_string()
            } else {
                Url::escaped(Part::Path, &self.raw_path, &self.path)
            };
            if self.has_host() && !path.is_empty() && !path.starts_with('/') {
                out.push('/');
            }
            if out.is_empty() && first_segment(&path).contains(':') {
                out.push_str("./");
            }
            out.push_str(&path);
        }
        if self.force_query || !self.raw_query.is_empty() {
            out.push('?');
            out.push_str(&self.raw_query);
        }
        if self.has_fragment() {
            out.push('#');
            out.push_str(&Url::escaped(
                Part::Fragment,
                &self.raw_fragment,
                &self.fragment,
            ));
        }
        f.write_str(&out)
    }
}

impl Url {
    fn write_authority(&self, out: &mut String) {
        let is_empty = self.host.is_empty() && self.user.is_none();
        if is_empty && (self.scheme.is_empty() || self.omit_host || self.path.is_empty()) {
            return;
        }
        out.push_str("//");
        if let Some(user) = &self.user {
            out.push_str(&Part::UserPassword.escape(&user.username));
            if let Some(password) = &user.password {
                out.push(':');
                out.push_str(&Part::UserPassword.escape(password));
            }
            out.push('@');
        }
        out.push_str(&Part::Host.escape(&self.host));
    }
}

fn first_segment(path: &str) -> &str {
    path.split_once('/').map_or(path, |(segment, _)| segment)
}

/// `getScheme`: an empty scheme if the text does not start with one.
fn split_scheme(raw_url: &str) -> Result<(&str, &str)> {
    for (i, c) in raw_url.bytes().enumerate() {
        match c {
            b'a'..=b'z' | b'A'..=b'Z' => {}
            b'0'..=b'9' | b'+' | b'-' | b'.' if i > 0 => {}
            b':' if i == 0 => return Err(Error::new("missing protocol scheme")),
            b':' => return Ok((&raw_url[..i], &raw_url[i + 1..])),
            _ => break,
        }
    }
    Ok(("", raw_url))
}

fn is_optional_port(port: &[u8]) -> bool {
    match port.split_first() {
        None => true,
        Some((c, digits)) => *c == b':' && digits.iter().all(u8::is_ascii_digit),
    }
}

fn check_port(port: &str) -> Result<()> {
    if is_optional_port(port.as_bytes()) {
        return Ok(());
    }
    Err(Error::from_display(format!(
        "invalid port {} after host",
        quote(port)
    )))
}

fn parse_host(scheme: &str, host: &str) -> Result<Vec<u8>> {
    if let Some(bracket) = host.rfind('[') {
        if bracket > 0 {
            return Err(Error::new("invalid IP-literal"));
        }
        return parse_ip_literal(host);
    }
    // Only http and https URLs must have a single colon.
    let port_start = match scheme {
        "http" | "https" => host.find(':'),
        _ => host.rfind(':'),
    };
    if let Some(at) = port_start {
        check_port(&host[at..])?;
    }
    Part::Host.unescape(host)
}

fn parse_ip_literal(host: &str) -> Result<Vec<u8>> {
    let Some(end) = host.rfind(']') else {
        return Err(Error::new("missing ']' in host"));
    };
    let port = &host[end + 1..];
    check_port(port)?;
    let address = &host[1..end];
    let zone_start = address.find("%25").unwrap_or(address.len());
    let mut address_text = Part::Host.unescape(&address[..zone_start])?;
    address_text.extend(Part::Zone.unescape(&address[zone_start..])?);

    let text = decode_utf8(&address_text);
    let (ip, zone) = match text.split_once('%') {
        Some((ip, zone)) => (ip, Some(zone)),
        None => (text.as_str(), None),
    };
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V6(_)) if zone != Some("") => {}
        Ok(IpAddr::V4(_)) if zone.is_none() => return Err(Error::new("invalid IP-literal")),
        _ => {
            return Err(Error::from_display(format!(
                "invalid host: ParseAddr({}): unable to parse IP",
                quote(&text)
            )));
        }
    }
    Ok([b"[", address_text.as_slice(), b"]", port.as_bytes()].concat())
}

/// `HTTPLoopbackOrLocalhost`, for the redirect URIs of native apps.
pub fn parse_loopback(raw_url: &str) -> Option<Url> {
    let url = Url::parse(raw_url).ok()?;
    let is_http = url.scheme == "http" || url.scheme == "https";
    (is_http && is_loopback(url.hostname())).then_some(url)
}

fn is_loopback(hostname: &[u8]) -> bool {
    if hostname == b"localhost" {
        return true;
    }
    let address = str::from_utf8(hostname)
        .ok()
        .and_then(|text| text.parse().ok());
    address.is_some_and(|address: IpAddr| address.to_canonical().is_loopback())
}

/// `equalURI`: the port and the host may differ between two loopback URLs.
pub fn is_same_target(a: &Url, b: &Url) -> bool {
    a.path == b.path && a.raw_query == b.raw_query
}
