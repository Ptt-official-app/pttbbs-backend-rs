use std::error::Error as StdError;

use lettre::transport::smtp::Error as SmtpError;
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::extension::{ClientId, Extension};
use lettre::transport::smtp::response::{Code, Response};
use tokio::net::TcpStream;

#[cfg(test)]
use super::backend::replacement;
use super::net::dial_error;
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::quote;
use crate::types::{BBSNAME, EMAIL_FROM, EMAIL_SERVER, SENDER_SUFFIX};

/// The longest encoded word is 75 characters (RFC 2047, section 2).
const MAX_ENCODED_CONTENT: usize = 75 - "=?UTF-8?q?".len() - "?=".len();
const MAX_BASE64_BYTES: usize = MAX_ENCODED_CONTENT / 4 * 3;

const ERR_LINE_BREAK: Error = Error::new("smtp: A line must not contain CR or LF");

/// Sends `content`, which is HTML, through `EMAIL_SERVER`. Does nothing when a test has replaced
/// the backend.
pub async fn send_email(rcpts: &[&str], title: &str, content: &str) -> Result<()> {
    #[cfg(test)]
    if replacement().is_some() {
        return Ok(());
    }

    let from_address = EMAIL_FROM.get();
    let from_name = BBSNAME.get() + &SENDER_SUFFIX.get();
    let to: Vec<String> = rcpts.iter().map(|each| address("", each)).collect();
    let message = format!(
        "From: {}\r\n\
         To: {}\r\n\
         Subject: {}\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/html; charset=\"utf-8\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         {}",
        address(&from_name, &from_address),
        to.join(", "),
        encode_rfc2047(title),
        Encoding::Std.encode(content.as_bytes())
    );
    send_mail(&EMAIL_SERVER.get(), &from_address, rcpts, &message).await
}

/// Go's `smtp.SendMail` without authentication.
async fn send_mail(server: &str, from: &str, to: &[&str], message: &str) -> Result<()> {
    if std::iter::once(&from)
        .chain(to)
        .any(|line| line.contains(['\r', '\n']))
    {
        return Err(ERR_LINE_BREAK);
    }
    let Some((host, port)) = server.rsplit_once(':') else {
        return Err(Error::from_display(format!(
            "dial tcp: address {server}: missing port in address"
        )));
    };
    let host = host.trim_matches(['[', ']']);
    let port: u16 = port
        .parse()
        .map_err(|_| Error::from_display(format!("dial tcp: lookup tcp/{port}: unknown port")))?;
    let stream = match TcpStream::connect((host, port)).await {
        Ok(stream) => stream,
        Err(e) => return Err(Error::from_display(dial_error(host, port, &e).await)),
    };

    let hello_name = ClientId::Domain("localhost".to_string());
    let mut connection = AsyncSmtpConnection::connect_with_transport(Box::new(stream), &hello_name)
        .await
        .map_err(smtp_error)?;
    if connection.can_starttls() {
        let tls = TlsParameters::new(host.to_string()).map_err(smtp_error)?;
        connection
            .starttls(tls, &hello_name)
            .await
            .map_err(smtp_error)?;
    }

    let mut options = String::new();
    let extensions = connection.server_info();
    if extensions.supports_feature(Extension::EightBitMime) {
        options.push_str(" BODY=8BITMIME");
    }
    if extensions.supports_feature(Extension::SmtpUtfEight) {
        options.push_str(" SMTPUTF8");
    }
    let mail = format!("MAIL FROM:<{from}>{options}\r\n");
    expect("250", connection.command(mail).await)?;
    for address in to {
        let rcpt = format!("RCPT TO:<{address}>\r\n");
        expect("25", connection.command(rcpt).await)?;
    }
    expect("354", connection.command("DATA\r\n").await)?;
    expect("250", connection.message(message.as_bytes()).await)?;
    expect("221", connection.command("QUIT\r\n").await)
}

fn expect(code: &str, response: std::result::Result<Response, SmtpError>) -> Result<()> {
    let response = response.map_err(smtp_error)?;
    if response.code().to_string().starts_with(code) {
        return Ok(());
    }
    let message: Vec<&str> = response.message().collect();
    Err(text_proto_error(response.code(), &message.join("\n")))
}

fn text_proto_error(code: Code, message: &str) -> Error {
    Error::from_display(format!("{code} {}", quote(message)))
}

fn smtp_error(error: SmtpError) -> Error {
    match (error.status(), error.source()) {
        (Some(code), Some(message)) => text_proto_error(code, &message.to_string()),
        (_, Some(source)) => Error::from_display(source),
        _ => Error::from_display(error),
    }
}

/// `mail.Address.String`.
pub(super) fn address(name: &str, address: &str) -> String {
    let (local, domain) = address.rsplit_once('@').unwrap_or((address, ""));
    let is_plain = |(i, c): (usize, char)| {
        let is_inner_dot =
            || c == '.' && i > 0 && !local[..i].ends_with('.') && i < local.len() - 1;
        is_visible(c) && !".()<>[]:;@\\,\"".contains(c) || is_inner_dot()
    };
    let local = if local.char_indices().all(is_plain) {
        local.to_string()
    } else {
        quote_string(local)
    };
    let address = format!("<{local}@{domain}>");
    if name.is_empty() {
        return address;
    }
    let name = if name.chars().all(|c| matches!(c, ' '..='~' | '\t')) {
        quote_string(name)
    } else if name.contains(|c| "\"#$%&'(),.:;<>@[]^`{|}~".contains(c)) {
        encode_rfc2047(name)
    } else {
        q_encode(name)
    };
    format!("{name} {address}")
}

fn is_visible(c: char) -> bool {
    matches!(c, '!'..='~') || !c.is_ascii()
}

fn quote_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        if is_visible(c) || c == ' ' || c == '\t' {
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// `mime.BEncoding.Encode("utf-8", text)`: in words of at most 75 characters.
pub fn encode_rfc2047(text: &str) -> String {
    if text.chars().all(|c| matches!(c, ' '..='~' | '\t')) {
        return text.to_string();
    }
    let encode = |word: &str| format!("=?utf-8?b?{}?=", Encoding::Std.encode(word.as_bytes()));
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        // Characters must not be split across words.
        if word.len() + c.len_utf8() > MAX_BASE64_BYTES {
            words.push(encode(&word));
            word.clear();
        }
        word.push(c);
    }
    words.push(encode(&word));
    words.join(" ")
}

/// `mime.QEncoding.Encode("utf-8", text)` for a text that needs it.
fn q_encode(text: &str) -> String {
    let mut out = String::from("=?utf-8?q?");
    let mut length = 0;
    for c in text.chars() {
        let encoded = match c {
            ' ' => "_".to_string(),
            '!'..='~' if !"=?_".contains(c) => c.to_string(),
            _ => {
                let mut buffer = [0; 4];
                let bytes = c.encode_utf8(&mut buffer).bytes();
                bytes.map(|b| format!("={b:02X}")).collect()
            }
        };
        if length + encoded.len() > MAX_ENCODED_CONTENT {
            out.push_str("?= =?utf-8?q?");
            length = 0;
        }
        length += encoded.len();
        out.push_str(&encoded);
    }
    out.push_str("?=");
    out
}
