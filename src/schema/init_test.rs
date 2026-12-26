use super::*;
use crate::gocompat::Map;
use crate::gocompat::error::Error;
use crate::{go_struct, go_test};

go_struct! {
    struct Whole {
        name: String => Name bson: "name";
        count: isize => Count bson: "count,omitempty";
        untagged: isize => Untagged;
    }

    struct Part {
        count: isize => Count bson: "count";
    }

    struct UnknownField {
        name: String => Name bson: "name";
        other: String => Other bson: "other";
    }

    struct OtherName {
        name: String => Name bson: "title";
    }
}

#[test]
fn test_get_bson_name() {
    let t = go_test!("Test_getBSONName");
    t.run("", || {
        assert_eq!(get_bson_name::<Article>("BBoardID"), "bid")
    });
}

#[test]
fn test_get_fields() {
    let t = go_test!("Test_getFields");
    t.run("", || {
        let expected = ["content_mtime_nano_ts", "deleted"];
        let expected = expected.map(|name| (name.to_string(), true));
        assert_eq!(
            get_fields::<Article, ArticleContentMTime>(),
            expected.into_iter().collect()
        );
    });
}

#[test]
fn test_assert_fields() {
    let t = go_test!("Test_assertFields");
    for result in [
        assert_fields::<Article, ArticleQuery>(),
        assert_fields::<Article, ArticleContentMTime>(),
        assert_fields::<Article, ArticleContentInfo>(),
    ] {
        t.run("", || assert_eq!(result, Ok(())));
    }
}

#[test]
fn test_assert_all_fields() {
    let t = go_test!("Test_assertAllFields");
    t.run("", || assert_eq!(init::assert_all_fields(), Ok(())));
}

#[test]
fn the_bson_name_comes_from_the_tag() {
    assert_eq!(get_bson_name::<Whole>("Name"), "name");
    assert_eq!(get_bson_name::<Whole>("Count"), "count");
    assert_eq!(get_bson_name::<Whole>("Untagged"), "");
    assert_eq!(get_bson_name::<Whole>("Unknown"), "");
}

#[test]
fn the_projection_has_the_names_of_the_whole_type() {
    let names = |fields: Map<String, bool>| -> Vec<(String, bool)> {
        fields.iter().map(|(k, v)| (k.clone(), *v)).collect()
    };
    assert_eq!(
        names(get_fields::<Whole, Part>()),
        [("count".to_string(), true)]
    );
}

#[test]
fn a_part_must_have_the_fields_of_the_whole_type() {
    assert_eq!(assert_fields::<Whole, Part>(), Ok(()));
    assert_eq!(
        assert_fields::<Whole, UnknownField>(),
        Err(Error::new(
            "invalid fieldName: (UnknownField/Whole): field: Other"
        ))
    );
    assert_eq!(
        assert_fields::<Whole, OtherName>(),
        Err(Error::new(
            "invalid bsonName: (OtherName/Whole): field: Name bson: title expected: name "
        ))
    );
}
