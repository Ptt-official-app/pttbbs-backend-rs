use std::sync::{PoisonError, RwLock};

/// A Go package variable that the config, `SetIsTest` or a test can change at run time.
pub struct Global<T: 'static> {
    value: RwLock<Option<T>>,
    default: fn() -> T,
}

impl<T: Clone> Global<T> {
    pub const fn new(default: fn() -> T) -> Self {
        Global {
            value: RwLock::new(None),
            default,
        }
    }

    pub fn get(&self) -> T {
        let value = self.value.read().unwrap_or_else(PoisonError::into_inner);
        value.clone().unwrap_or_else(self.default)
    }

    pub fn set(&self, value: T) {
        self.replace(value);
    }

    /// Sets the value and returns the previous one, so that a test can restore it.
    pub fn replace(&self, value: T) -> T {
        let mut current = self.value.write().unwrap_or_else(PoisonError::into_inner);
        current.replace(value).unwrap_or_else(self.default)
    }

    #[cfg(test)]
    pub fn reset(&self) {
        *self.value.write().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Declares the variables of a Go `00-config.go` with their defaults.
///
/// ```ignore
/// config_vars! {
///     HTTP_HOST: String = "localhost:3457".into();
///     CSRF_TOKEN_TS: isize = 3600;
/// }
/// ```
///
/// Read them with `HTTP_HOST.get()`. In tests, `config_vars()` and `reset_config_vars()` are for
/// `testutil::config::assert_loads_like_go`.
#[macro_export]
macro_rules! config_vars {
    ($($(#[$meta:meta])* $name:ident: $ty:ty = $default:expr;)*) => {
        $(
            $(#[$meta])*
            pub static $name: $crate::configutil::Global<$ty> =
                $crate::configutil::Global::new(|| $default);
        )*

        #[cfg(test)]
        pub fn config_vars() -> std::collections::BTreeMap<String, serde_json::Value> {
            let to_json = |value: &dyn $crate::gocompat::GoValue| {
                serde_json::from_slice(&$crate::gocompat::json::to_vec(value).unwrap()).unwrap()
            };
            [$((stringify!($name).to_string(), to_json(&$name.get()))),*].into()
        }

        /// Puts every variable back to its default.
        #[cfg(test)]
        pub fn reset_config_vars() {
            $($name.reset();)*
        }
    };
}
