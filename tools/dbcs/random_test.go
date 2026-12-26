package dbcs

import (
	"fmt"
	"math"
	"math/rand/v2"

	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

// randomInput makes the inputs of the cases: random bytes, sequences of the texts that the parsers
// look for, and articles of the Go tests with random changes.
type randomInput struct {
	*rand.Rand
}

func pick[T any](r randomInput, items ...T) T {
	return items[r.IntN(len(items))]
}

var commonTokens = []string{
	"\n", "\n", "\r\n", "\r", "\n--\n", "\r\n--\r\n", "\n--\r\n", "\n--", "--", " ", " ", "(", ")", " (", "), ", ", ", ":", ": ", "abcd", "x", "77 ",
	"1.2.3.4", "03/18", "03/18 12:07", "02/29 23:59", "13/40 99:99", "03/21/2021 03:04:47", "02/30/2021 03:04:47", "03/21/2021 03:04",
	"\x1b", "\x1b[", "\x1b[m", "\x1b[;m", "\x1b[0m", "\x1b[1;33m", "\x1b[33;1;40m", "\x1b[5;47m", "\x1b[;31;47m", "\x1b[130m", "\x1b[1;101;107m",
	"\x1b[110;105;103m", "\x1b[33;101m", "\x1b[38m", "\x1b[100;119;120;139m", "\x1b[-1;+31;0032m", "\x1b[99999999999999999999m", "\x1b[1;", "\x1b[1x31m",
	"\x1b[m\x1b[33m:", "\x1b[m\x1b[33m: ", "\x1b[m\x1b[33m",
}

var big5Tokens = append([]string{
	"\xa1", "\xb0", "\xb4\xfa", "\xb8\xd5", "\xa4@", "\xa4\x1b[31m@", "\x80", "\xff", "\xff\xfd", "\x89@", "\xb1\xc0", " \xb1\xc0 ",
	"\xbbO\xc6W", "\xa7@\xaa\xcc: ", "\xbc\xd0\xc3D: ", "\xae\xc9\xb6\xa1: ", "\xa8\xd3\xa6\xdb: ",
	string(MATCH_COMMENT_RECOMMEND_BYTES), string(MATCH_COMMENT_BOO_BYTES), string(MATCH_COMMENT_ARROW_BYTES), string(MATCH_COMMENT_EDIT_BYTES),
	string(MATCH_COMMENT_FORWARD_BYTES), string(MATCH_COMMENT_FORWARD_BOARD_BYTES), string(MATCH_COMMENT_FORWARD_PREFIX), string(MATCH_COMMENT_FORWARD_HIDDEN_BYTES),
	string(MATCH_COMMENT_DELETED_PREFIX), string(MATCH_COMMENT_DELETED_INFIX0), string(MATCH_COMMENT_DELETED_INFIX1), string(MATCH_COMMENT_DELETED_POSTFIX),
	string(MATCH_COMMENT_GREEN_PREFIX), string(MATCH_SIGNATURE_INIT), string(MATCH_SIGNATURE_FROM), string(MATCH_SIGNATURE_FROM_OLD),
	string(MATCH_SIGNATURE_FORWARD), string(MATCH_SIGNATURE_URL),
}, commonTokens...)

var utf8Tokens = append([]string{
	"測", "試", "Ａ；", "\u3000", "\u00a0", "\u0085", "😀", "\xe6\xb8", "\xb1", "\xff", "\xf0\x9f", "作者: ", "標題: ", "時間: ", "臺灣",
	MATCH_COMMENT_RECOMMEND_STR, MATCH_COMMENT_BOO_STR, MATCH_COMMENT_ARROW_STR, MATCH_COMMENT_EDIT_STR, MATCH_COMMENT_EDIT_FROM_STR,
	MATCH_COMMENT_FORWARD_STR, MATCH_COMMENT_FORWARD_BOARD_STR, MATCH_COMMENT_FORWARD_PREFIX_STR,
	MATCH_COMMENT_DELETED_PREFIX_STR, MATCH_COMMENT_DELETED_INFIX0_STR, MATCH_COMMENT_DELETED_INFIX1_STR, MATCH_COMMENT_DELETED_POSTFIX_STR,
	MATCH_COMMENT_GREEN_PREFIX_STR, MATCH_SIGNATURE_INIT_STR, MATCH_SIGNATURE_INIT_STR + " abc(ptt.cc)", MATCH_SIGNATURE_FROM_STR,
	MATCH_SIGNATURE_FROM_OLD_STR, MATCH_SIGNATURE_FORWARD_STR, MATCH_SIGNATURE_URL_STR,
}, commonTokens...)

const fewBytes = "\x1b\x1b\x1b[[mm;;\r\n\n 0135a():-\xa1\xb0\xa4@\x80\xff"

// Whole lines of comments and signatures, which random tokens rarely form.
func (r randomInput) big5Line() string {
	owner := pick(r, "abcd", "abcd   ", "", "a b", "\xa4", " \xa1\x40 ")
	content := r.tokens(big5Tokens, 4)
	date := pick(r, " 03/18 12:07", " 1.2.3.4 03/18 12:07", " 03/18", " \xb1\xc0 1.2.3.4 03/18", " \xb1\xc0 1.2.3.4 03/18 12:07", "", " 12/31 23:59", " 1.2.3.4")
	switch r.IntN(9) {
	case 0, 1, 2, 3:
		prefix := pick(r, MATCH_COMMENT_RECOMMEND_BYTES, MATCH_COMMENT_BOO_BYTES, MATCH_COMMENT_ARROW_BYTES)
		return string(prefix) + owner + "\x1b[m\x1b[33m: " + content + "\x1b[m" + date
	case 4:
		return string(MATCH_COMMENT_EDIT_BYTES) + owner + pick(r, " (1.2.3.4 \xbbO\xc6W), ", " (1.2.3.4), ", " (", "(1.2.3.4) ", " ") + pick(r, "03/21/2021 03:04:47", "03/21/2021", "x")
	case 5:
		return string(MATCH_COMMENT_EDIT_BYTES) + owner + "  \xa8\xd3\xa6\xdb: 1.2.3.4   (" + pick(r, "10/03 14:42)", "03/21/2021 03:04:47)", "03/21/2021 03:04:47")
	case 6:
		return string(MATCH_COMMENT_FORWARD_PREFIX) + owner + string(MATCH_COMMENT_FORWARD_BYTES) + pick(r, "\xac\xdd\xaaO Test", string(MATCH_COMMENT_FORWARD_HIDDEN_BYTES), "") + "\x1b[m   " + date
	case 7:
		return string(MATCH_COMMENT_DELETED_PREFIX) + owner + string(MATCH_COMMENT_DELETED_INFIX0) + owner + string(MATCH_COMMENT_DELETED_INFIX1) + content + string(MATCH_COMMENT_DELETED_POSTFIX)
	default:
		return content
	}
}

func (r randomInput) tokens(tokens []string, limit int) (text string) {
	for range r.IntN(limit + 1) {
		text += pick(r, tokens...)
	}
	return text
}

func (r randomInput) bytes(limit int) string {
	text := make([]byte, r.IntN(limit+1))
	for idx := range text {
		text[idx] = pick(r, []byte(fewBytes)...)
		if r.IntN(8) == 0 {
			text[idx] = byte(r.IntN(256))
		}
	}
	return string(text)
}

// changed cuts a part out of the text and changes a few places.
func (r randomInput) changed(text string, tokens []string) string {
	if r.IntN(20) != 0 {
		start := r.IntN(len(text) + 1)
		text = text[start:min(len(text), start+r.IntN(1200))]
	}
	for range r.IntN(5) {
		start := r.IntN(len(text) + 1)
		end := min(len(text), start+pick(r, 0, 1, 2, r.IntN(40)))
		text = text[:start] + pick(r, "", r.bytes(3), pick(r, tokens...)) + text[end:]
	}
	return text
}

func (r randomInput) text(articles [][]byte, tokens []string) string {
	switch r.IntN(8) {
	case 0:
		return r.bytes(30)
	case 1, 2:
		return r.tokens(tokens, 12)
	default:
		return r.changed(string(pick(r, articles...)), tokens)
	}
}

func (r randomInput) big5() []byte {
	if r.IntN(4) == 0 {
		return []byte(r.comments())
	}
	return []byte(r.text([][]byte{
		testContentAll0, testContentAll1, testContentAll2, testContentAll3, testContentAll4, testContentAll5, testContentAll6, testContentAll7,
		testContentAll8, testContentAll9, testContentAll10, testContentAll11, testContentAll12, testContentAll13, testContentAll14, testContentAll15,
		testContentAll16, testContentAll17, testContentAll18, testContentAll19, testContentAll20, testContentAll21,
	}, big5Tokens))
}

func (r randomInput) utf8() string {
	return r.text([][]byte{
		testUtf8ContentAll0, testUtf8ContentAll1, testUtf8ContentAll2, testUtf8ContentAll3, testUtf8ContentAll4,
		testUtf8ContentAll5, testUtf8ContentAll6, testUtf8ContentAll7, testUtf8ContentAll8,
	}, utf8Tokens)
}

func (r randomInput) comments() (text string) {
	for range r.IntN(16) {
		text += r.big5Line() + pick(r, "\n", "\n", "\n", "\r\n", "")
	}
	return text
}

// line has no newline.
func (r randomInput) line(text string) string {
	line := []byte(text)
	kept := line[:0]
	for _, each := range line {
		if each != '\n' {
			kept = append(kept, each)
		}
	}
	return string(kept[:min(len(kept), 300)])
}

func (r randomInput) color() types.Color {
	return types.Color{
		Foreground: types.ColorMap(pick(r, -1, 30+r.IntN(8))),
		Background: types.ColorMap(pick(r, -1, 40+r.IntN(8))),
		Blink:      r.IntN(4) == 0,
		Highlight:  r.IntN(2) == 0,
		IsReset:    r.IntN(4) == 0,
	}
}

// runes only has characters that both versions convert to Big5 in the same way.
func (r randomInput) runes() (lines [][]*types.Rune) {
	for range r.IntN(5) {
		line := []*types.Rune{}
		for range r.IntN(5) {
			each := &types.Rune{Color0: r.color(), Color1: r.color()}
			for range r.IntN(4) {
				each.Utf8 += pick(r, "a", " ", "測", "試", "\u3000", "é", "\u2603", "\r")
			}
			if r.IntN(6) == 0 {
				each.DBCS = []byte(r.bytes(5))
			}
			line = append(line, each)
		}
		lines = append(lines, line)
	}
	return lines
}

func (r randomInput) nanoTS() types.NanoTS {
	switch r.IntN(12) {
	case 0:
		return 0
	case 1:
		return types.NanoTS(math.MaxInt64 - r.Int64N(2e18))
	case 2:
		return types.NanoTS(math.MinInt64 + r.Int64N(2e18))
	case 3, 4:
		// A date has no seconds, so only such a time can be equal to one.
		return types.NanoTS(6e10 * (16_666_667 + r.Int64N(13_333_333)))
	default:
		return types.NanoTS(1e18 + r.Int64N(8e17))
	}
}

// dateNear is mostly a date around the time.
func (r randomInput) dateNear(nanoTS types.NanoTS) string {
	theTime := (nanoTS + types.NanoTS(r.Int64N(4e14)-2e14)).ToTime()
	switch r.IntN(10) {
	case 0:
		return pick(r, "", "x", "02/29", "02/29 12:34", "3/18", "03/18 7:07", "03/18 24:00", "03/18  12:07", "03/18 12:07 ", "\xa4 12:07")
	case 1, 2:
		return theTime.Format("01/02")
	case 3:
		return fmt.Sprintf("%02d/%02d %02d:%02d", 1+r.IntN(12), 1+r.IntN(31), r.IntN(24), r.IntN(60))
	default:
		return theTime.Format("01/02 15:04")
	}
}

func (r randomInput) edBlock() *EDBlock {
	start := r.nanoTS()
	end := start + types.NanoTS(pick(r, 0, 1, 1000, r.Int64N(1e6), r.Int64N(1e12), r.Int64N(1e15), r.Int64N(1e17), -r.Int64N(1e12), 6e10, 1.2e11, 8.64e13, 1.728e14))
	block := &EDBlock{StartNanoTS: start, EndNanoTS: end}
	for idx := range r.IntN(8) {
		near := pick(r, start, end, start/2+end/2)
		comment := &schema.Comment{
			TheType: ptttype.CommentType(pick(r, 1, 2, 3, 4, 5, 5, 6, 7)),
			TheDate: r.dateNear(near),
			MD5:     fmt.Sprintf("md5%d", idx),
		}
		if r.IntN(6) == 0 {
			comment.CreateTime = near + types.NanoTS(r.Int64N(2e6)-1e6)
		}
		if r.IntN(6) == 0 {
			comment.SortTime = near + types.NanoTS(pick(r, 0, r.Int64N(2e6)-1e6))
		}
		if r.IntN(8) == 0 {
			comment.CommentID = types.ToCommentID(near, comment.MD5)
		}
		block.NewComments = append(block.NewComments, NewEDInfoFromAddComment(comment))
	}
	if r.IntN(3) == 0 {
		block.OrigComments = append(block.OrigComments, NewEDInfoFromDeleteComment(&schema.CommentMD5{MD5: "deleted", SortTime: start + 1}))
	}
	return block
}

// md5Lists returns two lists with common parts and repeated entries.
func (r randomInput) md5Lists(limit int) (newComments []*schema.Comment, origComments []*schema.CommentMD5) {
	nAlphabet := pick(r, 1, 2, 3, 5, 50)
	sortTime := r.nanoTS()
	for range r.IntN(limit + 1) {
		md5 := fmt.Sprintf("md5%d", r.IntN(nAlphabet))
		sortTime += types.NanoTS(r.IntN(1000))
		if r.IntN(5) != 0 {
			newComments = append(newComments, &schema.Comment{MD5: md5, SortTime: types.NanoTS(r.IntN(3))})
		}
		if r.IntN(5) != 0 {
			origComments = append(origComments, &schema.CommentMD5{MD5: md5, SortTime: sortTime})
		}
	}
	return newComments, origComments
}
