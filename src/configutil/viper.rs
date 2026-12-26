//! The parts of spf13/viper and spf13/cast that the config goes through.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::ini::IniFile;
use crate::gocompat::error::{Error, Result, read_file};
use crate::gocompat::strconv::{parse_bool, parse_float, parse_int};

/// viper looks for `<name>.<extension>` in this order and reads the first file it finds as the
/// type that was asked for.
const SUPPORTED_EXTENSIONS: [&str; 12] = [
    "json",
    "toml",
    "yaml",
    "yml",
    "properties",
    "props",
    "prop",
    "hcl",
    "tfvars",
    "dotenv",
    "env",
    "ini",
];

/// Config values by `section.key`, both in lower case.
#[derive(Debug, Clone, Default)]
pub struct Viper {
    values: BTreeMap<String, String>,
}

impl Viper {
    /// `ReadInConfig`: searches `<name>.<extension>` in the directories in turn.
    pub fn read_in_config(name: &str, extension: &str, paths: &[String]) -> Result<Self> {
        let file = find_config_file(name, paths).ok_or_else(|| {
            Error::from_display(format!(
                "Config File \"{name}\" Not Found in \"[{}]\"",
                paths.join(" ")
            ))
        })?;
        if extension != "ini" {
            return Err(Error::from_display(format!(
                "Unsupported Config Type \"{extension}\""
            )));
        }
        Self::read_config(&read_file(&file)?)
    }

    /// `ReadConfig` for the ini type.
    pub fn read_config(content: &[u8]) -> Result<Self> {
        let file = IniFile::parse(content)
            .map_err(|e| Error::from_display(format!("While parsing config: {e}")))?;
        let mut viper = Viper::default();
        for (section, key, value) in file.entries() {
            viper.set(&format!("{section}.{key}"), &value);
        }
        Ok(viper)
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.values.insert(key.to_lowercase(), value.to_string());
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// The value of `<prefix>.<idx>`, or None when it is not set.
    pub fn get_string(&self, prefix: &str, idx: &str) -> Option<String> {
        self.values
            .get(&format!("{prefix}.{idx}").to_lowercase())
            .cloned()
    }

    pub fn get_bool(&self, prefix: &str, idx: &str) -> Option<bool> {
        self.get_string(prefix, idx)
            .map(|value| parse_bool(&value).unwrap_or_default())
    }

    pub fn get_int64(&self, prefix: &str, idx: &str) -> Option<i64> {
        self.get_string(prefix, idx)
            .map(|value| parse_int(trim_decimal(&value), 0, 64).unwrap_or_default())
    }

    pub fn get_int(&self, prefix: &str, idx: &str) -> Option<isize> {
        self.get_int64(prefix, idx).map(|value| value as isize)
    }

    pub fn get_float64(&self, prefix: &str, idx: &str) -> Option<f64> {
        self.get_string(prefix, idx)
            .map(|value| parse_float(&value, 64).unwrap_or_default())
    }
}

fn find_config_file(name: &str, paths: &[String]) -> Option<String> {
    paths
        .iter()
        .flat_map(|path| {
            // Joined as text: Go also looks for an absolute name below every search path.
            SUPPORTED_EXTENSIONS
                .iter()
                .map(move |extension| format!("{path}/{name}.{extension}"))
                .chain([format!("{path}/{name}")])
        })
        .find(|file| Path::new(file).exists() && !Path::new(file).is_dir())
}

static DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([-+]?[0-9]*)(\.[0-9]*)?$").expect("the pattern is a constant"));

/// cast drops the fraction of a number before it parses an integer, so `1.9` is 1 and `.5` is 0.
fn trim_decimal(value: &str) -> &str {
    let Some(integer) = DECIMAL.captures(value).and_then(|c| c.get(1)) else {
        return value;
    };
    match integer.as_str() {
        "" | "-" | "+" => "0",
        integer => integer,
    }
}
