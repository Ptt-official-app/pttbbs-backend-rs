package api

import (
	"encoding/json"
	"strings"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

func rustDeleteArticles() (scenarios []*rustWriteScenario) {
	const wrapper, path = "DeleteArticles", "/board/open/deletearticles"
	body := func(times ...int) string {
		aids := []apitypes.FArticleID{}
		for _, time := range times {
			aids = append(aids, rustWriteFArticleID(time))
		}
		return rustJSON(&DeleteArticlesParams{ArticleIDs: aids})
	}
	deleted := func(times ...int) rustWriteAnswer {
		aids := []bbs.ArticleID{}
		for _, time := range times {
			aids = append(aids, rustWriteArticleID(time))
		}
		return rustWriteOK(map[string]any{"aids": aids})
	}
	every := []int{rustOwnerTime, rustReaderTime, rustDeletedTime, rustOtherCaseTime, rustSecondOwnerTime, rustMissingTime, rustOwnerTime, rustHiddenTime}

	// Everybody asks for the same articles, and only those that go-pttbbs has deleted are deleted.
	for _, user := range []string{"owner", "Owner", "bm", "SYSOP", "police", "reader", "silent", "guest"} {
		s := &rustWriteScenario{Name: "DeleteArticles by " + user}
		s.add(wrapper, path, user, body(every...), deleted(rustOwnerTime))
		s.add(wrapper, path, user, body(every...), deleted())
		scenarios = append(scenarios, s)
	}
	s := &rustWriteScenario{Name: "DeleteArticles"}
	s.add(wrapper, "/board/police/deletearticles", "police", body(rustPoliceTime), deleted())
	s.add(wrapper, path, "owner", body(rustReaderTime), deleted())
	s.add(wrapper, path, "owner", body(rustMissingTime))
	s.add(wrapper, path, "owner", body(), deleted())
	s.add(wrapper, path, "owner", `{"aids":["","x"]}`)
	s.badBodies(wrapper, path, "owner", `{}`, `{"aids":null}`, `{"aids":"x"}`, `{"aids":[1]}`)
	for _, answer := range append([]rustWriteAnswer{{Status: 200, Body: "null"}, {Status: 200, Body: "x"}, {Status: 200, Body: "{}"}}, rustRefused...) {
		s.add(wrapper, path, "owner", body(rustOwnerTime), answer)
	}
	s.refusing([]string{"article", "comment", "rank"}, func() {
		s.add(wrapper, path, "bm", body(rustOwnerTime, rustReaderTime), deleted(rustOwnerTime, rustReaderTime))
	})
	s.add(wrapper, path, "bm", body(rustOwnerTime, rustReaderTime))
	s.add(wrapper, path, "bm", body(rustOtherCaseTime, rustSecondOwnerTime), deleted(rustOtherCaseTime))
	s.add("EditArticle", rustWritePath("open", rustOwnerTime, "edit"), "owner", `{}`)
	s.add("CreateRank", rustWritePath("open", rustOwnerTime, "rank"), "reader", `{"rank":1}`)
	// Nobody may write what a request for the hidden board has not shown.
	s.add(wrapper, "/board/hidden/deletearticles", "friend", body(rustHiddenTime), deleted())
	return append(scenarios, s)
}

func rustCreateComments() *rustWriteScenario {
	s := &rustWriteScenario{Name: "CreateComment"}
	const wrapper, body = "CreateComment", `{"type":1,"content":"推文 <&> ☃ é"}`
	path := rustWritePath("open", rustOwnerTime, "comment")
	created := func(comment string, mtime int) rustWriteAnswer {
		return rustWriteOK(map[string]any{"content": []byte(comment), "mtime": mtime})
	}
	recommend, boo := rustWriteComments[0], rustWriteComments[1]
	s.add(wrapper, path, "reader", body, created(recommend, rustNewTime))
	s.add(wrapper, path, "reader", body, created(recommend, rustNewTime))
	s.add(wrapper, path, "Owner", `{"type":2}`, created(boo, rustNewTime+1))
	for _, text := range []string{"{}", `{"type":3,"content":""}`, `{"type":-1,"content":"a\nb\u001b[31m"}`, `{"type":200}`} {
		s.add(wrapper, path, "owner", text, created(boo, 5))
	}
	for _, comment := range []string{"", "x", "x\n", "\n", boo + recommend, recommend + "a reply\n", strings.TrimSuffix(recommend, "\n"), recommend[:20] + "\n"} {
		s.add(wrapper, path, "bm", body, created(comment, rustNewTime+60))
	}
	s.add(wrapper, rustWritePath("open", rustMissingTime, "comment"), "reader", body, created(recommend, rustNewTime))
	s.add(wrapper, rustWritePath("open", rustDeletedTime, "comment"), "reader", body, created(recommend, rustNewTime))
	s.badBodies(wrapper, path, "reader", `{"type":"1"}`, `{"type":1000}`, `{"content":1}`)
	for _, answer := range append(append([]rustWriteAnswer{}, rustRefused...), rustUnreadable...) {
		s.add(wrapper, path, "reader", body, answer)
	}
	s.refusing([]string{"comment", "article"}, func() {
		s.add(wrapper, path, "SYSOP", body, created(boo, rustNewTime+120))
	})
	return s
}

// rustChangeComments are the replies and the deletions, which send the whole article again.
func rustChangeComments(wrapper string, action string, item func(cid string, text string) any) []*rustWriteScenario {
	stores := &rustWriteScenario{Name: wrapper}
	s := stores
	path := rustWritePath("open", rustOwnerTime, action)
	list := func(items ...any) string { return rustJSON(map[string]any{"list": items}) }
	file := rustWriteFile("在 go-pttbbs 改過\n", rustWriteComments...)
	got, edited := rustWriteGot(1, nil), rustWriteEdited(rustOwnerTime+300)
	ids := []string{}
	for _, each := range rustParseWriteComments("10_open", rustOwnerTime, "owner", []byte(strings.Join(rustWriteComments, ""))) {
		ids = append(ids, string(each.CommentID))
	}
	one := list(item(ids[1], "因為 <&> ☃"))

	s.add(wrapper, path, "owner", one, got, edited)
	s.add(wrapper, path, "owner", one, got, edited)
	s.add(wrapper, path, "owner", list(item(ids[0], "再一次"), item(ids[2], "")), rustWriteGot(rustOwnerTime+400, file), rustWriteEdited(rustOwnerTime+500))
	s.add(wrapper, rustWritePath("open", rustSecondOwnerTime, action), "owner", `{"list":[]}`, got, edited)
	for _, time := range []int{rustReaderTime, rustDeletedTime, rustOtherCaseTime, rustMissingTime} {
		s.add(wrapper, rustWritePath("open", time, action), "owner", one)
	}
	s.badBodies(wrapper, path, "owner", `{"list":{}}`, `{"list":["c1"]}`, `{"list":[{"cid":1}]}`, `{"list":[{"cid":"c1","content":"a","reason":1}]}`)

	lists := &rustWriteScenario{Name: wrapper + " of several"}
	s = lists
	// The same comment is there twice, and the last one counts.
	s.add(wrapper, path, "owner", list(item(ids[0], "第一次"), item(ids[1], "別的"), item(ids[0], "第二次")), got, edited)
	s.add(wrapper, path, "owner", `{"list":[]}`, got, edited)
	s.add(wrapper, path, "owner", `{}`, got, edited)
	s.add(wrapper, path, "owner", `{"list":null}`, got, edited)
	// Nothing is stored when one of them is not there.
	s.add(wrapper, path, "owner", list(item(ids[2], "a"), item("missing", "b")), got)
	s.add(wrapper, path, "owner", `{"list":[{}]}`, got)
	s.add(wrapper, path, "owner", `{"list":[{"cid":"`+ids[2]+`"}]}`, got, edited)
	s.add(wrapper, path, "owner", `{"list":[{"cid":"`+ids[2]+`"},null]}`, got)

	fails := &rustWriteScenario{Name: wrapper + " when others fail"}
	s = fails
	s.add(wrapper, path, "owner", one, got, rustLate)
	for _, answer := range append(append([]rustWriteAnswer{}, rustRefused...), rustUnreadable...) {
		s.add(wrapper, path, "owner", one, answer, edited)
		s.add(wrapper, path, "owner", one, got, answer)
	}
	s.add(wrapper, path, "owner", one).Lock = rustLockOf("10_open", rustOwnerTime)
	taking := edited
	taking.TakesLocks = true
	s.add(wrapper, path, "owner", one, got, taking)
	s.refusing([]string{"comment", "content_block", "article", "user_read_article"}, func() {
		s.add(wrapper, path, "owner", list(item(ids[0], "a"), item(ids[1], "b")), got, edited)
	})
	return []*rustWriteScenario{stores, lists, fails}
}

func rustChangeCommentScenarios() (scenarios []*rustWriteScenario) {
	reply := func(cid string, text string) any {
		content := rustWriteContent()
		content[0] = []*types.Rune{rustRune(text, nil)}
		return &apitypes.ReplyCommentParams{CommentID: types.CommentID(cid), Content: content}
	}
	remove := func(cid string, text string) any {
		return &apitypes.DeleteCommentParams{CommentID: types.CommentID(cid), Reason: text}
	}
	scenarios = append(scenarios, rustChangeComments("ReplyComments", "replycomments", reply)...)
	return append(scenarios, rustChangeComments("DeleteComments", "deletecomments", remove)...)
}

// rustOtherCreateTimes have articles whose stored time is not the one in their id. When go-pttbbs has
// newer content, the times of the comments, and so their ids and their order, come from the id.
func rustOtherCreateTimes() (scenarios []*rustWriteScenario) {
	id := string(rustWriteArticleID(rustOwnerTime))
	set := func(name string, value string) json.RawMessage {
		return json.RawMessage(`{"update":"article","updates":[{"q":{"bid":"10_open","aid":"` + id + `"},"u":{"$set":{"` + name + `":{"$numberLong":"` + value + `"}}}}]}`)
	}
	withoutComments := json.RawMessage(`{"delete":"comment","deletes":[{"q":{"bid":"10_open"},"limit":0}]}`)
	files := [][]byte{rustWriteFile("改過\n", rustWriteComments...), rustWriteFile("改過\n", append(rustWriteComments, rustWriteComments[0])...)}
	in2020 := "1600000000000000000"
	for _, each := range []struct {
		wrapper    string
		target     string
		createTime string
	}{
		{"EditArticle", rustWritePath("open", rustOwnerTime, "edit"), in2020},
		{"EditArticle", rustWritePath("open", rustOwnerTime, "edit"), "0"},
		{"ReplyComments", rustWritePath("open", rustOwnerTime, "replycomments"), in2020},
		{"DeleteComments", rustWritePath("open", rustOwnerTime, "deletecomments"), in2020},
		{"GetArticleDetail", "/board/open/article/" + string(rustWriteFArticleID(rustOwnerTime)), in2020},
		{"GetArticleDetail", "/board/open/article/" + string(rustWriteFArticleID(rustOwnerTime)), "0"},
		{"GetArticleBlocks", "/board/open/articleblocks/" + string(rustWriteFArticleID(rustOwnerTime)), in2020},
		{"cron", "/cron/10_open/" + id, in2020},
	} {
		s := &rustWriteScenario{Name: each.wrapper + " with the create time " + each.createTime}
		for idx, file := range files {
			mtime := rustOwnerTime + 200*(idx+1)
			step := s.add(each.wrapper, each.target, "owner", `{}`, rustWriteGot(mtime, file), rustWriteEdited(mtime+100))
			step.Setup = append(step.Setup, set("create_time_nano_ts", each.createTime), set("content_update_nano_ts", "0"))
		}
		s.Steps[0].Setup = append(s.Steps[0].Setup, withoutComments)
		if each.wrapper == "ReplyComments" || each.wrapper == "DeleteComments" {
			// Here go-pttbbs answers with the comments after the edit, and the stored time counts.
			answer := rustWriteOK(map[string]any{"mtime": rustOwnerTime + 900, "content": files[0], "title": "", "class": ""})
			step := s.add(each.wrapper, each.target, "owner", `{}`, rustWriteGot(1, nil), answer)
			step.Setup = append(step.Setup, set("create_time_nano_ts", each.createTime), withoutComments)
		}
		scenarios = append(scenarios, s)
	}
	return scenarios
}

func rustCreateRanks() *rustWriteScenario {
	s := &rustWriteScenario{Name: "CreateRank"}
	const wrapper = "CreateRank"
	path := rustWritePath("open", rustOwnerTime, "rank")
	for _, body := range []string{`{"rank":1}`, `{"rank":1}`, `{"rank":-1}`, `{"rank":0}`, `{}`, `{"rank":-1}`, `{"rank":1}`, `{"rank":2}`, `{"rank":-2}`, `{"rank":9223372036854775807}`} {
		s.add(wrapper, path, "reader", body)
	}
	for _, user := range []string{"bm", "owner", "Owner", "guest", ""} {
		s.add(wrapper, path, user, `{"rank":-1}`)
		s.add(wrapper, path, user, `{"rank":2}`)
	}
	s.add(wrapper, rustWritePath("open", rustOtherCaseTime, "rank"), "owner", `{"rank":1}`)
	s.add(wrapper, rustWritePath("open", rustDeletedTime, "rank"), "reader", `{"rank":1}`)
	s.add(wrapper, rustWritePath("open", rustMissingTime, "rank"), "reader", `{"rank":1}`)
	s.add(wrapper, rustWritePath("hidden", rustHiddenTime, "rank"), "reader", `{"rank":1}`)
	s.badBodies(wrapper, path, "reader", `{"rank":"1"}`, `{"rank":0.5}`, `{"rank":1e0}`)
	s.refusing([]string{"rank", "article"}, func() {
		body := []string{`{"rank":1}`, `{"rank":-1}`, `{"rank":0}`}[len(s.Steps)%3]
		s.add(wrapper, path, "SYSOP", body)
	})
	return s
}

func rustWriteScenarios() (scenarios []*rustWriteScenario) {
	scenarios = append(scenarios, rustCreateArticles(), rustWritePermissions(), rustEditArticles(), rustCrossPosts(), rustCreateComments(), rustCreateRanks())
	scenarios = append(scenarios, rustDeleteArticles()...)
	scenarios = append(scenarios, rustOtherCreateTimes()...)
	return append(scenarios, rustChangeCommentScenarios()...)
}
