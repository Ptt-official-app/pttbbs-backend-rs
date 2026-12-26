use super::types::Time4;
use crate::gocompat::time::{Time, load_location};

/// The case of `TestTime4_Cdatelite` in go-pttbbs, and a year that starts earlier in Taipei.
#[test]
fn a_time_is_written_with_its_date_in_taipei() {
    assert_eq!(Time4(1234567890).cdatelite(), "02/14/2009 07:31:30");
    assert_eq!(Time4(1609430400).cdatelite(), "01/01/2021 00:00:00");
}

#[test]
fn a_year_depends_on_the_location() {
    let time = Time::from_unix(1609430400, 0);
    let year_in = |location| time.in_location(load_location(location).unwrap()).year();
    assert_eq!(year_in("Asia/Taipei"), 2021);
    assert_eq!(year_in("UTC"), 2020);
}
