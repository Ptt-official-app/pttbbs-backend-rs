use super::claims::{SpaceDelimitedArray, Time};
use super::userinfo::{Locale, UserInfo};
use crate::go_struct;

go_struct! {
    /// The fields that the backend sets. The Go type has all standard claims.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IntrospectionResponse {
        pub active: bool => Active json:"active";
        pub scope: SpaceDelimitedArray => Scope json:"scope,omitempty";
        pub client_id: String => ClientID json:"client_id,omitempty";
        pub expiration: Time => Expiration json:"exp,omitempty";
        pub subject: String => Subject json:"sub,omitempty";
        pub username: String => Username json:"username,omitempty";
        pub name: String => Name json:"name,omitempty";
        pub given_name: String => GivenName json:"given_name,omitempty";
        pub family_name: String => FamilyName json:"family_name,omitempty";
        pub locale: Option<Locale> => Locale json:"locale,omitempty";
        pub preferred_username: String => PreferredUsername json:"preferred_username,omitempty";
        pub email: String => Email json:"email,omitempty";
        pub email_verified: bool => EmailVerified json:"email_verified,omitempty";
    }
}

impl IntrospectionResponse {
    pub fn set_user_info(&mut self, user_info: UserInfo) {
        self.subject = user_info.subject;
        self.username = user_info.preferred_username.clone();
        self.name = user_info.name;
        self.given_name = user_info.given_name;
        self.family_name = user_info.family_name;
        self.locale = user_info.locale;
        self.preferred_username = user_info.preferred_username;
        self.email = user_info.email;
        self.email_verified = user_info.email_verified;
    }
}
