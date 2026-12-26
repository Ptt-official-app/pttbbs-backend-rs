//! Values from the tests of go-pttbbs.

use super::*;
use crate::pttbbs::bbs::{ArticleID, BBoardID, to_article_id, to_bboard_id};

#[test]
fn filenames_convert_to_article_numbers_and_back() {
    let cases = [
        ("M.1234567890.A.123", 0x0499_602d_2123, "19bWBI4Z"),
        ("M.1607937174.A.081", 0x05fd_72c9_6081, "1VrooM21"),
        ("M.1607202239.A.30D", 0x05fc_bf5b_f30d, "1Vo_M_CD"),
        ("M.1607202240.A.30D", 0x05fc_bf5c_030d, "1Vo_N0CD"),
        ("M.1607937174.A.082", 0x05fd_72c9_6082, "1VrooM22"),
    ];
    for (name, aidu, aidc) in cases {
        let filename = Filename_t::new(name.as_bytes());
        assert_eq!(filename.to_aidu(), Aidu(aidu), "{name}");
        assert_eq!(Aidu(aidu).to_fn(), filename, "{name}");
        assert_eq!(to_article_id(&filename), ArticleID::from(aidc), "{name}");
        assert_eq!(ArticleID::from(aidc).to_raw(), filename, "{name}");
    }
    assert_eq!(Aidu(0xffff_ffff_ffff).to_aidc(), Aidc(*b"________"));
    assert_eq!(Filename_t::new(b"SYSOP").to_aidu(), Aidu(0));
}

#[test]
fn board_ids_hold_the_bid_and_the_name() {
    let _serial = crate::testutil::serial();
    assert_eq!(BBoardID::from("10_WhoAmI").to_brdname(), "WhoAmI");
    assert_eq!(BBoardID::from("50_C_Chat").to_brdname(), "C_Chat");
    assert_eq!(
        to_bboard_id(Bid(6), &to_fixed(b"ALLPOST")),
        BBoardID::from("6_ALLPOST")
    );
    assert_eq!(to_bboard_id(Bid(0), &to_fixed(b"ALLPOST")).0, "");
    assert_eq!(
        BBoardID::from("x_ALLPOST")
            .to_raw()
            .unwrap_err()
            .to_string(),
        r#"strconv.Atoi: parsing "x": invalid syntax"#
    );
    assert_eq!(
        BBoardID::from("ALLPOST").to_raw().unwrap_err().to_string(),
        "invalid bboardID"
    );
}
