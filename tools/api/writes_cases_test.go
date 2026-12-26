package api

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	pttbbstypes "github.com/Ptt-official-app/go-pttbbs/types"
	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/Ptt-official-app/pttbbs-backend/dbcs"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

const (
	rustOwnerTime = 1_700_000_001 + iota
	rustReaderTime
	rustDeletedTime
	// The owner of this one is `Owner`, who is not `owner`.
	rustOtherCaseTime
	rustSecondOwnerTime
	rustHiddenTime
	rustAdultTime
	rustPoliceTime
	rustNewTime
	rustMissingTime
)

func rustWriteFArticleID(time int) apitypes.FArticleID {
	return apitypes.FArticleID(fmt.Sprintf("M.%d.A.%03X", time, time%4096))
}

func rustWriteArticleID(time int) bbs.ArticleID {
	return rustWriteFArticleID(time).ToArticleID()
}

func rustWriteLine(prefix []byte, owner string, content string, date string) string {
	return string(prefix) + owner + "\x1b[m\x1b[33m: " + string(types.Utf8ToBig5(content)) + "\x1b[m " + date + "\n"
}

var (
	rustWriteHeader = "作者: owner (暱稱) 看板: open\n標題: [問卦] 測試\n時間: Tue Nov 14 22:13:21 2023\n\n"
	rustWriteFooter = "--\n\x1b[1;32m簽名檔\x1b[m\n--\n※ 發信站: 批踢踢實業坊(ptt.cc), 來自: 192.0.2.7 (臺灣)\n※ 文章網址: https://www.ptt.cc/bbs/open/M.1700000001.A.001.html\n"

	rustWriteComments = []string{
		rustWriteLine(dbcs.MATCH_COMMENT_RECOMMEND_BYTES, "reader", "推文一", "11/14 22:14"),
		rustWriteLine(dbcs.MATCH_COMMENT_BOO_BYTES, "bm", "推文二", "11/14 22:15"),
		rustWriteLine(dbcs.MATCH_COMMENT_ARROW_BYTES, "owner", "推文三", "11/14 22:16"),
	}
)

// rustWriteFile is an article of go-pttbbs.
func rustWriteFile(content string, comments ...string) []byte {
	return append(types.Utf8ToBig5(rustWriteHeader+content+rustWriteFooter), strings.Join(comments, "")...)
}

// rustStoreWriteDB stores what is there before each scenario.
func rustStoreWriteDB(t *testing.T) {
	users := []*schema.UserDetail{
		{UserID: "SYSOP", Userlevel: ptttype.PERM_SYSOP},
		{UserID: "police", Userlevel: ptttype.PERM_POLICE | ptttype.PERM_POST},
		{UserID: "bm", Userlevel: ptttype.PERM_POST},
		{UserID: "owner", Userlevel: ptttype.PERM_POST},
		{UserID: "Owner", Userlevel: ptttype.PERM_POST},
		{UserID: "reader", Userlevel: ptttype.PERM_POST},
		{UserID: "friend", Userlevel: ptttype.PERM_POST},
		{UserID: "blocked", Userlevel: ptttype.PERM_POST},
		{UserID: "banned", Userlevel: ptttype.PERM_POST},
		{UserID: "silent"},
		{UserID: "child", Userlevel: ptttype.PERM_POST},
		{UserID: "guest"},
	}
	for _, each := range users {
		each.Username, each.Over18, each.Userlevel = string(each.UserID), each.UserID != "child", each.Userlevel|ptttype.PERM_LOGINOK
		require.NoError(t, schema.UpdateUserDetail(each))
	}
	boards := []*bbs.BoardSummary{
		rustBoard(10, "open", 0), rustBoard(11, "hidden", ptttype.BRD_HIDE), rustBoard(12, "adult", ptttype.BRD_OVER18), rustBoard(13, "police", 0),
		rustBoard(14, ptttype.BN_ALLPOST_s, 0), rustBoard(15, "other", 0),
	}
	for _, each := range boards {
		each.BM = []bbs.UUserID{"bm"}
	}
	_, err := DeserializeBoardsAndUpdateDB(boards, 1234567890000000000)
	require.NoError(t, err)
	_, err = schema.Board_c.Update(bson.M{"bid": "13_police"}, bson.M{"perm": ptttype.PERM_BM})
	require.NoError(t, err)
	for _, each := range []*schema.UserBoard{
		{UserID: "friend", BBoardID: "11_hidden", BoardFriend: true},
		{UserID: "blocked", BBoardID: "10_open", BoardBlocked: true},
		{UserID: "banned", BBoardID: "10_open", BoardBucketExpireNanoTS: 9_000_000_000_000_000_000},
	} {
		_, err := schema.UserBoard_c.Update(bson.M{"user_id": each.UserID, "bid": each.BBoardID}, each)
		require.NoError(t, err)
	}

	for _, each := range []struct {
		boardID bbs.BBoardID
		time    int
		owner   bbs.UUserID
	}{
		{"10_open", rustOwnerTime, "owner"}, {"10_open", rustReaderTime, "reader"}, {"10_open", rustDeletedTime, "owner"},
		{"10_open", rustOtherCaseTime, "Owner"}, {"10_open", rustSecondOwnerTime, "owner"},
		{"11_hidden", rustHiddenTime, "friend"}, {"12_adult", rustAdultTime, "friend"}, {"13_police", rustPoliceTime, "owner"},
	} {
		rustStoreWriteArticle(t, each.boardID, each.time, each.owner)
	}
	for _, each := range []*schema.Rank{
		{BBoardID: "10_open", ArticleID: rustWriteArticleID(rustOwnerTime), Owner: "bm", Rank: 1},
		{BBoardID: "10_open", ArticleID: rustWriteArticleID(rustReaderTime), Owner: "bm", Rank: -1},
	} {
		_, err := schema.Rank_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID, "owner": each.Owner}, each)
		require.NoError(t, err)
	}
}

func rustStoreWriteArticle(t *testing.T, boardID bbs.BBoardID, time int, owner bbs.UUserID) {
	articleID, createTime := rustWriteArticleID(time), types.NanoTS(time)*1e9
	content, prefix, contentMD5, ip, host, site, signatureMD5, signature, comments := dbcs.ParseContent(rustWriteFile("第一行\n\x1b[1;31m紅色\x1b[m\n", rustWriteComments...), "")
	contentID, blocks := dbcs.ParseContentBlocks(boardID, articleID, content, contentMD5, createTime)
	require.NoError(t, schema.UpdateContentBlocks(blocks, createTime))
	article := &schema.Article{
		BBoardID: boardID, ArticleID: articleID, BoardArticleID: types.ToBoardArticleID(boardID, articleID),
		CreateTime: createTime, MTime: createTime, Owner: owner, FullTitle: "[問卦] 測試", Title: "測試", TitleRegex: []string{"測", "試", "測試"}, Class: "問卦",
		Idx: bbs.SerializeArticleIdxStr(&bbs.ArticleSummary{ArticleID: articleID, CreateTime: pttbbstypes.Time4(time)}), UpdateNanoTS: 1,
		ContentMTime: createTime + 100e9, ContentMD5: contentMD5, ContentID: contentID, ContentPrefix: prefix, ContentUpdateNanoTS: createTime,
		IP: ip, Host: host, BBS: site, SignatureMD5: signatureMD5, SignatureDBCS: signature, NComments: 3, Rank: 1, IsDeleted: time == rustDeletedTime,
	}
	_, err := schema.Article_c.Update(bson.M{"bid": boardID, "aid": articleID}, article)
	require.NoError(t, err)
	parsed := rustParseWriteComments(boardID, time, owner, comments)
	require.Len(t, parsed, 3)
	require.NoError(t, schema.UpdateComments(parsed, createTime))
}

func rustParseWriteComments(boardID bbs.BBoardID, time int, owner bbs.UUserID, comments []byte) []*schema.Comment {
	parsed := dbcs.ParseComments(owner, comments, comments)
	for idx, each := range parsed {
		each.BBoardID, each.ArticleID = boardID, rustWriteArticleID(time)
		each.CreateTime = types.NanoTS(time)*1e9 + types.NanoTS(idx+1)*60e9
		// This also gives them their ids.
		each.SetSortTime(each.CreateTime)
	}
	return parsed
}

func rustJSON(value any) string {
	text, _ := json.Marshal(value)
	return string(text)
}

func rustRune(text string, change func(rune *types.Rune)) *types.Rune {
	each := &types.Rune{Utf8: text, Color0: types.DefaultColor, Color1: types.DefaultColor}
	if change != nil {
		change(each)
	}
	return each
}

// rustWriteContent has colors, characters that Big5 does not have, and lines that look like others.
// No character of four UTF-8 bytes, see docs/differences.md.
func rustWriteContent() [][]*types.Rune {
	red := func(each *types.Rune) { each.Color0.Foreground = types.COLOR_FOREGROUND_RED }
	bright := func(each *types.Rune) {
		each.Color0.Highlight, each.Color0.Blink, each.Color1 = true, true, each.Color0
	}
	twoColors := func(each *types.Rune) {
		each.Color0.Background, each.Color1.Background = types.COLOR_BACKGROUND_BLUE, types.COLOR_BACKGROUND_GREEN
	}
	return [][]*types.Rune{
		{rustRune("新的內容 <&>\"\\", nil), rustRune("紅", red), rustRune("色", red), rustRune("亮", bright), rustRune("一字雙色", twoColors)},
		{}, nil, {rustRune("", nil)}, {rustRune("☃ é ß 〇 ", nil), rustRune(" ", red)},
		{rustRune("--", nil)}, {rustRune("※ 發信站: 假的", nil)}, {rustRune("推 reader: 假的推文", nil)}, {rustRune("a\r\nb\tc\x1b[31md", nil)}, {rustRune("最後一行", nil)},
	}
}

func rustEditBody(title string) string {
	return rustJSON(&EditArticleParams{PostType: "閒聊", Title: title, Content: rustWriteContent()})
}

func rustWriteOK(value any) rustWriteAnswer {
	return rustWriteAnswer{Status: 200, Body: rustJSON(value)}
}

func rustWriteGot(mtime int, content []byte) rustWriteAnswer {
	return rustWriteOK(map[string]any{"mtime": mtime, "content": content, "hash": uint64(18446744073709551557)})
}

func rustWriteEdited(mtime int) rustWriteAnswer {
	return rustWriteOK(map[string]any{
		"mtime": mtime, "content": "{written}", "title": types.Utf8ToBig5("新標題"), "class": types.Utf8ToBig5("閒聊"), "full_title": types.Utf8ToBig5("Re: [閒聊] 新標題"),
	})
}

func rustWriteSummary(boardID bbs.BBoardID, time int, owner bbs.UUserID, title string) *bbs.ArticleSummary {
	articleID := rustWriteArticleID(time)
	return &bbs.ArticleSummary{
		BBoardID: boardID, ArticleID: articleID, Filename: string(rustWriteFArticleID(time)), CreateTime: pttbbstypes.Time4(time), MTime: pttbbstypes.Time4(time + 1),
		Recommend: 3, Owner: owner, FullTitle: types.Utf8ToBig5("[問卦] " + title), RealTitle: types.Utf8ToBig5(title), Class: types.Utf8ToBig5("問卦"), Money: 4,
		Idx: bbs.SerializeArticleIdxStr(&bbs.ArticleSummary{ArticleID: articleID, CreateTime: pttbbstypes.Time4(time)}),
	}
}

func rustWritePath(brdname string, time int, action string) string {
	return "/board/" + brdname + "/article/" + string(rustWriteFArticleID(time)) + "/" + action
}

func rustLockOf(boardID bbs.BBoardID, time int) string {
	return schema.RDB_PREFIX_LOCK + ArticleLockKey(boardID, rustWriteArticleID(time))
}

// rustRefuse makes MongoDB refuse to change the documents of a collection that do not match.
func rustRefuse(collection string, validator string) json.RawMessage {
	return json.RawMessage(fmt.Sprintf(`{"collMod":"%s","validator":%s}`, collection, validator))
}

func rustRefuseAll(collection string) json.RawMessage {
	return rustRefuse(collection, `{"never":{"$exists":true}}`)
}

var (
	rustRefused      = []rustWriteAnswer{{Status: 400, Body: `{"Msg":"not permitted <here>"}`}, {Status: 403, Body: "plain text"}, {Status: 500, Body: `{"Msg":"internal"}`}}
	rustUnreadable   = []rustWriteAnswer{{Status: 200, Body: "x"}, {Status: 200, Body: "null"}, {Status: 200, Body: "{}"}, {Status: 200, Body: "[]"}}
	rustLate         = rustWriteAnswer{Status: 200, Body: "{}", IsLate: true}
	rustWriteReaders = []string{"SYSOP", "police", "bm", "owner", "Owner", "reader", "friend", "blocked", "banned", "silent", "child", "guest", ""}
)

func (s *rustWriteScenario) add(wrapper string, target string, user string, body string, answers ...rustWriteAnswer) *rustWriteStep {
	step := &rustWriteStep{Wrapper: wrapper, Target: target, User: user, Body: body, Setup: []json.RawMessage{}, Answers: append([]rustWriteAnswer{}, answers...)}
	s.Steps = append(s.Steps, step)
	return step
}

// refusing is a step while MongoDB refuses to change one of the collections after the other.
func (s *rustWriteScenario) refusing(collections []string, add func()) {
	for idx, collection := range collections {
		add()
		step := s.Steps[len(s.Steps)-1]
		step.Setup = append(step.Setup, rustRefuseAll(collection))
		if idx > 0 {
			step.Setup = append(step.Setup, rustRefuse(collections[idx-1], "{}"))
		}
	}
	add()
	step := s.Steps[len(s.Steps)-1]
	step.Setup = append(step.Setup, rustRefuse(collections[len(collections)-1], "{}"))
}

// badBodies are JSON that a handler may not be able to use.
func (s *rustWriteScenario) badBodies(wrapper string, target string, user string, bodies ...string) {
	for _, body := range append([]string{"", "x", "null", "[]", `"a"`}, bodies...) {
		s.add(wrapper, target, user, body)
	}
}

func rustCreateArticles() *rustWriteScenario {
	s := &rustWriteScenario{Name: "CreateArticle"}
	const path, wrapper = "/board/open/article", "CreateArticle"
	body := rustJSON(&CreateArticleParams{PostType: "問卦", Title: "新文章 <&> ☃", Content: rustWriteContent()})
	created := func(user string) rustWriteAnswer {
		return rustWriteOK(rustWriteSummary("10_open", rustNewTime, bbs.UUserID(user), "新文章"))
	}
	s.add(wrapper, path, "reader", body, created("reader"))
	s.add(wrapper, path, "reader", body, created("reader"))
	s.add(wrapper, path, "owner", `{}`, created("owner"))
	s.add(wrapper, path, "owner", `{"class":null,"title":null,"content":[null,[]]}`, created("owner"))
	for _, title := range []string{"", "短", "a", "Re: x", "三個字"} {
		s.add(wrapper, path, "owner", `{}`, rustWriteOK(rustWriteSummary("10_open", rustNewTime, "owner", title)))
	}
	s.add(wrapper, path, "owner", `{}`, rustWriteOK(func() *bbs.ArticleSummary {
		summary := rustWriteSummary("10_open", rustNewTime, "owner", "已刪除")
		summary.IsDeleted = true
		return summary
	}()))
	// go-pttbbs answers with another board.
	s.add(wrapper, path, "owner", `{}`, rustWriteOK(rustWriteSummary("15_other", rustNewTime, "owner", "別的看板")))
	s.badBodies(wrapper, path, "owner", `{"title":1}`, `{"content":"x"}`, `{"content":[["a"]]}`, `{"content":[[null]]}`, `{"content":[[{"text":"a"},null]]}`)
	for _, answer := range append(append([]rustWriteAnswer{}, rustRefused...), rustUnreadable...) {
		s.add(wrapper, path, "owner", `{"title":"a"}`, answer)
	}
	s.refusing([]string{"article", "user_read_article"}, func() {
		s.add(wrapper, path, "bm", `{"title":"a"}`, rustWriteOK(rustWriteSummary("10_open", rustMissingTime, "bm", "存不進去")))
	})
	return s
}

// rustWritePermissions are the users who may post, and who may not.
func rustWritePermissions() *rustWriteScenario {
	s := &rustWriteScenario{Name: "permissions"}
	comment := rustWriteOK(map[string]any{"content": []byte(rustWriteComments[0]), "mtime": rustNewTime})
	for _, board := range []struct {
		brdname string
		time    int
	}{{"open", rustOwnerTime}, {"hidden", rustHiddenTime}, {"adult", rustAdultTime}, {"police", rustPoliceTime}, {ptttype.BN_ALLPOST_s, rustOwnerTime}, {"missing", rustOwnerTime}} {
		boardID := bbs.BBoardID(map[string]string{"open": "10_open", "hidden": "11_hidden", "adult": "12_adult", "police": "13_police"}[board.brdname])
		for _, user := range rustWriteReaders {
			add := func(wrapper string, target string, body string, answers ...rustWriteAnswer) {
				s.add(wrapper, target, user, body, answers...)
			}
			add("CreateArticle", "/board/"+board.brdname+"/article", `{"title":"a"}`, rustWriteOK(rustWriteSummary(boardID, rustNewTime, "x", "新文章")))
			add("CreateComment", rustWritePath(board.brdname, board.time, "comment"), `{"type":1,"content":"a"}`, comment)
			add("CreateRank", rustWritePath(board.brdname, board.time, "rank"), `{"rank":1}`)
			edit := []rustWriteAnswer{rustWriteGot(1, nil), rustWriteEdited(rustNewTime)}
			add("EditArticle", rustWritePath(board.brdname, board.time, "edit"), `{}`, edit...)
			add("ReplyComments", rustWritePath(board.brdname, board.time, "replycomments"), `{}`, edit...)
			add("DeleteComments", rustWritePath(board.brdname, board.time, "deletecomments"), `{}`, edit...)
			add("CrossPost", rustWritePath(board.brdname, board.time, "crosspost"), `{"xbid":"other"}`, rustWriteAnswer{Status: 403, Body: `{"Msg":"no"}`})
			add("CrossPost", rustWritePath("other", board.time, "crosspost"), `{"xbid":"`+board.brdname+`"}`, rustWriteAnswer{Status: 403, Body: `{"Msg":"no"}`})
			add("DeleteArticles", "/board/"+board.brdname+"/deletearticles", rustJSON(map[string]any{"aids": []any{rustWriteFArticleID(board.time)}}), rustWriteOK(map[string]any{"aids": []any{}}))
		}
	}
	return s
}

func rustEditArticles() *rustWriteScenario {
	s := &rustWriteScenario{Name: "EditArticle"}
	const wrapper = "EditArticle"
	path := rustWritePath("open", rustOwnerTime, "edit")
	file := rustWriteFile("在 go-pttbbs 改過\n", rustWriteComments...)
	got, edited := rustWriteGot(rustOwnerTime+200, file), rustWriteEdited(rustOwnerTime+300)
	// 1. The article that is stored is as new as that of go-pttbbs.
	s.add(wrapper, path, "owner", rustEditBody("新標題"), rustWriteGot(rustOwnerTime+100, file), edited)
	s.add(wrapper, path, "owner", rustEditBody(""), rustWriteGot(rustOwnerTime+400, file), rustWriteEdited(rustOwnerTime+500))
	second := rustWritePath("open", rustSecondOwnerTime, "edit")
	s.add(wrapper, second, "owner", rustEditBody("標題 ☃"), got, edited)
	s.add(wrapper, second, "owner", `{"title":"a"}`, got, edited)
	s.add(wrapper, second, "owner", `{"class":"a"}`, got, edited)
	s.add(wrapper, second, "owner", `{"content":[]}`, rustWriteGot(1, nil), rustWriteEdited(1))
	for _, time := range []int{rustReaderTime, rustDeletedTime, rustOtherCaseTime, rustMissingTime} {
		s.add(wrapper, rustWritePath("open", time, "edit"), "owner", `{}`)
	}
	s.add(wrapper, rustWritePath("open", rustDeletedTime, "edit"), "SYSOP", `{}`)
	s.add(wrapper, "/board/open/article/x/edit", "owner", `{}`)
	s.badBodies(wrapper, path, "owner", `{"title":1}`, `{"content":{}}`)
	s.add(wrapper, path, "owner", `{"content":[[null]]}`, got)

	// 2. go-pttbbs fails.
	for _, answer := range append(append([]rustWriteAnswer{rustLate}, rustRefused...), rustUnreadable...) {
		s.add(wrapper, path, "owner", rustEditBody("a"), answer, edited)
		s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), answer)
	}
	s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), rustWriteOK(map[string]any{"mtime": 5, "content": "", "title": "", "class": ""}))

	// 3. Somebody else has the lock.
	s.add(wrapper, path, "owner", rustEditBody("a")).Lock = rustLockOf("10_open", rustOwnerTime)
	taking := func(answer rustWriteAnswer) rustWriteAnswer {
		answer.TakesLocks = true
		return answer
	}
	s.add(wrapper, path, "owner", rustEditBody("a"), taking(rustWriteGot(1, nil)))
	s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), taking(edited))
	s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), taking(rustRefused[2]))
	s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), edited).Lock = rustLockOf("10_open", rustReaderTime)

	// 4. MongoDB refuses what is stored after go-pttbbs has the article.
	s.refusing([]string{"content_block", "article", "user_read_article"}, func() {
		s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), edited)
	})
	// It takes the content, but not the new title.
	refused := rustWriteOK(map[string]any{"mtime": rustOwnerTime + 900, "content": "{written}", "title": types.Utf8ToBig5("拒收"), "class": types.Utf8ToBig5("閒聊"), "full_title": types.Utf8ToBig5("[閒聊] 拒收")})
	s.add(wrapper, path, "owner", rustEditBody("a"), rustWriteGot(1, nil), refused).Setup = []json.RawMessage{rustRefuse("article", `{"title":{"$ne":"拒收"}}`)}
	return s
}

func rustCrossPosts() *rustWriteScenario {
	s := &rustWriteScenario{Name: "CrossPost"}
	const wrapper, body = "CrossPost", `{"xbid":"other"}`
	path := rustWritePath("open", rustOwnerTime, "crosspost")
	forward := string(dbcs.MATCH_COMMENT_FORWARD_PREFIX) + "reader" + string(dbcs.MATCH_COMMENT_FORWARD_BYTES) + string(types.Utf8ToBig5("看板 other\x1b[m   11/14 22:20")) + "\n"
	posted := func(comment string) rustWriteAnswer {
		return rustWriteOK(map[string]any{"article": rustWriteSummary("15_other", rustNewTime, "reader", "轉錄"), "comment": []byte(comment), "comment_mtime": rustNewTime})
	}
	s.add(wrapper, path, "reader", body, posted(forward))
	s.add(wrapper, path, "reader", body, posted(forward))
	s.add(wrapper, path, "guest", body, posted(rustWriteComments[0]))
	s.add(wrapper, path, "reader", body, posted(rustWriteComments[1]+rustWriteComments[2]))
	s.add(wrapper, path, "reader", body, posted(""))
	s.add(wrapper, path, "reader", body, posted("x"))
	s.add(wrapper, rustWritePath("open", rustMissingTime, "crosspost"), "reader", body, posted(forward))
	// The source has an article with the same id, and that one has comments.
	read := rustWriteSummary("15_other", rustOwnerTime, "reader", "轉錄")
	read.Read = true
	s.add(wrapper, path, "reader", body, rustWriteOK(map[string]any{"article": read, "comment": []byte(forward), "comment_mtime": rustNewTime}))
	for _, xbid := range []string{"missing", "", "open", "15_other"} {
		s.add(wrapper, path, "reader", `{"xbid":"`+xbid+`"}`, posted(forward))
	}
	s.badBodies(wrapper, path, "reader", `{}`, `{"xbid":1}`)
	for _, answer := range append(append([]rustWriteAnswer{}, rustRefused...), rustUnreadable...) {
		s.add(wrapper, path, "reader", body, answer)
	}
	s.refusing([]string{"article", "comment", "user_read_article"}, func() {
		s.add(wrapper, path, "bm", body, rustWriteOK(map[string]any{"article": rustWriteSummary("15_other", rustMissingTime, "bm", "轉錄"), "comment": []byte(rustWriteComments[1]), "comment_mtime": rustNewTime}))
	})
	return s
}
