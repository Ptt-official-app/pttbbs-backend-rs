use super::*;
use crate::go_test;

#[test]
fn test_gen_random_int64() {
    let _t = go_test!("TestGenRandomInt64");

    for _ in 0..100 {
        let got = gen_random_int64(10).unwrap();
        assert!((0..10).contains(&got), "{got}");
    }

    for the_max in [0, -1] {
        assert_eq!(gen_random_int64(the_max), Err(ERR_INVALID_MAX));
    }
}

#[test]
fn random_strings_are_22_characters_and_start_with_a_letter_or_digit() {
    for _ in 0..1000 {
        let got = gen_random_string();
        assert_eq!(got.len(), 22);
        assert!(
            got.starts_with(|c: char| c.is_ascii_alphanumeric()),
            "{got}"
        );
        assert!(
            got.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        );
    }
}
