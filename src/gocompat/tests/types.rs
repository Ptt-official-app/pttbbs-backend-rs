//! The types of tools/gocompat/tests/types.go.

use serde_json::Value;

use crate::gocompat::{Bytes, Duration, GoString, Map, Slice, Time};
use crate::oidc::language::Tag;
use crate::oidc::oidc::{CodeChallenge, GrantType, ResponseMode, ResponseType};
use crate::oidc::op::{AccessTokenType, ApplicationType};
use crate::{go_map_key, go_newtype, go_struct};

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Number(pub i64);

    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Name(pub String);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Status(pub u8) with Status::string;
}

go_map_key!(Name);

impl Status {
    fn string(&self) -> String {
        format!("status-{}", self.0)
    }
}

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Inner {
        pub a: isize => A json:"a" bson:"a" url:"a" form:"a";
        pub b: Option<String> => B json:"b,omitempty" bson:"b,omitempty" url:"b,omitempty" form:"b";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Scalars {
        pub bool: bool => Bool json:"bool" bson:"bool" url:"bool" form:"bool" uri:"bool";
        pub int: isize => Int json:"int" bson:"int" url:"int" form:"int" uri:"int";
        pub int8: i8 => Int8 json:"int8" bson:"int8" url:"int8" form:"int8" uri:"int8";
        pub int16: i16 => Int16 json:"int16" bson:"int16" url:"int16" form:"int16" uri:"int16";
        pub int32: i32 => Int32 json:"int32" bson:"int32" url:"int32" form:"int32" uri:"int32";
        pub int64: i64 => Int64 json:"int64" bson:"int64" url:"int64" form:"int64" uri:"int64";
        pub uint: usize => Uint json:"uint" bson:"uint" url:"uint" form:"uint" uri:"uint";
        pub uint8: u8 => Uint8 json:"uint8" bson:"uint8" url:"uint8" form:"uint8" uri:"uint8";
        pub uint16: u16 => Uint16 json:"uint16" bson:"uint16" url:"uint16" form:"uint16" uri:"uint16";
        pub uint32: u32 => Uint32 json:"uint32" bson:"uint32" url:"uint32" form:"uint32" uri:"uint32";
        pub uint64: u64 => Uint64 json:"uint64" bson:"uint64" url:"uint64" form:"uint64" uri:"uint64";
        pub float32: f32 => Float32 json:"float32" bson:"float32" url:"float32" form:"float32" uri:"float32";
        pub float64: f64 => Float64 json:"float64" bson:"float64" url:"float64" form:"float64" uri:"float64";
        pub string: GoString => String json:"string" bson:"string" url:"string" form:"string" uri:"string";
        pub number: Number => Number json:"number" bson:"number" url:"number" form:"number" uri:"number";
        pub name: Name => Name json:"name" bson:"name" url:"name" form:"name" uri:"name";
        pub status: Status => Status json:"status" bson:"status" url:"status" form:"status" uri:"status";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Optional {
        pub bool: bool => Bool json:"bool,omitempty" bson:"bool,omitempty" url:"bool,omitempty";
        pub int: isize => Int json:"int,omitempty" bson:"int,omitempty" url:"int,omitempty";
        pub uint8: u8 => Uint8 json:"uint8,omitempty" bson:"uint8,omitempty" url:"uint8,omitempty";
        pub float64: f64 => Float64 json:"float64,omitempty" bson:"float64,omitempty" url:"float64,omitempty";
        pub string: String => String json:"string,omitempty" bson:"string,omitempty" url:"string,omitempty";
        pub name: Name => Name json:"name,omitempty" bson:"name,omitempty" url:"name,omitempty";
        pub items: Slice<isize> => Items json:"items,omitempty" bson:"items,omitempty" url:"items,omitempty";
        pub bytes: Bytes => Bytes json:"bytes,omitempty" bson:"bytes,omitempty" url:"-";
        pub pointer: Option<isize> => Pointer json:"pointer,omitempty" bson:"pointer,omitempty" url:"pointer,omitempty";
        pub inner: Inner => Inner json:"inner,omitempty" bson:"inner,omitempty" url:"inner,omitempty";
        pub inner_ptr: Option<Inner> => InnerPtr json:"inner_ptr,omitempty" bson:"inner_ptr,omitempty" url:"inner_ptr,omitempty";
        pub time: Time => Time json:"time,omitempty" bson:"time,omitempty" url:"time,omitempty";
        pub flags: Map<String, bool> => Flags json:"flags,omitempty" bson:"flags,omitempty" url:"-";
        pub any: Value => Any json:"any,omitempty" bson:"any,omitempty" url:"-";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Nested {
        pub items: Slice<Option<Inner>> => Items json:"items" bson:"items" url:"-";
        pub values: Slice<Inner> => Values json:"values" bson:"values" url:"-";
        pub matrix: Slice<Slice<Option<Inner>>> => Matrix json:"matrix" bson:"matrix" url:"-";
        pub inner: Inner => Inner json:"inner" bson:"inner" url:"inner";
        pub inner_ptr: Option<Inner> => InnerPtr json:"inner_ptr" bson:"inner_ptr" url:"inner_ptr";
        pub names: Slice<Name> => Names json:"names" bson:"names" url:"names";
        pub statuses: Slice<Option<Status>> => Statuses json:"statuses" bson:"statuses" url:"-";
        pub flags: Map<Name, bool> => Flags json:"flags" bson:"flags" url:"-";
        pub counts: Map<String, isize> => Counts json:"counts" bson:"counts" url:"-";
        pub bytes: Bytes => Bytes json:"bytes" bson:"bytes" url:"-";
        pub time: Time => Time json:"time" bson:"time" url:"time";
        pub duration: Duration => Duration json:"duration" bson:"duration" url:"-";
        pub any: Value => Any json:"any" bson:"any" url:"-";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct NoTags {
        pub client_id: String => ClientID;
        pub hidden: String => Hidden json:"-" bson:"-" url:"-" form:"-";
        pub dash: String => Dash json:"-," bson:"dash" form:"dash";
        pub kk: isize => Kk;
        pub ss: isize => Ss;
        pub nano_ts: i64 => NanoTS;
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Required {
        pub client_id: String => ClientID json:"client_id" form:"client_id" uri:"client_id" binding:"required";
        pub bid: Number => Bid json:"bid" form:"bid" uri:"bid" binding:"required";
        pub pointer: Option<bool> => Pointer json:"pointer" form:"pointer" uri:"pointer" binding:"required";
        pub names: Slice<String> => Names json:"names" form:"names" uri:"names" binding:"required";
        pub optional: String => Optional json:"optional" form:"optional" uri:"optional";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RequiredOuter {
        pub inner: Required => Inner json:"inner" binding:"required";
        pub ptr: Option<Required> => Ptr json:"ptr";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Oidc {
        pub challenge: Option<CodeChallenge> => Challenge json:"challenges" bson:"challenges" url:"-";
        pub mode: ResponseMode => Mode json:"mode" bson:"mode" url:"-";
        pub r#type: ResponseType => Type json:"type" bson:"type" url:"-";
        pub grants: Slice<GrantType> => Grants json:"grants" bson:"grants" url:"-";
        pub locale: Tag => Locale json:"locale" bson:"locale" url:"-";
        pub locales: Slice<Tag> => Locales json:"locales" bson:"locales" url:"-";
        pub app: ApplicationType => App json:"-" bson:"app" url:"-";
        pub token: AccessTokenType => Token json:"-" bson:"token" url:"-";
        pub apps: Slice<ApplicationType> => Apps json:"-" bson:"apps" url:"-";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Defaults {
        pub limit: isize => Limit json:"limit" form:"limit,default=10" url:"limit";
        pub desc: bool => Desc json:"desc" form:"desc,default=true" url:"desc";
        pub start: String => Start json:"start" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub names: Slice<String> => Names json:"names" form:"names,default=a;b" url:"names,omitempty";
        pub numbers: Slice<isize> => Numbers json:"numbers" form:"numbers";
        pub pointer: Option<isize> => Pointer json:"pointer" form:"pointer";
        pub plain: String => Plain;
        pub inner: Inner => Inner json:"inner";
        pub ptr: Option<Inner> => Ptr json:"ptr";
        pub time: Time => Time;
    }
}
