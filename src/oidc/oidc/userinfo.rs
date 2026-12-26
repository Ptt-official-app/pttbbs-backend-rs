use super::super::language::Tag;
use super::claims::json_type;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::json::decode::JsonError;
use crate::gocompat::{GoValue, json};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locale(pub Tag);

json_type!(Locale, encode_locale, decode_locale);

fn encode_locale(tag: &Tag, out: &mut Vec<u8>) -> Result<()> {
    if tag.is_root() {
        out.extend_from_slice(b"null");
        return Ok(());
    }
    tag.json_encode(out)
}

fn decode_locale(target: &mut Locale, data: &[u8]) -> std::result::Result<(), JsonError> {
    if data == br#""""# {
        return Ok(());
    }
    json::from_slice(data, &mut target.0)
}

go_struct! {
    /// The fields that the backend sets. The Go type has all standard claims.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UserInfo {
        pub subject: String => Subject json:"sub,omitempty";
        pub name: String => Name json:"name,omitempty";
        pub given_name: String => GivenName json:"given_name,omitempty";
        pub family_name: String => FamilyName json:"family_name,omitempty";
        pub locale: Option<Locale> => Locale json:"locale,omitempty";
        pub preferred_username: String => PreferredUsername json:"preferred_username,omitempty";
        pub email: String => Email json:"email,omitempty";
        pub email_verified: bool => EmailVerified json:"email_verified,omitempty";
    }
}
