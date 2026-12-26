use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptt::fav::FAVT_BOARD;
use crate::pttbbs::ptttype::Bid;
use crate::testutil::{block_on, fixture};
use crate::types::NanoTS;

#[test]
fn test_get_user_favorite_ids_by_pttbids() {
    let t = go_test!("TestGetUserFavoriteIDsByPttbids");
    let _state = setup_test();

    let mtime = NanoTS(1234567890000000000);
    let user_favorites: Slice<UserFavorites> = fixture::schema_var("testUserFavorites0");
    block_on(update_user_favorites(
        &"SYSOP".into(),
        0,
        &user_favorites,
        mtime,
        mtime,
    ))
    .unwrap();

    let expected = [(1, ""), (9, ""), (1, ":2")].map(|(the_id, level_idx)| UserFavoriteID {
        user_id: "SYSOP".into(),
        mtime,
        level_idx: level_idx.into(),
        the_type: FAVT_BOARD,
        the_id,
        ..Default::default()
    });
    t.run_async("", async {
        let pttbids = Slice::from(vec![Bid(1), Bid(9), Bid(10)]);
        let got = get_user_favorite_ids_by_pttbids(&"SYSOP".into(), 0, &pttbids, mtime).await;
        assert_eq!(got, Ok(Slice::from(expected.to_vec())));
    });
}
