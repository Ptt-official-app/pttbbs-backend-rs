use super::*;
use crate::go_test;
use crate::gocompat::Slice;

#[test]
fn test_sort_user_favorites_stable() {
    let _t = go_test!("TestSortUserFavoritesStable");
    // Go compares pointers. Here `the_id` tells the first from the third one.
    let [first, second, third] = [(2, 1), (1, 2), (2, 3)].map(|(fav_idx, the_id)| UserFavorites {
        fav_idx,
        the_id,
        ..Default::default()
    });
    let sorted = |mut favorites: Slice<UserFavorites>, ascending| {
        sort_user_favorites_by_fav_idx(&mut favorites, ascending);
        favorites
    };
    let input = Slice::from(vec![first.clone(), second.clone(), third.clone()]);
    assert_eq!(
        *sorted(input.clone(), true),
        [second.clone(), first.clone(), third.clone()]
    );
    assert_eq!(*sorted(input, false), [first, third, second]);

    assert!(sorted(Slice::nil(), true).is_nil());
    let empty = sorted(Slice::from(vec![]), false);
    assert!(!empty.is_nil() && empty.is_empty());
}
