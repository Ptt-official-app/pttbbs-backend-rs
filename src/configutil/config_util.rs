use std::sync::{PoisonError, RwLock};

use super::errors::ERR_INVALID_INI;
use super::viper::Viper;
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, Duration, Slice};

/// The ini file of the backend. go-pttbbs has its own in `pttbbs::configutil`.
pub static CONFIG: ConfigSource = ConfigSource::new();

/// Loads the ini file for go-pttbbs and for the backend, which search different directories.
pub fn init_viper(filename: &str) -> Result<()> {
    crate::pttbbs::configutil::init_viper(filename)?;
    CONFIG.read(filename, &["/etc/go-pttbbs", "/etc/pttbbs-backend", "."])
}

/// A loaded ini file. Before one is loaded, no value is set and the defaults stay.
#[derive(Default)]
pub struct ConfigSource(RwLock<Option<Viper>>);

impl ConfigSource {
    pub const fn new() -> Self {
        ConfigSource(RwLock::new(None))
    }

    pub(crate) fn read(&self, filename: &str, paths: &[&str]) -> Result<()> {
        let (name, extension) = filename.rsplit_once('.').ok_or(ERR_INVALID_INI)?;
        let current_dir = std::env::current_dir().unwrap_or_default();
        let paths: Vec<String> = paths
            .iter()
            .map(|path| match *path {
                "." => current_dir.to_string_lossy().into_owned(),
                path => path.to_string(),
            })
            .collect();
        let viper = Viper::read_in_config(name, extension, &paths)?;
        tracing::info!("viper keys: {:?}", viper.keys().collect::<Vec<_>>());
        self.replace(Some(viper));
        Ok(())
    }

    /// Swaps the loaded file and returns the previous one, so that a test can restore it.
    pub(crate) fn replace(&self, viper: Option<Viper>) -> Option<Viper> {
        let mut current = self.0.write().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut current, viper)
    }

    /// The value of a key, or None when the file does not set it. Go's `Set*Config(prefix, idx,
    /// orig)` is `get(prefix, idx).unwrap_or(orig)`.
    pub fn get<T: ConfigValue>(&self, prefix: &str, idx: &str) -> Option<T> {
        let viper = self.0.read().unwrap_or_else(PoisonError::into_inner);
        T::from_viper(viper.as_ref()?, prefix, idx)
    }
}

/// A type that Go has a `Set*Config` function for.
pub trait ConfigValue: Sized {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self>;
}

impl ConfigValue for String {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_string(prefix, idx)
    }
}

impl ConfigValue for Slice<String> {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        // "KEY =" in ini yields "", which must be an empty list, not [""].
        let value = viper.get_string(prefix, idx)?;
        let items = value.split(',').map(str::trim);
        Some(
            items
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect(),
        )
    }
}

impl ConfigValue for Bytes {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        Some(viper.get_string(prefix, idx)?.into_bytes().into())
    }
}

impl ConfigValue for bool {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_bool(prefix, idx)
    }
}

impl ConfigValue for isize {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_int(prefix, idx)
    }
}

impl ConfigValue for i64 {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_int64(prefix, idx)
    }
}

/// The file holds the plain number, in whatever unit the variable is named after.
impl ConfigValue for Duration {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_int64(prefix, idx).map(Duration)
    }
}

/// Sets the listed variables that the ini file has a value for, like the `config()` functions:
/// `load_config!(CONFIG, "pttbbs-backend:db" => TIMEOUT_MILLI_TS, REDIS_TIMEOUT_MILLI_TS);`.
#[macro_export]
macro_rules! load_config {
    ($source:expr, $prefix:expr => $($name:ident),* $(,)?) => {
        $(
            if let Some(value) = $source.get($prefix, stringify!($name)) {
                $name.set(value);
            }
        )*
    };
}
