//! go-querystring, which builds the query strings of GET requests to go-pttbbs.

use super::binding::Values;
use super::{GoStruct, GoValue};

/// `query.Values(params)`.
pub fn values(params: &dyn GoValue) -> Values {
    let mut out = Values::new();
    if let Some(params) = params.as_struct() {
        add_struct(&mut out, params, "");
    }
    out
}

fn add_struct(out: &mut Values, value: &dyn GoStruct, scope: &str) {
    for (i, meta) in value.fields().iter().enumerate() {
        let Some(tag) = &meta.url else { continue };
        let field = value.field(i);
        if tag.has("omitempty") && (field.is_empty() || field.reports_zero()) {
            continue;
        }
        let name = if scope.is_empty() {
            tag.name.to_string()
        } else {
            format!("{scope}[{}]", tag.name)
        };
        if let Some(items) = field.query_items() {
            if !items.is_empty() {
                out.entry(name).or_default().extend(items);
            }
        } else if let Some(nested) = field.as_struct() {
            add_struct(out, nested, &name);
        } else {
            out.entry(name).or_default().push(field.go_string());
        }
    }
}

/// `url.Values.Encode`.
pub fn encode(values: &Values) -> String {
    let mut pairs = Vec::new();
    for (key, items) in values {
        let key = query_escape(key);
        pairs.extend(
            items
                .iter()
                .map(|item| format!("{key}={}", query_escape(item))),
        );
    }
    pairs.join("&")
}

/// `url.QueryEscape`.
pub fn query_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `fmt.Sprint` of a struct: `{a b c}`.
pub fn struct_string(value: &dyn GoStruct) -> String {
    let fields: Vec<String> = (0..value.fields().len())
        .map(|i| value.field(i).go_string())
        .collect();
    format!("{{{}}}", fields.join(" "))
}
