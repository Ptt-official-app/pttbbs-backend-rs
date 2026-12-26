//! zitadel/schema, which decodes forms: names are not case-sensitive, the last value of a name
//! counts, and unknown names are ignored.

use super::form::Form;
use crate::gocompat::Slice;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::{parse_uint, quote};
use crate::oidc::oidc::claims::split_spaces;

pub struct Fields<'a> {
    items: Vec<Field<'a>>,
}

struct Field<'a> {
    name: String,
    sent_name: &'a str,
    value: &'a str,
}

impl<'a> Fields<'a> {
    pub fn new(form: &'a Form) -> Self {
        let items = form.values.iter().filter_map(|(name, values)| {
            Some(Field {
                name: fold(name),
                sent_name: name,
                value: values.last()?,
            })
        });
        Fields {
            items: items.collect(),
        }
    }

    fn find(&self, name: &str) -> Option<&Field<'a>> {
        self.items.iter().rfind(|field| field.name == name)
    }

    /// An empty value counts as a value.
    pub fn value(&self, name: &str) -> Option<&'a str> {
        self.find(name).map(|field| field.value)
    }

    pub fn text(&self, name: &str) -> String {
        let is_set = |field: &&Field| field.name == name && !field.value.is_empty();
        let field = self.items.iter().rfind(is_set);
        field.map_or(String::new(), |field| field.value.to_string())
    }

    /// The Go field of an embedded struct has a name too, but no value can be converted to a struct.
    pub fn reject_struct(&self, name: &str) -> Result<()> {
        if self.text(name).is_empty() {
            return Ok(());
        }
        Err(Error::from_display(format!(
            "schema: converter not found for {name}"
        )))
    }

    pub fn space_delimited(&self, name: &str) -> Slice<String> {
        self.value(name).map(split_spaces).unwrap_or_default()
    }

    pub fn uint(&self, name: &str) -> Result<Option<usize>> {
        let Some(field) = self.find(name) else {
            return Ok(None);
        };
        if field.value.is_empty() {
            return Ok(Some(0));
        }
        match parse_uint(field.value, 10, 64) {
            Ok(value) => Ok(Some(value as usize)),
            Err(_) => Err(Error::from_display(format!(
                "schema: error converting value for {}",
                quote(field.sent_name)
            ))),
        }
    }
}

/// `strings.EqualFold` also takes these letters for the ASCII ones.
fn fold(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'ſ' => 's',
            '\u{212A}' => 'k',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}
