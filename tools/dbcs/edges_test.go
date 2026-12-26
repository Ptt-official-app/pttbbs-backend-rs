package dbcs

import (
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

// The texts that every function with a single text gets in the saved cases.
var edgeTexts = []string{
	"", "\n", "\r", "\r\n", "\n\n", "\r\r\n", "\n\r", "\x1b", "\x1b[", "\x1b[m", "\x1b[1", "\x1b\x1b[m", "\x1b[31", "\xa4", "\xa4\n@", "\xa4\x1b[31m", "\xa4\x1b[31m@",
	"\xa4\x1b[31m@\xa4@", "\xa4\x1b[31m\x1b[1m@a", "\xa4\x1b", "\xa4@\x1b[31m", "a\xa4\r", "a\x1b[31m\r", "\x1b[31m\r\n\xa4", "\xff\xfe", "測", "\xe6\xb8", "\x1b[131m\xe6\xb8", "\x1b[131m",
}

const (
	edgeMinute = types.NanoTS(60 * types.TS_TO_NANO_TS)
	edgeDay    = 1440 * edgeMinute
	edgeYear   = 365 * edgeDay
	edgeTime   = types.NanoTS(1577905440 * types.TS_TO_NANO_TS) // 2020/01/02 03:04
	edgeDate   = types.NanoTS(1577894400 * types.TS_TO_NANO_TS) // 2020/01/02
)

// edgeBlock returns a block with one comment of 01/02 03:04.
func edgeBlock(start types.NanoTS, end types.NanoTS, sortTime types.NanoTS) *EDBlock {
	return &EDBlock{
		NewComments: []*EDInfo{NewEDInfoFromAddComment(&schema.Comment{TheType: ptttype.COMMENT_TYPE_COMMENT, TheDate: "01/02 03:04", MD5: "md5", SortTime: sortTime})},
		StartNanoTS: start, EndNanoTS: end,
	}
}

func runesOf(texts ...string) (line []*types.Rune) {
	for _, text := range texts {
		line = append(line, &types.Rune{Utf8: text, Color0: types.DefaultColor, Color1: types.DefaultColor})
	}
	return line
}

func edgeForward(content ...[]*types.Rune) []any {
	return []any{&schema.Comment{TheType: ptttype.COMMENT_TYPE_FORWARD, Owner: "abcd", Content: content}}
}

func edgeReply(content ...[]*types.Rune) []any {
	return []any{&schema.Comment{TheType: ptttype.COMMENT_TYPE_REPLY, Content: content}}
}

// More arguments for the saved cases, by the name of the function.
var edgeArgs = map[string][][]any{
	"ParseComments": {
		{[]byte(string(MATCH_COMMENT_RECOMMEND_BYTES) + "abcd\nreply"), []byte(string(MATCH_COMMENT_RECOMMEND_BYTES) + "abcd\xa1\xb0 \xbds\xbf\xe8: x (1.2.3.4 y), 03/21/2021 03:04:47")},
		{[]byte("a\nb\n"), []byte("a\n")},
		{[]byte("a\nb\n"), []byte{}},
		{MATCH_COMMENT_RECOMMEND_BYTES, []byte{}},
		{[]byte(string(MATCH_COMMENT_RECOMMEND_BYTES) + "abcd\n"), MATCH_COMMENT_RECOMMEND_BYTES},
		{[]byte(string(MATCH_COMMENT_RECOMMEND_BYTES) + "abcd\n"), []byte(string(MATCH_COMMENT_RECOMMEND_BYTES) + "abcd")},
	},
	"MatchComment": {
		{[]byte("\x1b[1;30m(a \xa7R\xb0\xa3 b \xaa\xba\xb1\xc0\xa4\xe5: c")}, {[]byte("\x1b[1;30m(a \xa7R\xb0\xa3 b c \xaa\xba\xb1\xc0\xa4\xe5: c")}, {[]byte("\x1b[1;30m(a \xa7R\xb0\xa3 b")},
	},
	"MatchCommentStr": {{"\x1b[1;30m(a 刪除 b 的推文: c"}, {"\x1b[1;30m(a 刪除 b c 的推文: c"}, {"\x1b[1;30m(a 刪除 b"}},
	"parseCommentEditIPCreateTime": {
		{[]byte("(1.2.3.4)")}, {[]byte("(1.2.3.4),")}, {[]byte("(1.2.3.4), ")}, {[]byte("(1.2.3.4)abc")}, {[]byte("(1.2.3.4 a b), 1")}, {[]byte("()")},
		{[]byte("\xa8\xd3\xa6\xdb: 1.2.3.4(10/03 14:42)")}, {[]byte("\xa8\xd3\xa6\xdb: 1.2.3.4 (10/03 14:42)")}, {[]byte("\xa8\xd3\xa6\xdb: 1.2.3.4")},
	},
	"CommentUtf8ToDBCS": {
		edgeForward(), edgeForward(nil), edgeForward(nil, nil), edgeForward(runesOf("某隱形看板")), edgeForward(runesOf("SYSOP")),
		edgeReply(), edgeReply(nil), edgeReply(nil, nil), edgeReply(runesOf("a"), runesOf("")),
	},
	"parseIPHostBBS0":         {{") (a"}, {"1.2.3.4 ()"}, {"1.2.3.4 ("}, {" ("}},
	"parseSignatureIPHostBBS": {{"※ 發信站: a)\n※ 轉錄者: a)("}, {"※ 發信站: a)\n※ 轉錄者: a()"}, {"※ 發信站: a)\n\nb"}, {"\n\n"}, {"--\n"}},
	"parseContentPrefix":      {{"作者: a\n標題: b\n時間: c"}, {"作者: a\n標題: b\n時間: c\n"}, {"作者: a\n標題: b\n時間: c\n\n"}, {"作者: a\n標題: b"}},
	"isSimpleSignatureWithFrom": {
		{[]byte("a\n\xa1\xbb From: 1.2.3.4")}, {[]byte("a\n\xa1\xbb From: 1.2.3.4\n")}, {[]byte("\xa1\xbb From: 1.2.3.4")}, {[]byte("a\n\xa1\xb0 \xc2\xe0\xbf\xfd\xaa\xcc: a")},
		{[]byte("a), \xa8\xd3\xa6\xdb: ")}, {[]byte("a), \xa8\xd3\xa6\xdb: \n\xa1\xb0 \xa4\xe5\xb3\xb9\xba\xf4\xa7}: ")},
	},
	"isSimpleSignatureWithFromStr": {
		{"a\n◆ From: 1.2.3.4"}, {"a\n◆ From: 1.2.3.4\n"}, {"◆ From: 1.2.3.4"}, {"a\n※ 轉錄者: a"}, {"a), 來自: "}, {"a), 來自: \n※ 文章網址: "},
	},
	"dbcsToUtf8PerLineParseColor": {
		{"\x1b[118;119m", types.DefaultColor}, {"\x1b[117m", types.DefaultColor}, {"\x1b[101;102m", types.DefaultColor}, {"\x1b[110;111m", types.DefaultColor}, {"\x1b[134;103m", types.DefaultColor},
	},
	"dbcsToUtf8PerLineNextUtf8": {{"\U0001f600"}, {"\U0001f600a"}, {"\xf0\x9f\x98"}, {"a\xff"}, {"\x1b[ma"}, {"\x1b[a"}},
	"forwardInferTSWithYear": {
		{"01/02 03:04", 2020, edgeTime}, {"01/02 03:04", 2020, edgeTime - 1}, {"01/02 03:04", 2020, edgeTime + 2*edgeMinute}, {"01/02 03:04", 2020, edgeTime + 2*edgeMinute - 1},
		{"01/02", 2020, edgeDate + 2*edgeDay}, {"01/02", 2020, edgeDate + 2*edgeDay - 1}, {"x", 2020, edgeTime},
	},
	"backwardInferTSWithYear": {
		{"01/02 03:04", 2020, edgeTime + COMMENT_BACKWARD_OFFSET_NANO_TS}, {"01/02 03:04", 2020, edgeTime + COMMENT_BACKWARD_OFFSET_NANO_TS + 1},
		{"01/02 03:04", 2020, edgeTime + COMMENT_BACKWARD_OFFSET_NANO_TS - 2*edgeMinute}, {"01/02 03:04", 2020, edgeTime + COMMENT_BACKWARD_OFFSET_NANO_TS - 2*edgeMinute + 1},
		{"01/02", 2020, edgeDate + COMMENT_BACKWARD_OFFSET_NANO_TS - 2*edgeDay}, {"01/02", 2020, edgeDate + COMMENT_BACKWARD_OFFSET_NANO_TS - 2*edgeDay + 1},
	},
	"forwardExceedingEndNanoTS":    {{0, 1, edgeTime, edgeTime + 1000}, {0, 1, edgeTime, edgeTime + 999}, {1, 3, edgeTime, edgeTime + 2000}},
	"backwardExceedingStartNanoTS": {{0, 1, edgeTime + 1000, edgeTime}, {0, 1, edgeTime + 1001, edgeTime}, {2, 3, edgeTime + 3000, edgeTime}},
	"EDBlock.AlignEndNanoTS": {
		{edgeBlock(0, edgeTime-edgeMinute, 0)}, {edgeBlock(0, edgeTime-edgeMinute+1, 0)}, {edgeBlock(0, edgeTime+edgeMinute, 0)}, {edgeBlock(0, edgeTime+edgeMinute-1, 0)}, {edgeBlock(0, edgeTime, 0)},
	},
	"EDBlock.BackwardInferTS": {
		{&EDBlock{NewComments: []*EDInfo{NewEDInfoFromAddComment(&schema.Comment{TheType: ptttype.COMMENT_TYPE_REPLY, CommentID: "old:R", MD5: "md5"})}, StartNanoTS: edgeTime, EndNanoTS: edgeTime + edgeDay}, 0, false},
		{edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, edgeTime+edgeDay), 0, false}, {edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, edgeTime-edgeDay), 0, false},
		{edgeBlock(edgeTime+COMMENT_BACKWARD_OFFSET_NANO_TS, edgeTime+edgeDay, 0), 0, false}, {edgeBlock(edgeTime-1, edgeTime+edgeDay, 0), 0, true},
	},
	"InferTimestamp": {
		{[]*EDBlock{edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, edgeTime-edgeDay)}, true, false, edgeTime - edgeDay},
		{[]*EDBlock{edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, edgeTime+edgeDay)}, true, false, edgeTime - edgeDay},
		{[]*EDBlock{edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, 0)}, true, false, edgeTime - edgeYear},
		{[]*EDBlock{edgeBlock(edgeTime-edgeDay, edgeTime+edgeDay, 0)}, true, false, edgeTime - edgeYear + 1},
		{[]*EDBlock{edgeBlock(edgeTime-edgeDay, edgeTime, 0)}, true, false, edgeTime - edgeDay},
	},
}
