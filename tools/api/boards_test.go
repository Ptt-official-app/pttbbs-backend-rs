package api

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	pttbbstypes "github.com/Ptt-official-app/go-pttbbs/types"
	"github.com/Ptt-official-app/pttbbs-backend/boardd"
	"github.com/Ptt-official-app/pttbbs-backend/oidcop"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
	"google.golang.org/grpc"
)

// rustBoardScenario is a list of requests to the handlers of boards and favorites, which share the
// databases. The databases are empty but for the boards and the users of rustBoardUsers.
type rustBoardScenario struct {
	Name      string          `json:"name"`
	AllGuest  bool            `json:"all_guest"`
	WhiteList map[string]int  `json:"white_list"`
	BlackList map[string]bool `json:"black_list"`
	// Boards are in the database, and go-pttbbs knows them.
	Boards []*bbs.BoardSummary `json:"boards"`
	// Hidden are the ids of the boards that go-pttbbs does not show to the user.
	Hidden    []ptttype.Bid  `json:"hidden"`
	WebBoards []rustWebBoard `json:"web_boards"`
	// HotBoards are the answer of boardd. Without any, the mock answers.
	HotBoards []rustHotBoard   `json:"hot_boards"`
	Steps     []*rustBoardStep `json:"steps"`
}

type rustWebBoard struct {
	Name      string `json:"name"`
	NUser     int    `json:"n_user"`
	IsPopular bool   `json:"is_popular"`
	IsOver18  bool   `json:"is_over18"`
}

type rustHotBoard struct {
	Bid      uint32 `json:"bid"`
	Name     string `json:"name"`
	NumPosts uint32 `json:"num_posts"`
}

// rustBoardd is the mock of boardd with other hot boards.
type rustBoardd struct {
	*boardd.MockClientConn
	hotBoards []rustHotBoard
}

func (b *rustBoardd) Invoke(ctx context.Context, method string, args any, reply any, opts ...grpc.CallOption) error {
	hotBoards, ok := reply.(*boardd.HotboardReply)
	if !ok {
		return b.MockClientConn.Invoke(ctx, method, args, reply, opts...)
	}
	for _, each := range b.hotBoards {
		hotBoards.Boards = append(hotBoards.Boards, &boardd.Board{Bid: each.Bid, Name: each.Name, NumPosts: each.NumPosts})
	}
	return nil
}

// rustAnswer is what go-pttbbs answers. In the body, `{boards}` are the boards that the request asks
// for, and `{written}` is the content of the last favorites that were written.
type rustAnswer struct {
	Status int    `json:"status"`
	Body   string `json:"body"`
}

type rustBoardStep struct {
	Wrapper string       `json:"wrapper"`
	Target  string       `json:"target"`
	Body    string       `json:"body"`
	User    string       `json:"user"`
	Over18  bool         `json:"over18"`
	Answers []rustAnswer `json:"answers"`

	// Status is 0 when the handler panics.
	Status       int      `json:"status"`
	ResponseBody string   `json:"response_body"`
	Requests     []string `json:"requests"`
}

var rustBoardUsers = []*schema.UserDetail{
	{UserID: "SYSOP", Username: "SYSOP", Over18: true, Userlevel: ptttype.PERM_SYSOP | ptttype.PERM_LOGINOK},
	{UserID: "creator", Username: "creator", Over18: true, Userlevel: ptttype.PERM_BOARD | ptttype.PERM_LOGINOK},
	{UserID: "reader", Username: "reader", Over18: true, Userlevel: ptttype.PERM_LOGINOK},
	{UserID: "child", Username: "child", Userlevel: ptttype.PERM_LOGINOK},
	{UserID: "guest", Username: "guest", Over18: true},
}

type rustBoardRoute struct {
	method  string
	route   string
	wrapper gin.HandlerFunc
}

var rustBoardRoutes = map[string]rustBoardRoute{
	"GetBoardDetail":            {"GET", GET_BOARD_DETAIL_R, GetBoardDetailWrapper},
	"GetBoardDetailAllGuest":    {"GET", GET_BOARD_DETAIL_R, GetBoardDetailAllGuestWrapper},
	"GetBoardSummary":           {"GET", GET_BOARD_SUMMARY_R, GetBoardSummaryWrapper},
	"GetBoardSummaryAllGuest":   {"GET", GET_BOARD_SUMMARY_R, GetBoardSummaryAllGuestWrapper},
	"LoadPopularBoards":         {"GET", LOAD_POPULAR_BOARDS_R, LoadPopularBoardsWrapper},
	"LoadPopularBoardsAllGuest": {"GET", LOAD_POPULAR_BOARDS_R, LoadPopularBoardsAllGuestWrapper},
	"LoadGeneralBoards":         {"GET", LOAD_GENERAL_BOARDS_R, LoadGeneralBoardsWrapper},
	"LoadGeneralBoardsByClass":  {"GET", LOAD_GENERAL_BOARDS_BY_CLASS_R, LoadGeneralBoardsByClassWrapper},
	"LoadAutoCompleteBoards":    {"GET", LOAD_AUTO_COMPLETE_BOARDS_R, LoadAutoCompleteBoardsWrapper},
	"LoadClassBoards":           {"GET", LOAD_CLASS_BOARDS_R, LoadClassBoardsWrapper},
	"CreateBoard":               {"POST", CREATE_BOARD_R, CreateBoardWrapper},
	"LoadFavoriteBoards":        {"GET", LOAD_FAVORITE_BOARDS_R, LoadFavoriteBoardsWrapper},
	"AddFavoriteBoard":          {"POST", ADD_FAVORITE_BOARD_R, AddFavoriteBoardWrapper},
	"AddFavoriteFolder":         {"POST", ADD_FAVORITE_FOLDER_R, AddFavoriteFolderWrapper},
	"AddFavoriteLine":           {"POST", ADD_FAVORITE_LINE_R, AddFavoriteLineWrapper},
	"DeleteFavorite":            {"POST", DELETE_FAVORITE_R, DeleteFavoriteWrapper},
}

func rustBoard(bid ptttype.Bid, brdname string, attr ptttype.BrdAttr) *bbs.BoardSummary {
	statAttr := ptttype.NBRD_BOARD
	if attr&ptttype.BRD_GROUPBOARD != 0 {
		statAttr = ptttype.NBRD_FOLDER
	}
	class := []byte("CTF1")
	return &bbs.BoardSummary{
		Gid: 3, Bid: bid, BBoardID: bbs.BBoardID(bid.String() + "_" + brdname), BrdAttr: attr, StatAttr: statAttr, Brdname: brdname,
		RealTitle: types.Utf8ToBig5("測試" + brdname), BoardClass: class, BoardType: types.Utf8ToBig5("◎"), BM: []bbs.UUserID{"okcool"},
		LastPostTime: 1234567890, NUser: int32(bid) * 10, Total: 5, IdxByName: brdname, IdxByClass: bbs.SerializeBoardIdxByClassStr(class, brdname),
	}
}

func rustBoardWith(board *bbs.BoardSummary, change func(board *bbs.BoardSummary)) *bbs.BoardSummary {
	change(board)
	return board
}

func rustBoardsBody(nextIdx string, boards ...*bbs.BoardSummary) string {
	body, _ := json.Marshal(map[string]any{"data": boards, "next_idx": nextIdx})
	return string(body)
}

func rustFavBody(mtime int, content []byte) string {
	return fmt.Sprintf(`{"mtime":%d,"content":"%s"}`, mtime, base64.StdEncoding.EncodeToString(content))
}

const (
	rustNoFav     = `{"mtime":0,"content":null}`
	rustForbidden = `{"Msg":"not permitted <here>"}`
)

func rustOK(bodies ...string) (answers []rustAnswer) {
	answers = []rustAnswer{}
	for _, body := range bodies {
		answers = append(answers, rustAnswer{200, body})
	}
	return answers
}

func rustGet(wrapper string, target string, user string, answers ...rustAnswer) *rustBoardStep {
	return rustPost(wrapper, target, user, "", answers...)
}

func rustPost(wrapper string, target string, user string, body string, answers ...rustAnswer) *rustBoardStep {
	return &rustBoardStep{Wrapper: wrapper, Target: target, User: user, Body: body, Answers: append([]rustAnswer{}, answers...)}
}

// rustWithOver18 sends the cookie of a client who says to be over 18.
func rustWithOver18(step *rustBoardStep) *rustBoardStep {
	step.Over18 = true
	return step
}

var rustInvalidLimits = []string{"-1", "0", "201", "4611686018427387904", "x"}

// rustGeneralBoards are the three lists that go-pttbbs makes.
func rustGeneralBoards() (scenarios []*rustBoardScenario) {
	stored := rustBoardWith(rustBoard(7, "read", 0), func(board *bbs.BoardSummary) { board.Read = true })
	list := rustBoardsBody(
		"next",
		stored,
		rustBoardWith(rustBoard(8, "secret", 0), func(board *bbs.BoardSummary) { board.Reason = 1 }),
		rustBoard(9, "unread", 0),
		rustBoardWith(rustBoard(10, "folder", ptttype.BRD_GROUPBOARD), func(board *bbs.BoardSummary) { board.BM = nil }),
		rustBoardWith(rustBoard(11, "empty", 0), func(board *bbs.BoardSummary) { board.Total = 0 }),
	)
	again := rustBoardsBody(
		"",
		rustBoard(7, "read", 0),
		rustBoardWith(rustBoard(7, "read", 0), func(board *bbs.BoardSummary) { board.LastPostTime = 2147483647 }),
	)
	later := rustBoardsBody("", rustBoardWith(rustBoard(7, "read", 0), func(board *bbs.BoardSummary) { board.LastPostTime = 2147483647 }))
	for name, path := range map[string]string{"LoadGeneralBoards": "/boards", "LoadGeneralBoardsByClass": "/boards/byclass", "LoadAutoCompleteBoards": "/boards/autocomplete"} {
		scenario := &rustBoardScenario{Name: name}
		get := func(query string, user string, answers ...rustAnswer) {
			scenario.Steps = append(scenario.Steps, rustGet(name, path+"?"+query, user, answers...))
		}
		get("", "reader", rustOK(list, rustNoFav)...)
		// The user has read the board now, and nobody else.
		get("", "reader", rustOK(again, rustNoFav)...)
		get("", "reader", rustOK(rustBoardsBody("", rustBoard(7, "read", 0)), rustNoFav)...)
		get("", "reader", rustOK(later, rustNoFav)...)
		get("", "child", rustOK(rustBoardsBody("", rustBoard(7, "read", 0)), rustNoFav)...)
		get("", "", rustOK(rustBoardsBody("", rustBoard(7, "read", 0)), rustNoFav)...)
		get("title=%E6%B8%AC+%26&keyword=%E6%B8%ACa&brdname=%E6%B8%ACb&start_idx=a%2Fb%26&asc=false&limit=2", "reader", rustOK(list, rustNoFav)...)
		get("asc=true&limit=200", "reader", rustOK(rustBoardsBody(""), rustNoFav)...)
		get("limit=1", "reader", rustOK(`{"data":null,"next_idx":"x"}`, rustNoFav)...)
		get("asc=x", "reader")
		for _, limit := range rustInvalidLimits {
			get("limit="+limit, "reader")
		}
		get("", "reader", rustAnswer{403, rustForbidden})
		get("", "reader", rustAnswer{500, `{"Msg":"internal"}`})
		get("", "reader", rustAnswer{200, "x"})
		get("", "reader", rustAnswer{200, "null"})
		get("", "reader", rustAnswer{200, `{"data":[null]}`})
		get("", "reader", rustAnswer{200, list}, rustAnswer{403, rustForbidden})
		scenarios = append(scenarios, scenario)
	}
	slices.SortFunc(scenarios, func(a, b *rustBoardScenario) int { return strings.Compare(a.Name, b.Name) })
	return scenarios
}

func rustClassBoards() *rustBoardScenario {
	class := rustBoardWith(rustBoard(3, "class", ptttype.BRD_GROUPBOARD), func(board *bbs.BoardSummary) { board.Gid = 1 })
	secretClass := rustBoardWith(rustBoard(4, "secretclass", ptttype.BRD_GROUPBOARD|ptttype.BRD_HIDE), func(board *bbs.BoardSummary) { board.Gid = 1 })
	adultClass := rustBoardWith(rustBoard(5, "adultclass", ptttype.BRD_GROUPBOARD|ptttype.BRD_OVER18), func(board *bbs.BoardSummary) { board.Gid = 1 })
	scenario := &rustBoardScenario{
		Name:   "LoadClassBoards",
		Boards: []*bbs.BoardSummary{class, secretClass, adultClass},
		Hidden: []ptttype.Bid{11, 12, 13, 16},
	}
	// The order by class is the other way round.
	for idx, brdname := range []string{"a", "b", "c", "d", "e", "f", "g", "h"} {
		scenario.Boards = append(scenario.Boards, rustBoardWith(rustBoard(ptttype.Bid(10+idx), brdname, 0), func(board *bbs.BoardSummary) {
			board.IdxByClass = strconv.Itoa(9-idx) + "@" + brdname
			board.Read = idx == 0
		}))
	}
	const nAnswers = 5
	boards := []rustAnswer{}
	for range nAnswers {
		boards = append(boards, rustAnswer{200, `{"data":[{boards}]}`})
	}
	get := func(target string, user string, answers ...rustAnswer) {
		scenario.Steps = append(scenario.Steps, rustGet("LoadClassBoards", target, user, answers...))
	}
	for _, sortBy := range []string{"0", "1"} {
		for _, asc := range []string{"true", "false"} {
			for _, limit := range []string{"1", "2", "3", "4", "8", "200"} {
				get("/cls/3?sortby="+sortBy+"&asc="+asc+"&limit="+limit, "reader", boards...)
			}
		}
	}
	get("/cls/3", "reader", boards...)
	get("/cls/3", "SYSOP", boards...)
	for _, startIdx := range []string{"e", "bb", "z", "0"} {
		for _, asc := range []string{"true", "false"} {
			get("/cls/3?limit=2&asc="+asc+"&start_idx="+startIdx, "reader", boards...)
		}
	}
	get("/cls/3?sortby=1&start_idx=5%40e&limit=1", "reader", boards...)
	// These orders are not valid.
	get("/cls/3?sortby=2", "reader")
	get("/cls/3?sortby=2&start_idx=a", "reader")
	get("/cls/4", "reader")
	get("/cls/4", "SYSOP")
	get("/cls/5", "reader")
	get("/cls/5", "child")
	get("/cls/5", "")
	scenario.Steps = append(scenario.Steps, rustWithOver18(rustGet("LoadClassBoards", "/cls/5", "")))
	get("/cls/99", "reader")
	get("/cls/0", "reader")
	get("/cls/-1", "reader")
	get("/cls/x", "reader")
	get("/cls/3", "", boards...)
	for _, limit := range rustInvalidLimits {
		get("/cls/3?limit="+limit, "reader")
		get("/cls/0?limit="+limit, "reader")
	}
	get("/cls/3", "reader", rustAnswer{403, rustForbidden})
	get("/cls/3?limit=2", "reader", rustAnswer{200, `{"data":[{boards}]}`}, rustAnswer{403, rustForbidden})
	get("/cls/3", "reader", rustAnswer{200, `{"data":null}`})
	return scenario
}

func rustOneBoard() (scenarios []*rustBoardScenario) {
	boards := []*bbs.BoardSummary{
		rustBoard(10, "open", 0),
		rustBoard(11, "secret", ptttype.BRD_HIDE),
		rustBoard(12, "adult", ptttype.BRD_OVER18),
	}
	detail := &rustBoardScenario{Name: "GetBoardDetail", Boards: boards}
	for _, each := range []string{
		"open", "open?fields=", "open?fields=title", "open?fields=title,nuser", "open?fields=type,moderators,last_post_time,gid,update_time", "open?fields=title,title", "open?fields=unknown",
		"open?fields=title,", "open?fields=,", "open?fields=$a", "open?fields=a.b,a", "open?fields=bid", "open?fields=bid,brdname,flag", "open?fields=title&fields=nuser", "open?fields=%E4%B8%AD",
		"secret", "adult", "missing", "10_open", "OPEN",
	} {
		detail.Steps = append(detail.Steps, rustGet("GetBoardDetail", "/board/"+each, "reader"))
	}
	for _, user := range []string{"SYSOP", "child", ""} {
		for _, brdname := range []string{"open", "secret", "adult"} {
			detail.Steps = append(detail.Steps, rustGet("GetBoardDetail", "/board/"+brdname, user))
		}
	}

	summary := &rustBoardScenario{Name: "GetBoardSummary", Boards: boards}
	get := func(brdname string, user string, answers ...rustAnswer) {
		summary.Steps = append(summary.Steps, rustGet("GetBoardSummary", "/board/"+brdname+"/summary", user, answers...))
	}
	body := func(change func(board *bbs.BoardSummary)) rustAnswer {
		text, _ := json.Marshal(rustBoardWith(rustBoard(10, "open", 0), change))
		return rustAnswer{200, string(text)}
	}
	open := body(func(*bbs.BoardSummary) {})
	get("open", "reader", open)
	get("open", "reader", body(func(board *bbs.BoardSummary) { board.Read, board.NUser = true, 77 }))
	get("open", "reader", open)
	get("open", "SYSOP", open)
	get("open", "", open)
	get("open", "reader", body(func(board *bbs.BoardSummary) { board.Reason = 1 }))
	get("open", "reader", body(func(board *bbs.BoardSummary) { board.BBoardID = "99_other" }))
	get("open", "reader", rustAnswer{403, rustForbidden})
	get("open", "reader", rustAnswer{200, "null"})
	get("secret", "reader")
	get("adult", "child")
	get("adult", "")
	get("missing", "reader")
	summary.Steps = append(summary.Steps, rustGet("GetBoardDetail", "/board/open", "reader"))
	return []*rustBoardScenario{detail, summary}
}

// rustReadBoard lets go-pttbbs tell that the user has read the board.
func rustReadBoard(board *bbs.BoardSummary, user string) *rustBoardStep {
	board.Read = true
	return rustGet("LoadGeneralBoards", "/boards", user, rustOK(rustBoardsBody("", board), rustNoFav)...)
}

func rustReadPopularBoards() *rustBoardScenario {
	scenario := &rustBoardScenario{
		Name:      "LoadPopularBoards with posts",
		HotBoards: []rustHotBoard{{10, "open", 5}, {13, "unread", 5}, {14, "empty", 0}},
	}
	scenario.Steps = append(
		scenario.Steps,
		rustReadBoard(rustBoard(10, "open", 0), "reader"),
		rustReadBoard(rustBoard(14, "empty", 0), "reader"),
	)
	for _, user := range []string{"reader", "child"} {
		scenario.Steps = append(scenario.Steps, rustGet("LoadPopularBoards", "/boards/popular", user, rustOK(rustNoFav)...))
	}
	return scenario
}

func rustPopularBoards() *rustBoardScenario {
	fav, _ := os.ReadFile("testcase/home1/t/testUser2/.fav")
	scenario := &rustBoardScenario{Name: "LoadPopularBoards"}
	for _, answers := range [][]rustAnswer{
		rustOK(rustNoFav),
		rustOK(rustFavBody(1234567890, fav)),
		{{403, rustForbidden}},
	} {
		scenario.Steps = append(scenario.Steps, rustGet("LoadPopularBoards", "/boards/popular", "reader", answers...))
	}
	scenario.Steps = append(scenario.Steps, rustGet("LoadPopularBoards", "/boards/popular?limit=x", "", rustOK(rustNoFav)...))
	return scenario
}

func rustCreateBoard() *rustBoardScenario {
	scenario := &rustBoardScenario{Name: "CreateBoard"}
	post := func(target string, user string, body string, answers ...rustAnswer) {
		scenario.Steps = append(scenario.Steps, rustPost("CreateBoard", target, user, body, answers...))
	}
	text, _ := json.Marshal(rustBoardWith(rustBoard(20, "newboard", ptttype.BRD_GROUPBOARD), func(board *bbs.BoardSummary) { board.Gid = 2 }))
	created := rustAnswer{200, string(text)}
	const params = `{"brdname":"newboard","class":"測試","title":"標題&","bms":["a","b"],"brdattr":32,"level":1,"chess_country":2,"is_group":true}`
	for _, user := range []string{"", "child", "reader"} {
		post("/class/2/board", user, params)
	}
	scenario.Steps = append(scenario.Steps, rustGet("GetBoardDetail", "/board/newboard", "SYSOP"))
	post("/class/2/board", "creator", params, created)
	post("/class/2/board", "SYSOP", params, created)
	scenario.Steps = append(scenario.Steps, rustGet("GetBoardDetail", "/board/newboard", "SYSOP"))
	post("/class/2/board", "creator", `{"brdname":"x"}`, created)
	post("/class/2/board", "creator", `{}`, created)
	post("/class/-1/board", "creator", `{}`, created)
	for _, body := range []string{"", "x", "[]", `{"brdname":1}`, `{"bms":"a"}`, `{"level":-1}`, `{"brdattr":4294967296}`, `{"chess_country":256}`} {
		post("/class/2/board", "creator", body)
	}
	post("/class/0/board", "creator", params)
	post("/class/x/board", "creator", params)
	post("/class/2/board", "creator", params, rustAnswer{403, rustForbidden})
	post("/class/2/board", "creator", params, rustAnswer{500, `{"Msg":"internal"}`})
	post("/class/2/board", "creator", params, rustAnswer{200, "null"})
	refused, _ := json.Marshal(rustBoardWith(rustBoard(20, "newboard", 0), func(board *bbs.BoardSummary) { board.Reason = 1 }))
	post("/class/2/board", "creator", params, rustAnswer{200, string(refused)})
	return scenario
}

func rustFavorites() *rustBoardScenario {
	fav, _ := os.ReadFile("testcase/home1/t/testUser2/.fav")
	scenario := &rustBoardScenario{
		Name: "Favorites",
		Boards: []*bbs.BoardSummary{
			rustBoardWith(rustBoard(9, "nine", 0), func(board *bbs.BoardSummary) { board.Read = true }),
			rustBoard(8, "eight", 0),
			rustBoard(10, "open", 0),
			rustBoard(11, "secret", ptttype.BRD_HIDE),
			rustBoard(12, "gone", 0),
		},
		Hidden: []ptttype.Bid{8, 12},
	}
	load := func(path string, user string, answers ...rustAnswer) {
		scenario.Steps = append(scenario.Steps, rustGet("LoadFavoriteBoards", path, user, answers...))
	}
	change := func(wrapper string, userID string, user string, body string, answers ...rustAnswer) {
		names := map[string]string{"AddFavoriteBoard": "addboard", "AddFavoriteFolder": "addfolder", "AddFavoriteLine": "addline", "DeleteFavorite": "delete"}
		scenario.Steps = append(scenario.Steps, rustPost(wrapper, "/user/"+userID+"/favorites/"+names[wrapper], user, body, answers...))
	}
	const path = "/user/reader/favorites"
	const boards = `{"data":[{boards}]}`
	newFav := rustFavBody(1234567890, fav)
	wrappers := []string{"AddFavoriteBoard", "AddFavoriteFolder", "AddFavoriteLine", "DeleteFavorite"}

	// 1. Only the user sees and changes the favorites.
	for _, user := range []string{"", "child", "SYSOP"} {
		load(path, user)
		for _, wrapper := range wrappers {
			change(wrapper, "reader", user, `{"bid":"open","idx":"0"}`)
		}
	}
	load("/user/READER/favorites", "reader")
	for _, wrapper := range wrappers {
		change(wrapper, "READER", "reader", `{"bid":"open","idx":"0"}`)
	}
	load("/user/guest/favorites", "", rustOK(rustNoFav, boards)...)

	// 2. The list.
	load(path, "reader", rustOK(rustNoFav, boards)...)
	load(path, "reader", rustOK(newFav, boards)...)
	load(path, "reader", rustOK(newFav, boards)...)
	for _, query := range []string{
		"limit=2", "limit=2&start_idx=2", "limit=2&start_idx=4", "limit=2&start_idx=4&asc=false", "limit=6", "limit=5", "limit=1&start_idx=9", "limit=1&start_idx=-1", "asc=false", "limit=2&asc=false&start_idx=1",
		"level_idx=:1", "level_idx=:4", "level_idx=:9", "level_idx=x",
	} {
		load(path+"?"+query, "reader", rustOK(newFav, boards)...)
	}
	for _, limit := range rustInvalidLimits {
		load(path+"?limit="+limit, "reader")
		load(path+"?limit="+limit, "SYSOP")
	}
	load(path+"?start_idx=x", "reader")
	load(path, "reader", rustAnswer{403, rustForbidden})
	load(path, "reader", rustAnswer{500, `{"Msg":"internal"}`})
	load(path, "reader", rustAnswer{200, newFav}, rustAnswer{403, rustForbidden})
	load(path, "reader", rustOK(`{"mtime":1234567891,"content":"AA=="}`)...)
	load(path, "reader", rustOK(newFav, `{"data":null}`)...)

	// 3. The changes. Each writes the favorites that it has read.
	mtime := 1234567899
	written := func(isBoard bool) []rustAnswer {
		mtime++
		answers := rustOK(newFav, `{"mtime":1}`, fmt.Sprintf(`{"mtime":%d,"content":"{written}"}`, mtime))
		if isBoard {
			answers = append(answers, rustAnswer{200, boards})
		}
		return answers
	}
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"open"}`, written(true)...)
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"open"}`, written(true)...)
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"nine","level_idx":":1"}`, written(true)...)
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"gone"}`, written(true)...)
	change("AddFavoriteFolder", "reader", "reader", `{"title":"我的 <a>"}`, written(false)...)
	change("AddFavoriteFolder", "reader", "reader", `{"title":"","level_idx":":1"}`, written(false)...)
	change("AddFavoriteLine", "reader", "reader", `{}`, written(false)...)
	change("AddFavoriteLine", "reader", "reader", `{"level_idx":":1"}`, written(false)...)
	load(path, "reader", rustOK(newFav, boards)...)
	load(path+"?level_idx=:1", "reader", rustOK(newFav, boards)...)
	change("DeleteFavorite", "reader", "reader", `{"idx":"0"}`, written(false)...)
	change("DeleteFavorite", "reader", "reader", `{"idx":"1","level_idx":":0"}`, written(false)...)
	load(path, "reader", rustOK(newFav, boards)...)
	load(path+"?level_idx=:0", "reader", rustOK(newFav, boards)...)

	// 4. The user has read a board that go-pttbbs calls unread.
	scenario.Steps = append(scenario.Steps, rustReadBoard(rustBoard(10, "open", 0), "reader"))
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"open"}`, written(true)...)
	load(path, "reader", rustOK(fmt.Sprintf(`{"mtime":%d,"content":"{written}"}`, mtime+1), boards)...)

	// 5. The changes that fail.
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"secret"}`)
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"missing"}`)
	change("AddFavoriteBoard", "reader", "reader", `{}`)
	for _, idx := range []string{"", "x", "-1", "99"} {
		change("DeleteFavorite", "reader", "reader", `{"idx":"`+idx+`"}`, rustOK(newFav)...)
	}
	for _, wrapper := range wrappers {
		for _, levelIdx := range []string{":9", ":x", ":0:9"} {
			change(wrapper, "reader", "reader", `{"bid":"open","idx":"0","level_idx":"`+levelIdx+`"}`, rustOK(newFav)...)
		}
		const body = `{"bid":"open","idx":"0"}`
		change(wrapper, "reader", "reader", "x")
		change(wrapper, "reader", "reader", body, rustAnswer{403, rustForbidden})
		change(wrapper, "reader", "reader", body, rustAnswer{200, newFav}, rustAnswer{403, rustForbidden})
		change(wrapper, "reader", "reader", body, rustAnswer{200, newFav}, rustAnswer{200, "null"}, rustAnswer{403, rustForbidden})
	}
	// go-pttbbs has not kept what was written.
	change("AddFavoriteLine", "reader", "reader", `{}`, rustOK(newFav, `{"mtime":1}`, newFav)...)
	change("AddFavoriteBoard", "reader", "reader", `{"bid":"missing"}`)
	load(path, "reader", rustOK(newFav, boards)...)
	return scenario
}

func rustAllGuestBoards() (scenarios []*rustBoardScenario) {
	webBoards := []rustWebBoard{
		{"Popular", 100, true, false},
		{"Quiet", 5000, false, false},
		{"Busy", 4000, true, false},
		{"White", 1, false, false},
		{"Black", 3000, true, false},
		{"Both", 2, true, false},
		{"NotBlack", 3, true, false},
		{"NotBlackQuiet", 4, false, false},
		{"Adult", 9, true, true},
		{"WhiteAdult", 8, false, true},
	}
	whiteList := map[string]int{"White": 5, "Both": 5, "WhiteAdult": 5}
	blackList := map[string]bool{"Black": true, "Both": true, "NotBlack": false, "NotBlackQuiet": false}
	for _, each := range []struct {
		name      string
		whiteList map[string]int
		blackList map[string]bool
	}{{"without lists", nil, nil}, {"with lists", whiteList, blackList}} {
		scenario := &rustBoardScenario{Name: "all guest " + each.name, AllGuest: true, WhiteList: each.whiteList, BlackList: each.blackList, WebBoards: webBoards}
		scenario.Steps = append(scenario.Steps, rustGet("LoadPopularBoardsAllGuest", "/boards/popular", ""))
		for _, board := range append([]rustWebBoard{{Name: "Missing"}}, webBoards...) {
			scenario.Steps = append(
				scenario.Steps,
				rustGet("GetBoardDetailAllGuest", "/board/"+board.Name, ""),
				rustGet("GetBoardSummaryAllGuest", "/board/"+board.Name+"/summary", ""),
				rustWithOver18(rustGet("GetBoardDetailAllGuest", "/board/"+board.Name, "")),
				rustWithOver18(rustGet("GetBoardSummaryAllGuest", "/board/"+board.Name+"/summary", "")),
			)
		}
		scenario.Steps = append(scenario.Steps, rustGet("GetBoardDetailAllGuest", "/board/Busy?fields=title,nuser", ""))
		scenarios = append(scenarios, scenario)
	}
	empty := &rustBoardScenario{Name: "all guest without boards", AllGuest: true}
	empty.Steps = append(empty.Steps, rustGet("LoadPopularBoardsAllGuest", "/boards/popular", ""))
	return append(scenarios, empty)
}

// rustPTTBBS is go-pttbbs with the answers of a step.
type rustPTTBBS struct {
	scenario *rustBoardScenario
	step     *rustBoardStep
	answers  []rustAnswer
	token    string
	written  string
}

func (p *rustPTTBBS) boardsByBids(content []byte) string {
	params := struct {
		Bids []ptttype.Bid `json:"bids"`
	}{}
	_ = json.Unmarshal(content, &params)
	boards := []string{}
	for _, bid := range params.Bids {
		for _, board := range p.scenario.Boards {
			if board.Bid != bid {
				continue
			}
			shown := *board
			if slices.Contains(p.scenario.Hidden, bid) {
				shown.Reason = 1
			}
			text, _ := json.Marshal(&shown)
			boards = append(boards, string(text))
		}
	}
	return strings.Join(boards, ",")
}

func (p *rustPTTBBS) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	content, _ := io.ReadAll(r.Body)
	authorization := r.Header.Get("Authorization")
	if p.token != "" {
		authorization = strings.ReplaceAll(authorization, p.token, "{token}")
	}
	p.step.Requests = append(p.step.Requests, strings.Join([]string{r.Method, r.RequestURI, string(content), authorization, r.Header.Get("X-Forwarded-For")}, " "))
	if strings.HasSuffix(r.URL.Path, "/favorites/post") {
		params := struct {
			Content string `json:"content"`
		}{}
		_ = json.Unmarshal(content, &params)
		p.written = params.Content
	}
	if len(p.answers) == 0 {
		w.WriteHeader(599)
		return
	}
	answer := p.answers[0]
	p.answers = p.answers[1:]
	body := strings.ReplaceAll(answer.Body, "{boards}", p.boardsByBids(content))
	w.WriteHeader(answer.Status)
	_, _ = w.Write([]byte(strings.ReplaceAll(body, "{written}", p.written)))
}

func rustSeedBoards(t *testing.T, scenario *rustBoardScenario) {
	require.NoError(t, schema.RustEmptyDatabases())
	for _, user := range rustBoardUsers {
		require.NoError(t, schema.UpdateUserDetail(user))
	}
	require.NoError(t, schema.UpdateClient(schema.NewClient(types.WEB_CLIENT_ID, types.CLIENT_TYPE_APP, nil, "localhost")))

	types.IS_ALL_GUEST, pttbbstypes.IS_ALL_GUEST = scenario.AllGuest, scenario.AllGuest
	BRDNAME_WHITE_LIST_MAP.Store(&scenario.WhiteList)
	BRDNAME_BLACK_LIST_MAP.Store(&scenario.BlackList)
	_, err := DeserializeBoardsAndUpdateDB(scenario.Boards, 1234567890000000000)
	require.NoError(t, err)
	for _, each := range scenario.WebBoards {
		board, err := schema.NewBoardSummaryFromPttWeb(each.Name, "標題"+each.Name, "◎", "嘰哩", each.NUser, 0, 0, each.IsOver18, 1234567890000000000, 1234567890000000000)
		require.NoError(t, err)
		board.IsPopular = each.IsPopular
		require.NoError(t, schema.UpdateBoardSummaries([]*schema.BoardSummary{board}, 1234567890000000000))
	}
}

// TestRustBoards writes the answers of the handlers of boards and favorites, and what they ask
// go-pttbbs for.
func TestRustBoards(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)
	boardd.SetIsTest()
	defer boardd.UnsetIsTest()

	_, err := oidcop.NewProvider()
	require.NoError(t, err)
	backend := &rustPTTBBS{}
	server := httptest.NewServer(backend)
	defer server.Close()
	origPrefix := types.GO_PTTBBS_PREFIX
	types.GO_PTTBBS_PREFIX = server.URL + "/v1"
	defer func() {
		types.GO_PTTBBS_PREFIX = origPrefix
		types.IS_ALL_GUEST, pttbbstypes.IS_ALL_GUEST = false, false
		BRDNAME_WHITE_LIST_MAP.Store(nil)
		BRDNAME_BLACK_LIST_MAP.Store(nil)
	}()

	scenarios := append(rustGeneralBoards(), rustClassBoards())
	scenarios = append(scenarios, rustOneBoard()...)
	scenarios = append(scenarios, rustPopularBoards(), rustReadPopularBoards(), rustCreateBoard(), rustFavorites())
	scenarios = append(scenarios, rustAllGuestBoards()...)
	for _, scenario := range scenarios {
		rustSeedBoards(t, scenario)
		backend.scenario = scenario
		boardd.Cli = boardd.NewBoardServiceClient(boardd.NewMockClientConn())
		if len(scenario.HotBoards) > 0 {
			boardd.Cli = boardd.NewBoardServiceClient(&rustBoardd{hotBoards: scenario.HotBoards})
		}
		for _, step := range scenario.Steps {
			step.Requests = []string{}
			backend.step, backend.answers, backend.token = step, step.Answers, ""
			rustServeBoard(t, step, backend)
			step.Answers = step.Answers[:len(step.Answers)-len(backend.answers)]
		}
	}
	writeRustJSON(t, "boards.json", scenarios)
}

func rustServeBoard(t *testing.T, step *rustBoardStep, backend *rustPTTBBS) {
	route, ok := rustBoardRoutes[step.Wrapper]
	require.True(t, ok, step.Wrapper)
	request := httptest.NewRequest(route.method, step.Target, strings.NewReader(step.Body))
	if step.Over18 {
		request.Header.Add("Cookie", types.IS_OVER_18_NAME+"="+types.IS_OVER_18_VALUE)
	}
	if step.User != "" {
		token, _, _, err := genAccessAndRefreshTokens(t.Context(), step.User, types.WEB_CLIENT_ID, "")
		require.NoError(t, err)
		backend.token = token
		request.Header.Add("Cookie", types.ACCESS_TOKEN_NAME+"="+token+"; "+types.CSRF_TOKEN+"="+rustCSRFToken)
		request.Header.Set("X-CSRFToken", rustCSRFToken)
	}
	router := gin.New()
	router.Handle(route.method, route.route, route.wrapper)
	recorder := httptest.NewRecorder()
	defer func() {
		if recover() != nil {
			step.Status, step.ResponseBody = 0, ""
		}
	}()
	router.ServeHTTP(recorder, request)
	step.Status, step.ResponseBody = recorder.Code, recorder.Body.String()
}
