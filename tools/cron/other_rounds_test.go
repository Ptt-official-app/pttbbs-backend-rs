package cron

import (
	"fmt"
	"maps"
	"slices"

	"github.com/Ptt-official-app/pttbbs-backend/api"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"google.golang.org/grpc/codes"
)

func rustCases() []*rustCase {
	return slices.Concat(rustGeneralBoards(), rustFullClassBoards(), rustGeneralArticles(), rustArticleDetails(), rustManArticles(), rustManArticleDetails(), rustPopularBoards(), rustUserVisits())
}

func rustKeys[T any](values map[string]T) []string {
	return slices.Sorted(maps.Keys(values))
}

func rustListedBoard(n int, others rustObject) rustObject {
	brdname := fmt.Sprintf("test%d", n)
	board := rustObject{
		"bid":             fmt.Sprintf("%d_%s", n, brdname),
		"brdname":         brdname,
		"pttbid":          n,
		"pttgid":          5,
		"title":           []byte("a board"),
		"class":           []byte("test"),
		"type":            []byte("\xa1\xb7"),
		"moderators":      []string{"SYSOP"},
		"number_of_user":  n,
		"nuser":           n,
		"total":           n,
		"last_post_time":  rustTime,
		"idx_name":        brdname,
		"idx_class":       "test@" + brdname,
		"postlimitlogins": n,
	}
	maps.Copy(board, others)
	return board
}

// rustBoardRounds are the same for both kinds of boards.
func rustBoardRounds(job string, name string, page func(isLast bool, boards ...any) rustAnswer) (cases []*rustCase) {
	add := func(each string, setup []rustSetup, answers ...rustAnswer) {
		cases = append(cases, &rustCase{Name: name + ": " + each, Job: job, Setup: setup, Answers: answers, Rest: rustAnswer{Status: 599}})
	}
	page1 := page(false, rustListedBoard(1, nil), rustListedBoard(2, rustObject{"reason": 1}))
	page2 := page(true, rustListedBoard(3, nil))
	stored := []rustSetup{rustStore("board", rustObject{"bid": "3_test3", "brdname": "old", "update_nano_ts": rustLong(rustTime * rustNano)}, rustObject{"bid": "1_test1", "brdname": "newer", "update_nano_ts": rustLong("{now+60s}")})}
	add("two pages", stored, page1, page2)
	add("only boards that are not allowed", nil, page(true, rustListedBoard(2, rustObject{"reason": 1})))
	add("a next page that stays the same", nil, page1, page1, page1, rustAnswer{Status: 500})
	add("not stored", []rustSetup{rustRefuse("board", rustObject{"bid": rustObject{"$ne": "3_test3"}})}, page1, page2)
	failures := rustFailures()
	for _, name := range rustKeys(failures) {
		add("first page: "+name, nil, failures[name])
		if name != "late" {
			add("second page: "+name, nil, page1, failures[name])
		}
	}
	return cases
}

func rustGeneralBoards() []*rustCase {
	return rustBoardRounds("LoadGeneralBoards", "general boards", func(isLast bool, boards ...any) rustAnswer {
		if isLast {
			return rustOK(rustPage("", boards...))
		}
		return rustOK(rustPage("next&?1", boards...))
	})
}

func rustFullClassBoards() []*rustCase {
	return rustBoardRounds("LoadFullClassBoards", "full class boards", func(isLast bool, boards ...any) rustAnswer {
		nextBid := 1001
		if isLast {
			nextBid = 0
		}
		return rustOK(rustJSON(rustObject{"data": boards, "next_bid": nextBid}))
	})
}

func rustDirectory(entries ...rustEntry) rustAnswer { return rustAnswer{Entries: entries} }

func rustManError(code codes.Code) rustAnswer {
	return rustAnswer{Status: int(code), Body: "an error"}
}

func rustFile(path string) rustEntry { return rustEntry{Path: path, Title: "a file"} }

func rustDir(path string) rustEntry { return rustEntry{Path: path, Title: "a directory", IsDir: true} }

func rustManArticles() (cases []*rustCase) {
	boards := rustStore("board", rustStoredBoard("test1"), rustStoredBoard("test2"))
	add := func(name string, setup []rustSetup, answers ...rustAnswer) {
		cases = append(cases, &rustCase{Name: "man articles: " + name, Job: "LoadManArticles", Setup: append([]rustSetup{boards}, setup...), Answers: answers, Rest: rustManError(codes.Internal)})
	}
	root := rustDirectory(rustFile("M.1700000001.A.001"), rustDir("D1"), rustFile("M.1700000002.A.001"), rustDir("D2"), rustDir("D3"))
	first := rustDirectory(rustDir("D1/D1"), rustFile("D1/M.1700000003.A.001"), rustDir("D1/D2"))
	inner := rustDirectory(rustFile("D1/D1/M.1700000004.A.001"))
	leaf := rustDirectory(rustFile("D3/M.1700000005.A.001"))
	empty := rustDirectory()
	add("directories in directories", nil, root, first, inner, empty, empty, leaf, empty)
	add("a directory that cannot be listed", nil, root, first, rustManError(codes.NotFound), inner, rustManError(codes.Internal), leaf, empty)
	add("a digest that cannot be listed", nil, rustManError(codes.Unavailable), leaf)
	late := rustAnswer{IsLate: true, Entries: leaf.Entries}
	add("mand is late", nil, late, leaf)
	add("mand is late for a directory", nil, root, late, empty, leaf, empty)
	stored := rustStore("man_article",
		rustObject{"bid": "1_test1", "level_idx": "", "pttidx": 0, "aid": "M.1700000009.A.001", "title": "old", "update_nano_ts": rustLong(rustTime * rustNano)},
		rustObject{"bid": "1_test1", "level_idx": "", "pttidx": 1, "aid": "M.1700000009.A.002", "title": "newer", "update_nano_ts": rustLong("{now+60s}")},
		rustObject{"bid": "1_test1", "level_idx": "", "pttidx": 2, "aid": "M.1700000009.A.003", "title": "gone", "update_nano_ts": rustLong(rustTime * rustNano)},
	)
	add("a digest that has changed", []rustSetup{stored}, rustDirectory(rustFile("M.1700000001.A.001"), rustFile("M.1700000002.A.001")), empty)
	add("a directory is not stored", []rustSetup{rustRefuse("man_article", rustObject{"level_idx": rustObject{"$ne": "D1"}})}, root, first, empty, leaf, empty)
	add("a digest is not stored", []rustSetup{rustRefuse("man_article", rustObject{"aid": rustObject{"$ne": "D3"}})}, root, leaf)
	add("an entry without a path", nil, root, rustDirectory(rustEntry{Title: "no path"}))
	add("a board that cannot be read", []rustSetup{rustStore("board", rustObject{"bid": 5, "brdname": "test0"})})
	return append(cases, rustBoardPages("LoadManArticles", rustManError(codes.Internal), "man articles")...)
}

func rustManArticleDetails() (cases []*rustCase) {
	board := rustStore("board", rustStoredBoard("test1"))
	entry := func(level string, idx int, path string, others rustObject) any {
		document := rustObject{
			"bid":           "1_test1",
			"level_idx":     level,
			"pttidx":        idx,
			"aid":           path,
			"title":         "a title",
			"mtime_nano_ts": rustLong(rustTime * rustNano),
		}
		maps.Copy(document, others)
		return document
	}
	isDir := rustObject{"is_dir": true}
	add := func(name string, setup []rustSetup, answers ...rustAnswer) *rustCase {
		each := &rustCase{Name: "man article details: " + name, Job: "LoadManArticleDetails", Setup: append([]rustSetup{board}, setup...), Answers: answers, Rest: rustManError(codes.Internal)}
		cases = append(cases, each)
		return each
	}
	add("every order of the times", []rustSetup{rustStore("man_article", rustContentTimes(func(n int, times rustObject) any {
		return entry("", n, fmt.Sprintf("M.170000000%d.A.001", n), times)
	})...)})

	tree := rustStore("man_article",
		entry("", 2, "M.2.A.001", nil),
		entry("", 1, "D1", isDir),
		entry("", 0, "M.1.A.001", nil),
		entry("", 3, "D2", isDir),
		entry("D1", 0, "D1/D1", isDir),
		entry("D1", 1, "D1/M.3.A.001", nil),
		entry("D1/D1", 0, "D1/D1/M.4.A.001", nil),
		entry("D2", 0, "D2/M.5.A.001", nil),
		entry("D3", 0, "D3/M.6.A.001", nil),
	)
	content := rustAnswer{Body: "some content\r\n\x1b[1;31mred\x1b[m\r\n"}
	add("directories in directories", []rustSetup{tree}, content, content, content, content, content)
	add("mand cannot find some", []rustSetup{tree}, rustManError(codes.NotFound), content, rustAnswer{}, content, rustManError(codes.Internal))
	add("content that is not stored", []rustSetup{tree, rustRefuse("man_content_block", rustObject{"aid": rustObject{"$ne": "M.1.A.001"}})}, content, content, content, content, content)
	add("somebody else is loading it", []rustSetup{tree}, content, content, content, content).Lock = schema.RDB_PREFIX_LOCK + api.ManArticleLockKey("1_test1", "M.1.A.001")
	wrong := rustObject{"title": 5}
	add("a directory that cannot be read", []rustSetup{tree, rustStore("man_article", entry("D1", 2, "D1/M.7.A.001", wrong))}, content, content, content)
	add("a digest that cannot be read", []rustSetup{tree, rustStore("man_article", entry("", 4, "M.7.A.001", wrong)), rustStore("board", rustStoredBoard("test2")), rustStore("man_article", entry("", 0, "M.8.A.001", rustObject{"bid": "1_test2"}))}, content)
	add("a board that cannot be read", []rustSetup{tree, rustStore("board", rustObject{"bid": 5, "brdname": "test0"})})
	on := func(brdname string) any {
		return entry("", 0, "M.1.A.001", rustObject{"bid": "1_" + brdname})
	}
	for _, each := range rustBoardPages("LoadManArticleDetails", rustManError(codes.Internal), "man article details") {
		each.Setup = append(each.Setup, rustStore("man_article", on("test1001"), on("test1000"), on("test0001")))
		cases = append(cases, each)
	}
	return cases
}

func rustPopularBoards() (cases []*rustCase) {
	board := func(name string, others rustObject) any {
		document := rustObject{
			"bid":                       name,
			"brdname":                   name,
			"lemmy_id":                  5,
			"is_over_18_update_nano_ts": rustLong("{now-1s}"),
			"update_nano_ts":            rustLong(rustTime * rustNano),
			"is_popular":                true,
		}
		maps.Copy(document, others)
		return document
	}
	setup := []rustSetup{rustStore("board", board("test1", nil), board("test2", nil), board("test3", nil))}
	row := func(name string, users int) string {
		return fmt.Sprintf(`<div class="b-ent"><a class="board" href="/bbs/%s/index.html"><div class="board-name">%s</div><div class="board-nuser"><span class="hl">%d</span></div><div class="board-class">test</div><div class="board-title">◎a board</div></a></div>`, name, name, users)
	}
	page := func(rows string) rustAnswer { return rustOK("<html><body>" + rows + "</body></html>") }
	summary := rustOK(rustJSON(rustObject{"data": rustListedBoard(1, nil)}))
	for _, each := range []struct {
		name    string
		answers []rustAnswer
	}{
		{"two boards", []rustAnswer{page(row("test1", 100) + row("test2", 50)), summary, {Status: 500}}},
		{"no boards", []rustAnswer{page("")}},
		{"status 500", []rustAnswer{{Status: 500, Body: "an error"}}},
		{"late", []rustAnswer{{Status: 200, Body: row("test1", 100), IsLate: true}}},
	} {
		cases = append(cases, &rustCase{Name: "popular boards: " + each.name, Job: "LoadPopularBoards", Setup: setup, Answers: each.answers, Rest: rustAnswer{Status: 599}})
	}
	return cases
}

func rustUserVisits() []*rustCase {
	visit := func(userID string, updateNanoTS string) any {
		return rustObject{"user_id": userID, "action": "/", "update_nano_ts": rustLong(updateNanoTS)}
	}
	return []*rustCase{
		{Name: "user visits: none", Job: "CalculateUserVisit"},
		{Name: "user visits: some are old", Job: "CalculateUserVisit", Setup: []rustSetup{rustStore("user_visit", visit("user1", "{now-1s}"), visit("user2", "{now-590s}"), visit("user3", "{now-610s}"))}},
	}
}
