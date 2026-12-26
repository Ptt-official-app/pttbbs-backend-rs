package cron

import (
	"encoding/json"
	"fmt"
	"maps"
	"strings"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/api"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

const (
	rustTime = 1_700_000_000
	rustNano = 1_000_000_000

	rustNoArticles = `{"data":[]}`
)

type rustObject = map[string]any

func rustJSON(value any) string {
	text, err := json.Marshal(value)
	if err != nil {
		panic(err)
	}
	return string(text)
}

func rustLong(value any) rustObject {
	return rustObject{"$numberLong": fmt.Sprint(value)}
}

func rustStore(collection string, documents ...any) rustSetup {
	return rustSetup{Command: fmt.Sprintf(`{"insert":%q,"documents":%s}`, collection, rustJSON(documents))}
}

// rustRefuse lets a write to the collection fail when the document would not match.
func rustRefuse(collection string, validator any) rustSetup {
	return rustSetup{Command: fmt.Sprintf(`{"collMod":%q,"validator":%s}`, collection, rustJSON(validator))}
}

func rustStoredBoard(brdname string) rustObject {
	return rustObject{"bid": "1_" + brdname, "brdname": brdname}
}

// rustManyBoards stores test0001, test0002, ...
func rustManyBoards(number int) rustSetup {
	setup := rustStore("board", rustStoredBoard("test{n}"))
	setup.Repeat = number
	return setup
}

func rustArticleID(createTime int) bbs.ArticleID {
	filename := &ptttype.Filename_t{}
	copy(filename[:], fmt.Sprintf("M.%d.A.001", createTime))
	return bbs.ToArticleID(filename)
}

func rustIdx(createTime int) string {
	return fmt.Sprintf("%d@%s", createTime, rustArticleID(createTime))
}

// rustStoredArticle was created at rustTime+n, and is on board test1.
func rustStoredArticle(n int, others rustObject) rustObject {
	article := rustObject{
		"bid":                 "1_test1",
		"aid":                 rustArticleID(rustTime + n),
		"title":               fmt.Sprintf("title %d", n),
		"create_time_nano_ts": rustLong((rustTime + n) * rustNano),
		"mtime_nano_ts":       rustLong((rustTime + n) * rustNano),
		"pttidx":              rustIdx(rustTime + n),
		"update_nano_ts":      rustLong((rustTime + 1000) * rustNano),
	}
	maps.Copy(article, others)
	article["baid"] = fmt.Sprintf("%v:%v", article["bid"], article["aid"])
	return article
}

func rustListedArticle(boardID string, n int, others rustObject) rustObject {
	createTime := rustTime + n
	article := rustObject{
		"bid":         boardID,
		"aid":         rustArticleID(createTime),
		"filename":    fmt.Sprintf("M.%d.A.001", createTime),
		"create_time": createTime,
		"modified":    createTime + 5,
		"recommend":   n,
		"owner":       "SYSOP",
		"title":       []byte(fmt.Sprintf("new %d", n)),
		"full_title":  []byte(fmt.Sprintf("[class] new %d", n)),
		"class":       []byte("class"),
		"idx":         rustIdx(createTime),
	}
	maps.Copy(article, others)
	return article
}

func rustPage(nextIdx string, items ...any) string {
	if items == nil {
		items = []any{}
	}
	return rustJSON(rustObject{"data": items, "next_idx": nextIdx})
}

func rustOK(body string) rustAnswer { return rustAnswer{Status: 200, Body: body} }

// rustFailures are answers that go-pttbbs should not give.
func rustFailures() map[string]rustAnswer {
	return map[string]rustAnswer{
		"status 500":     {Status: 500, Body: `{"Msg":"internal"}`},
		"status 404":     {Status: 404, Body: `not found`},
		"status 201":     {Status: 201, Body: rustNoArticles},
		"late":           {Status: 200, Body: rustNoArticles, IsLate: true},
		"no answer body": rustOK(""),
		"cut off JSON":   rustOK(`{"data":[{"bid":"1_test1"`),
		"another type":   rustOK(`{"data":"text"}`),
		"null":           rustOK("null"),
		"null in list":   rustOK(`{"data":[null]}`),
		"empty object":   rustOK("{}"),
		"null list":      rustOK(`{"data":null}`),
		"empty list":     rustOK(rustNoArticles),
	}
}

func rustGeneralArticles() (cases []*rustCase) {
	boards := rustStore("board", rustStoredBoard("test2"), rustStoredBoard("test1"))
	articles := rustStore("article",
		rustStoredArticle(1, nil),
		rustStoredArticle(2, nil),
		rustStoredArticle(3, rustObject{"is_bottom": true}),
		rustStoredArticle(4, nil),
		rustStoredArticle(5, rustObject{"deleted": true}),
		rustStoredArticle(6, rustObject{"update_nano_ts": rustLong("{now+60s}")}),
		rustStoredArticle(7, rustObject{"bid": "1_test2"}),
		rustStoredArticle(8, rustObject{"bid": "1_other"}),
	)
	page1 := rustOK(rustPage("next&?1", rustListedArticle("1_test1", 1, nil), rustListedArticle("1_test1", 9, nil)))
	page2 := rustOK(rustPage("", rustListedArticle("1_test1", 2, nil)))
	bottom := rustOK(rustPage("", rustListedArticle("1_test1", 3, nil)))
	other := []rustAnswer{rustOK(rustPage("", rustListedArticle("1_test2", 7, nil))), rustOK(rustNoArticles)}
	add := func(name string, setup []rustSetup, answers ...rustAnswer) *rustCase {
		each := &rustCase{Name: "general articles: " + name, Job: "LoadGeneralArticles", Setup: append([]rustSetup{boards, articles}, setup...), Answers: answers}
		cases = append(cases, each)
		return each
	}
	add("articles that are gone", nil, append([]rustAnswer{page1, page2, bottom}, other...)...)
	add("deleted ones that are back", nil, append([]rustAnswer{rustOK(rustPage("", rustListedArticle("1_test1", 5, nil), rustListedArticle("1_test1", 6, nil), rustListedArticle("1_test1", 1, rustObject{"deleted": true}))), bottom}, other...)...)
	add("the same one on both pages and at the bottom", nil, append([]rustAnswer{page1, rustOK(rustPage("", rustListedArticle("1_test1", 1, rustObject{"recommend": 50}))), rustOK(rustPage("", rustListedArticle("1_test1", 1, rustObject{"recommend": 60})))}, other...)...)

	failures := rustFailures()
	for _, name := range rustKeys(failures) {
		failure := failures[name]
		// They go on with the next request, unlike the others.
		isList := strings.Contains(name, "empty") || name == "null list"
		isPanic := name == "null" || name == "null in list"
		rest := other
		if isPanic {
			rest = nil
		}
		first, second := append([]rustAnswer{failure}, rest...), append([]rustAnswer{page1, failure}, rest...)
		if isList {
			first, second = append([]rustAnswer{failure, bottom}, rest...), append([]rustAnswer{page1, failure, bottom}, rest...)
		}
		add("first page: "+name, nil, first...)
		add("second page: "+name, nil, second...)
		add("bottom: "+name, nil, append([]rustAnswer{page1, page2, failure}, rest...)...)
	}
	add("an empty list with a next page", nil, append([]rustAnswer{rustOK(rustPage("next")), page2, bottom}, other...)...)
	add("a next page that stays the same", nil, append([]rustAnswer{page1, page1, page1, failures["status 500"]}, other...)...)
	add("a next page that stays the same for a while", nil, append([]rustAnswer{page1, page1, page2, bottom}, other...)...)
	refused := func(n int) rustSetup {
		return rustRefuse("article", rustObject{"aid": rustObject{"$ne": rustArticleID(rustTime + n)}})
	}
	add("the first page is not stored", []rustSetup{refused(9)}, append([]rustAnswer{page1}, other...)...)
	add("the second page is not stored", []rustSetup{refused(2)}, append([]rustAnswer{page1, page2}, other...)...)
	add("the bottom is not stored", []rustSetup{refused(3)}, append([]rustAnswer{page1, page2, bottom}, other...)...)
	add("deleting fails", []rustSetup{refused(4)}, append([]rustAnswer{page1, page2, bottom}, other...)...)
	add("a board that cannot be read", []rustSetup{rustStore("board", rustObject{"bid": 5, "brdname": "test0"})})
	add("a deleted board", []rustSetup{{Command: `{"update":"board","updates":[{"q":{"brdname":"test1"},"u":{"$set":{"deleted":true}}}]}`}}, append([]rustAnswer{page1, page2, bottom}, other...)...)

	full := []any{}
	for n := range N_ARTICLES {
		full = append(full, rustListedArticle("1_test1", n, nil))
	}
	add("a full page and no next one", nil, append([]rustAnswer{rustOK(rustPage("", full...)), bottom}, other...)...)
	add("a full page and an empty one", nil, append([]rustAnswer{rustOK(rustPage("next", full...)), rustOK(rustNoArticles), bottom}, other...)...)
	return append(cases, rustBoardPages("LoadGeneralArticles", rustAnswer{Status: 500}, "general articles")...)
}

// rustBoardPages are rounds with as many boards as fit in a page, and one more.
func rustBoardPages(job string, rest rustAnswer, name string) (cases []*rustCase) {
	for _, number := range []int{N_BOARDS, N_BOARDS + 1} {
		cases = append(cases, &rustCase{
			Name:  fmt.Sprintf("%s: %d boards", name, number),
			Job:   job,
			Setup: []rustSetup{rustManyBoards(number)},
			Rest:  rest,
		})
	}
	return cases
}

func rustContent(mtime int, content string) rustAnswer {
	return rustOK(rustJSON(rustObject{"mtime": mtime, "content": []byte(types.Utf8ToBig5(content)), "hash": 1}))
}

func rustArticleDetails() (cases []*rustCase) {
	board := rustStore("board", rustStoredBoard("test1"))
	add := func(name string, setup []rustSetup, answers ...rustAnswer) *rustCase {
		each := &rustCase{Name: "article details: " + name, Job: "LoadArticleDetails", Setup: append([]rustSetup{board}, setup...), Answers: answers, Rest: rustAnswer{Status: 500}}
		cases = append(cases, each)
		return each
	}
	add("every order of the times", []rustSetup{rustStore("article", rustContentTimes(func(n int, times rustObject) any {
		return rustStoredArticle(n, times)
	})...)})

	stale := func(n int, others rustObject) rustObject {
		content := rustObject{"content_mtime_nano_ts": rustLong((rustTime - 10) * rustNano), "content_md5": "old", "ip": "1.2.3.4"}
		maps.Copy(content, others)
		return rustStoredArticle(n, content)
	}
	four := rustStore("article",
		stale(1, nil),
		stale(2, nil),
		stale(3, rustObject{"deleted": true}),
		stale(4, rustObject{"content_update_nano_ts": rustLong("{now-1s}")}),
	)
	text := "作者: SYSOP (sysop) 看板: test1\r\n標題: title\r\n時間: Wed Nov 15 06:13:20 2023\r\n\r\ncontent\r\n\r\n--\r\n※ 發信站: 批踢踢 docker(pttdocker.test), 來自: 172.22.0.1\r\n"
	content := rustContent(rustTime+20, text)
	last := rustContent(rustTime+30, "the last one")
	add("new content", []rustSetup{four}, content, last)
	add("the content has not changed", []rustSetup{four}, rustContent(rustTime-10, text), last)
	add("the content is a second newer", []rustSetup{four}, rustContent(rustTime-9, text), last)
	add("no content", []rustSetup{four}, rustOK(fmt.Sprintf(`{"mtime":%d,"content":null}`, rustTime+20)), last)
	add("empty content", []rustSetup{four}, rustContent(rustTime+20, ""), last)
	failures := rustFailures()
	for _, name := range rustKeys(failures) {
		add(name, []rustSetup{four}, failures[name], last)
	}
	add("the content is not stored", []rustSetup{four, rustRefuse("content_block", rustObject{"aid": rustObject{"$ne": rustArticleID(rustTime + 1)}})}, content, last)
	add("the content of the article is not stored", []rustSetup{four, rustRefuse("article", rustObject{"aid": rustObject{"$ne": rustArticleID(rustTime + 1)}})}, content, last)
	add("somebody else is loading it", []rustSetup{four}, last).Lock = schema.RDB_PREFIX_LOCK + api.ArticleLockKey("1_test1", rustArticleID(rustTime+1))
	add("an invalid article id", []rustSetup{rustStore("article", stale(1, rustObject{"aid": "-"}), stale(2, nil))}, last)
	add("an article that cannot be read", []rustSetup{four, rustStore("article", rustObject{"bid": "1_test1", "aid": 5}), rustStore("board", rustStoredBoard("test2")), rustStore("article", stale(6, rustObject{"bid": "1_test2"}))}, last)
	add("a board that cannot be read", []rustSetup{four, rustStore("board", rustObject{"bid": 5, "brdname": "test0"})})

	many := func(number int) rustSetup {
		documents := []any{}
		for n := range number {
			documents = append(documents, rustObject{"bid": "1_test1", "aid": rustArticleID(rustTime + n), "pttidx": fmt.Sprintf("%04d", n)})
		}
		return rustStore("article", documents...)
	}
	for _, number := range []int{N_ARTICLE_DETAILS, N_ARTICLE_DETAILS + 1, 2*N_ARTICLE_DETAILS + 1} {
		add(fmt.Sprintf("%d articles", number), []rustSetup{many(number)})
	}
	on := func(brdname string, n int) any {
		return stale(n, rustObject{"bid": "1_" + brdname})
	}
	for _, each := range rustBoardPages("LoadArticleDetails", rustAnswer{Status: 500}, "article details") {
		each.Setup = append(each.Setup, rustStore("article", on("test1001", 1), on("test1000", 2), on("test0001", 3)))
		cases = append(cases, each)
	}
	return cases
}

// rustContentTimes are documents with every order of the time of the article, that of its content and
// that of the last update of the content.
func rustContentTimes(document func(n int, times rustObject) any) (documents []any) {
	for contentMTime := -1; contentMTime <= 1; contentMTime++ {
		for update := -1; update <= 1; update++ {
			documents = append(documents, document(len(documents), rustObject{
				"mtime_nano_ts":          rustLong(rustTime * rustNano),
				"content_mtime_nano_ts":  rustLong(rustTime*rustNano + contentMTime),
				"content_update_nano_ts": rustLong(rustTime*rustNano + update),
			}))
		}
	}
	return documents
}
