/// Declares a struct together with its Go field names and tags.
///
/// ```ignore
/// go_struct! {
///     #[derive(Debug, Clone, PartialEq)]
///     pub struct LoginParams {
///         pub client_id: String => ClientID json:"client_id" form:"client_id";
///         pub bid: Bid => Bid json:"bid" uri:"bid" binding:"required";
///     }
/// }
/// ```
///
/// The tags are copied from Go. A field without a tag for some format gets Go's default name.
/// `Default` is implemented by the macro and is Go's zero value. The package in error messages
/// comes from the module the struct is declared in.
#[macro_export]
macro_rules! go_struct {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                $field_vis:vis $field:ident: $ty:ty => $go_name:ident $($key:ident: $tag:literal)*;
            )*
        }
    )*) => {$(
        $(#[$meta])*
        #[derive(Default)]
        $vis struct $name {
            $($(#[$field_meta])* $field_vis $field: $ty,)*
        }

        impl $crate::gocompat::GoStruct for $name {
            fn struct_name(&self) -> &'static str {
                stringify!($name)
            }

            fn struct_type(&self) -> String {
                format!(
                    "{}.{}",
                    $crate::gocompat::package_name(module_path!()),
                    stringify!($name)
                )
            }

            fn fields(&self) -> &'static [$crate::gocompat::Field] {
                static FIELDS: std::sync::LazyLock<Vec<$crate::gocompat::Field>> =
                    std::sync::LazyLock::new(|| vec![$(
                        $crate::gocompat::Field::new(
                            stringify!($go_name),
                            &[$((stringify!($key), $tag)),*],
                        ),
                    )*]);
                &FIELDS
            }

            #[allow(unused_assignments, unused_mut, unused_variables)]
            fn field(&self, index: usize) -> &dyn $crate::gocompat::GoValue {
                let mut position = 0;
                $(
                    if index == position {
                        return &self.$field;
                    }
                    position += 1;
                )*
                panic!("field {index} is out of range")
            }

            #[allow(unused_assignments, unused_mut, unused_variables)]
            fn field_mut(&mut self, index: usize) -> &mut dyn $crate::gocompat::GoValue {
                let mut position = 0;
                $(
                    if index == position {
                        return &mut self.$field;
                    }
                    position += 1;
                )*
                panic!("field {index} is out of range")
            }
        }

        impl $crate::gocompat::GoValue for $name {
            fn go_type(&self) -> String {
                $crate::gocompat::GoStruct::struct_type(self)
            }

            fn is_zero(&self) -> bool {
                $crate::gocompat::structs::is_zero(self)
            }

            fn is_empty(&self) -> bool {
                false
            }

            fn json_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<()> {
                $crate::gocompat::structs::json_encode(self, out)
            }

            fn json_decode(
                &mut self,
                decoder: &mut $crate::gocompat::json::decode::Decoder<'_>,
            ) -> $crate::gocompat::json::decode::DecodeResult {
                $crate::gocompat::structs::json_decode(self, decoder)
            }

            fn bson_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<u8> {
                $crate::gocompat::structs::bson_encode(self, out)
            }

            fn bson_decode(
                &mut self,
                value: $crate::gocompat::bson::RawValue<'_>,
            ) -> ::std::result::Result<(), $crate::gocompat::bson::DecodeError> {
                if value.is_null() {
                    *self = Self::default();
                    return Ok(());
                }
                $crate::gocompat::structs::bson_decode(self, value)
            }

            fn form_set(&mut self, value: &str) -> ::std::result::Result<(), String> {
                $crate::gocompat::json::from_slice(value.as_bytes(), self).map_err(|e| e.to_string())
            }

            fn go_string(&self) -> String {
                $crate::gocompat::query::struct_string(self)
            }

            fn as_struct(&self) -> Option<&dyn $crate::gocompat::GoStruct> {
                Some(self)
            }

            fn with_struct_mut(
                &mut self,
                visit: &mut dyn FnMut(&mut dyn $crate::gocompat::GoStruct) -> ::std::result::Result<bool, String>,
            ) -> Option<::std::result::Result<bool, String>> {
                Some(visit(self))
            }
        }
    )*};
}

/// Declares a named Go type over another type, such as `type NanoTS int64`.
///
/// ```ignore
/// go_newtype! {
///     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
///     pub struct NanoTS(pub i64);
/// }
/// ```
///
/// A type with a Go `String()` method names the Rust function that ports it, because Go prints
/// such values with it: `pub struct Bid(pub i32) with Bid::string;`.
#[macro_export]
macro_rules! go_newtype {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident($inner_vis:vis $inner:ty) $(with $string:path)?;
    )*) => {$(
        $(#[$meta])*
        #[derive(Default)]
        $vis struct $name($inner_vis $inner);

        impl From<$inner> for $name {
            fn from(value: $inner) -> Self {
                Self(value)
            }
        }

        impl $crate::gocompat::GoValue for $name {
            fn go_type(&self) -> String {
                format!(
                    "{}.{}",
                    $crate::gocompat::package_name(module_path!()),
                    stringify!($name)
                )
            }

            fn is_zero(&self) -> bool {
                $crate::gocompat::GoValue::is_zero(&self.0)
            }

            fn is_empty(&self) -> bool {
                $crate::gocompat::GoValue::is_empty(&self.0)
            }

            fn json_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<()> {
                $crate::gocompat::GoValue::json_encode(&self.0, out)
            }

            fn json_decode(
                &mut self,
                decoder: &mut $crate::gocompat::json::decode::Decoder<'_>,
            ) -> $crate::gocompat::json::decode::DecodeResult {
                $crate::gocompat::GoValue::json_decode(&mut self.0, decoder)
            }

            fn bson_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<u8> {
                $crate::gocompat::GoValue::bson_encode(&self.0, out)
            }

            fn bson_decode(
                &mut self,
                value: $crate::gocompat::bson::RawValue<'_>,
            ) -> ::std::result::Result<(), $crate::gocompat::bson::DecodeError> {
                $crate::gocompat::GoValue::bson_decode(&mut self.0, value)
            }

            fn form_set(&mut self, value: &str) -> ::std::result::Result<(), String> {
                $crate::gocompat::GoValue::form_set(&mut self.0, value)
            }

            fn form_set_all(&mut self, values: &[String]) -> Option<::std::result::Result<(), String>> {
                $crate::gocompat::GoValue::form_set_all(&mut self.0, values)
            }

            #[allow(unreachable_code)]
            fn go_string(&self) -> String {
                $(return $string(self);)?
                $crate::gocompat::GoValue::go_string(&self.0)
            }

            fn query_items(&self) -> Option<Vec<String>> {
                $crate::gocompat::GoValue::query_items(&self.0)
            }
        }
    )*};
}

/// What a Go `type X string` can do without conversion: `X::from("a")`, `x == "a"`, printing, and
/// being a map key. Use it on a `go_newtype!` over `String`.
#[macro_export]
macro_rules! go_string_type {
    ($($name:ident),*) => {$(
        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                $name(value.to_string())
            }
        }

        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        $crate::go_map_key!($name);
    )*};
}

/// Lets a string or integer `go_newtype!` be the key type of a [`Map`](crate::gocompat::Map).
#[macro_export]
macro_rules! go_map_key {
    ($($name:ident),*) => {$(
        impl $crate::gocompat::MapKey for $name {
            fn to_key(&self) -> String {
                $crate::gocompat::MapKey::to_key(&self.0)
            }

            fn from_key(key: &str) -> Option<Self> {
                $crate::gocompat::MapKey::from_key(key).map(Self)
            }
        }
    )*};
}
