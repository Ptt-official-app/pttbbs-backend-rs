//! gin's request binding. The error texts reach the client in the `Msg` of a 400 response.

use std::collections::BTreeMap;
use std::fmt;

use super::gostring::decode_utf8;
use super::strconv::quote;
use super::validate::validate;
use super::{Field, GoStruct, GoValue, json};

/// `url.Values`.
pub type Values = BTreeMap<String, Vec<String>>;

const MAX_QUERY_PARAMS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindError(String);

impl fmt::Display for BindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BindError {}

/// `c.ShouldBindJSON`. An empty body gives `EOF`.
pub fn bind_json(body: &[u8], target: &mut dyn GoValue) -> Result<(), BindError> {
    json::from_stream(body, target).map_err(|e| BindError(e.to_string()))?;
    validate(target).map_err(BindError)
}

/// `c.ShouldBindQuery`. Malformed parts of the query are ignored.
pub fn bind_query(raw_query: &str, target: &mut dyn GoValue) -> Result<(), BindError> {
    let (values, _) = parse_query(raw_query.as_bytes());
    bind_values(&values, "form", target)
}

/// `c.ShouldBindWith(params, binding.Form)`. Unlike a query binding, malformed input is an error.
///
/// `form_body` is the urlencoded body. After a failed `bind_json` the Go decoder has already
/// read the body, so `FormJSON` passes an empty one and only query values arrive.
pub fn bind_form(
    raw_query: &str,
    form_body: &[u8],
    target: &mut dyn GoValue,
) -> Result<(), BindError> {
    let (mut values, body_error) = parse_query(form_body);
    let (query, query_error) = parse_query(raw_query.as_bytes());
    if let Some(error) = body_error.or(query_error) {
        return Err(BindError(error));
    }
    for (key, items) in query {
        values.entry(key).or_default().extend(items);
    }
    bind_form_values(&values, target)
}

/// The same for a form that has already been read.
pub fn bind_form_values(values: &Values, target: &mut dyn GoValue) -> Result<(), BindError> {
    bind_values(values, "form", target)
}

/// `c.ShouldBindUri`, with the path parameters of the matched route.
pub fn bind_uri<'a>(
    params: impl IntoIterator<Item = (&'a str, &'a str)>,
    target: &mut dyn GoValue,
) -> Result<(), BindError> {
    let values = params
        .into_iter()
        .map(|(key, value)| (key.to_string(), vec![value.to_string()]))
        .collect();
    bind_values(&values, "uri", target)
}

fn bind_values(values: &Values, tag: &str, target: &mut dyn GoValue) -> Result<(), BindError> {
    if let Some(result) = target.with_struct_mut(&mut |fields| map_struct(fields, values, tag)) {
        result.map_err(BindError)?;
    }
    validate(target).map_err(BindError)
}

fn map_struct(target: &mut dyn GoStruct, values: &Values, tag: &str) -> Result<bool, String> {
    let mut is_set = false;
    for (i, field) in target.fields().iter().enumerate() {
        if field.tag(tag) != "-" {
            is_set |= map_field(target.field_mut(i), field, values, tag)?;
        }
    }
    Ok(is_set)
}

fn map_field(
    target: &mut dyn GoValue,
    field: &'static Field,
    values: &Values,
    tag: &str,
) -> Result<bool, String> {
    let mut parts = field.tag(tag).split(',');
    let name = parts
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(field.go_name);
    let default = parts.find_map(|option| option.strip_prefix("default="));

    let found = values.get(name);
    if found.is_some() || default.is_some() {
        set_field(
            target,
            found.map(Vec::as_slice),
            default.unwrap_or_default(),
        )?;
        return Ok(true);
    }
    target
        .with_struct_mut(&mut |fields| map_struct(fields, values, tag))
        .unwrap_or(Ok(false))
}

fn set_field(
    target: &mut dyn GoValue,
    found: Option<&[String]>,
    default: &str,
) -> Result<(), String> {
    let as_slice = match found {
        Some(items) => target.form_set_all(items),
        None => {
            let items: Vec<String> = default.split([';', ',']).map(str::to_string).collect();
            target.form_set_all(&items)
        }
    };
    if let Some(result) = as_slice {
        return result;
    }
    let value = found
        .and_then(<[String]>::first)
        .filter(|value| !value.is_empty())
        .map_or(default, String::as_str);
    target.form_set(value)
}

/// `url.ParseQuery`: the values that could be parsed, and the error Go reports.
pub fn parse_query(query: &[u8]) -> (Values, Option<String>) {
    let mut values = Values::new();
    let mut error = None;
    if query.iter().filter(|b| **b == b'&').count() + 1 > MAX_QUERY_PARAMS {
        return (
            values,
            Some("number of URL query parameters exceeded limit".to_string()),
        );
    }
    for pair in query.split(|b| *b == b'&') {
        if pair.contains(&b';') {
            // Go overwrites an earlier error here, and only here.
            error = Some("invalid semicolon separator in query".to_string());
            continue;
        }
        if pair.is_empty() {
            continue;
        }
        let split = pair.iter().position(|b| *b == b'=');
        let (key, value) = match split {
            Some(at) => (&pair[..at], &pair[at + 1..]),
            None => (pair, &pair[..0]),
        };
        match query_unescape(key).and_then(|key| query_unescape(value).map(|value| (key, value))) {
            Ok((key, value)) => values.entry(key).or_default().push(value),
            Err(escape_error) => {
                error.get_or_insert(escape_error);
            }
        }
    }
    (values, error)
}

/// `url.QueryUnescape`. Bytes that are not valid UTF-8 become U+FFFD.
pub fn query_unescape(text: &[u8]) -> Result<String, String> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((&b, tail)) = rest.split_first() {
        match b {
            b'%' => {
                let digit = |at: usize| tail.get(at).and_then(|d| (*d as char).to_digit(16));
                let (Some(high), Some(low)) = (digit(0), digit(1)) else {
                    let escape = &rest[..rest.len().min(3)];
                    return Err(format!(
                        "invalid URL escape {}",
                        quote(&decode_utf8(escape))
                    ));
                };
                out.push((high << 4 | low) as u8);
                rest = &tail[2..];
            }
            b'+' => {
                out.push(b' ');
                rest = tail;
            }
            b => {
                out.push(b);
                rest = tail;
            }
        }
    }
    Ok(decode_utf8(&out))
}
