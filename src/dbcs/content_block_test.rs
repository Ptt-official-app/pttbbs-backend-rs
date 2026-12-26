use super::*;
use crate::dbcs::dbcs::Lines;
use crate::dbcs::testinit::setup_test;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::ContentBlock;
use crate::testutil::fixture::dbcs_var;
use crate::types::NanoTS;

#[test]
fn test_parse_content_blocks() {
    let t = go_test!("TestParseContentBlocks");
    let _state = setup_test();

    let content: Lines = dbcs_var("test11", "testContent11Utf8");
    let block = |idx: isize, content: Lines| ContentBlock {
        bboard_id: "boardID0".into(),
        article_id: "articleID0".into(),
        content_id: "ESIQ9HaNtAA:IKCj3KzpwP5pcJxOAPNDNQ".into(),
        idx,
        content,
        update_nano_ts: NanoTS(1234567890000000000),
        ..ContentBlock::default()
    };
    let expected = Slice::from(vec![
        block(0, content[..50].to_vec().into()),
        block(1, content[50..].to_vec().into()),
    ]);
    t.run("", || {
        let (content_id, content_blocks) = parse_content_blocks(
            &"boardID0".into(),
            &"articleID0".into(),
            content,
            "IKCj3KzpwP5pcJxOAPNDNQ",
            NanoTS(1234567890000000000),
        );
        assert_eq!(content_id, "ESIQ9HaNtAA:IKCj3KzpwP5pcJxOAPNDNQ");
        assert_eq!(content_blocks, expected);
    });
}
