use super::testcases_test::{test_fav_meta0, test_fav_meta1};
use super::testinit::setup_test;
use super::*;
use crate::go_test;

#[test]
fn test_update_user_favorites_meta() {
    let t = go_test!("TestUpdateUserFavoritesMeta");
    let _state = setup_test();

    let cases = [
        (test_fav_meta0(), test_fav_meta0(), Ok(())),
        (test_fav_meta1(), test_fav_meta1(), Ok(())),
        (test_fav_meta0(), test_fav_meta1(), Err(ERR_NO_MATCH)),
    ];
    for (meta, expected, expected_result) in cases {
        t.run_async("", async {
            assert_eq!(update_user_favorites_meta(&meta).await, expected_result);
            let got = get_user_favorites_meta(&meta.user_id).await;
            assert_eq!(got, Ok(Some(expected)));
        });
    }
}
