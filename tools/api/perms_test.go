package api

import (
	"math/rand"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// rustPermCase is one random user on one random board. Every time in it is an offset from now.
// `Expected` has the results of the functions in the order of rustPermResults.
type rustPermCase struct {
	UserID    bbs.UUserID            `bson:"user_id"`
	BoardID   bbs.BBoardID           `bson:"board_id"`
	User      schema.UserPermInfo    `bson:"user"`
	Board     schema.BoardPermInfo   `bson:"board"`
	UserBoard *schema.UserBoard      `bson:"user_board"`
	Readable  uint8                  `bson:"readable"`
	Article   schema.ArticlePermInfo `bson:"article"`
	Expected  []string               `bson:"expected"`
	// Posttime is what is stored afterwards.
	Posttime int `bson:"posttime"`
}

// rustPermCall calls every function that reads the databases, for a user on a board.
type rustPermCall struct {
	UserID   bbs.UUserID  `bson:"user_id"`
	IsOver18 bool         `bson:"over18"`
	BoardID  bbs.BBoardID `bson:"board_id"`
	Expected []string     `bson:"expected"`
}

func rustNow() types.NanoTS {
	// The texts have seconds, which must not change until the check.
	return types.NowNanoTS() + types.NanoTS(900*time.Millisecond)
}

func rustErrText(err error) string {
	if err == nil {
		return "ok"
	}
	return err.Error()
}

func rustReadable(bits uint8) *UserBoardPermReadable {
	return &UserBoardPermReadable{IsSYSOP: bits&1 != 0, IsPolice: bits&2 != 0, IsBM: bits&4 != 0, IsBoardFriend: bits&8 != 0}
}

func rustReadableText(readable *UserBoardPermReadable, err error) string {
	if err != nil {
		return err.Error()
	}
	text := "ok"
	for _, each := range []struct {
		isSet bool
		name  string
	}{{readable.IsSYSOP, "sysop"}, {readable.IsPolice, "police"}, {readable.IsBM, "bm"}, {readable.IsBoardFriend, "friend"}} {
		if each.isSet {
			text += " " + each.name
		}
	}
	return text
}

func rustMapText(articlePermMap map[bbs.ArticleID]error, err error) string {
	if err != nil {
		return err.Error()
	}
	texts := []string{}
	for articleID, each := range articlePermMap {
		texts = append(texts, string(articleID)+"="+rustErrText(each))
	}
	slices.Sort(texts)
	return "ok " + strings.Join(texts, ", ")
}

var (
	rustBoards = []*schema.BoardPermInfo{
		{BBoardID: "1_class", Brdname: "class", BMs: []bbs.UUserID{"grandparent"}},
		{BBoardID: "2_group", Brdname: "group", BMs: []bbs.UUserID{"other", "parent"}, ParentID: "1_class"},
		{BBoardID: "3_orphan", Brdname: "orphan", ParentID: "missing"},
		{BBoardID: "10_plain", Brdname: "plain", BMs: []bbs.UUserID{"bm"}, ParentID: "2_group"},
		{BBoardID: "11_hidden", Brdname: "hidden", BrdAttr: ptttype.BRD_HIDE, BMs: []bbs.UUserID{"bm"}, ParentID: "3_orphan"},
		{BBoardID: "12_adult", Brdname: "adult", IsOver18: true, ParentID: "1_class"},
		{BBoardID: "13_level", Brdname: "level", Level: ptttype.PERM_BM | ptttype.PERM_LOGINOK},
		{BBoardID: "14_restricted", Brdname: "restricted", BrdAttr: ptttype.BRD_RESTRICTEDPOST | ptttype.BRD_COOLDOWN},
		{BBoardID: "ALLPOST", Brdname: "ALLPOST"},
		{BBoardID: "SYSOP", Brdname: "SYSOP", Level: ptttype.PERM_VIOLATELAW, BrdAttr: ptttype.BRD_POSTMASK},
	}

	rustUsers = []*schema.UserPermInfo{
		{UserID: "sysop", Userlevel: ptttype.PERM_SYSOP},
		{UserID: "police", Userlevel: ptttype.PERM_POLICE | ptttype.PERM_POST, Over18: true},
		{UserID: "policeman", Userlevel: ptttype.PERM_POLICE_MAN | ptttype.PERM_LOGINOK | ptttype.PERM_POST, Over18: true},
		{UserID: "creator", Userlevel: ptttype.PERM_BOARD | ptttype.PERM_POST, Over18: true},
		{UserID: "adult", Userlevel: ptttype.PERM_POST | ptttype.PERM_LOGINOK, Over18: true, Posttime: 2},
		{UserID: "child", Userlevel: ptttype.PERM_POST},
		{UserID: "silent", Userlevel: ptttype.PERM_LOGINOK, Over18: true},
		{UserID: "violator", Userlevel: ptttype.PERM_POST | ptttype.PERM_VIOLATELAW, Over18: true},
		{UserID: "bm", Userlevel: ptttype.PERM_POST},
		{UserID: "parent", Userlevel: ptttype.PERM_POST},
		{UserID: "grandparent", Userlevel: ptttype.PERM_POST, Over18: true},
		{UserID: "friend", Userlevel: ptttype.PERM_POST, Over18: true},
		{UserID: "blocked", Userlevel: ptttype.PERM_POST, Over18: true},
		{UserID: "reported", Userlevel: ptttype.PERM_POST, Over18: true},
	}

	rustArticles = []*schema.ArticlePermInfo{
		{ArticleID: "by adult", Owner: "adult"},
		{ArticleID: "by bm", Owner: "bm"},
		{ArticleID: "deleted", Owner: "adult", IsDeleted: true},
		{ArticleID: "by guest", Owner: "guest"},
	}
)

func rustUserBoards(boardID bbs.BBoardID) []*schema.UserBoard {
	return []*schema.UserBoard{
		{UserID: "friend", BBoardID: boardID, BoardFriend: true},
		{UserID: "blocked", BBoardID: boardID, BoardBlocked: true, BoardFriend: true},
		{UserID: "reported", BBoardID: boardID, BoardReported: true, BoardFriend: true},
	}
}

func rustPick[T any](random *rand.Rand, values ...T) T {
	return values[random.Intn(len(values))]
}

func rustBits[T ~uint32](random *rand.Rand, chance int, values ...T) (bits T) {
	for _, value := range values {
		if random.Intn(chance) == 0 {
			bits |= value
		}
	}
	return bits
}

func rustRandomPermCase(random *rand.Rand) *rustPermCase {
	userID := rustPick[bbs.UUserID](random, "normal", "normal", "bm", "parent", "grandparent", "")
	board := schema.BoardPermInfo{
		Brdname:          rustPick(random, "name", "name", "name", "name", "ALLPOST", "Security", "ALLHIDPOST", "allpost"),
		BrdAttr:          rustBits(random, 5, ptttype.BRD_HIDE, ptttype.BRD_POSTMASK, ptttype.BRD_GUESTPOST, ptttype.BRD_RESTRICTEDPOST, ptttype.BRD_COOLDOWN, ptttype.BRD_NOCOUNT, ptttype.BRD_GROUPBOARD),
		BMs:              rustPick(random, nil, []bbs.UUserID{}, []bbs.UUserID{"bm"}, []bbs.UUserID{"x", "bm"}),
		Level:            rustBits(random, 6, ptttype.PERM_BM, ptttype.PERM_VIOLATELAW, ptttype.PERM_LOGINOK, ptttype.PERM_POST),
		ParentID:         rustPick[bbs.BBoardID](random, "", "", "1_class", "2_group", "3_orphan", "missing"),
		PostLimitLogins:  rustPick(random, 0, 0, 1, 10, 255),
		PostLimitBadpost: rustPick(random, 0, 0, 1, 200, 255),
		IsOver18:         random.Intn(3) == 0,
		NUser:            rustPick(random, 0, 999, 1000, 1999, 2000, 3999, 4000, 9999, -1),
	}
	var userBoard *schema.UserBoard
	if random.Intn(8) != 0 {
		userBoard = &schema.UserBoard{
			BoardFriend:             random.Intn(2) == 0,
			BoardBlocked:            random.Intn(8) == 0,
			BoardReported:           random.Intn(8) == 0,
			BoardBucketExpireNanoTS: rustPick[types.NanoTS](random, -1, -1, -1, 1, 3600) * types.NanoTS(time.Second),
		}
	}
	each := &rustPermCase{
		UserID:  userID,
		BoardID: rustPick[bbs.BBoardID](random, "10_name", "10_name", "10_name", "SYSOP", "1_SYSOP"),
		User: schema.UserPermInfo{
			Userlevel:      rustBits(random, 9, ptttype.PERM_SYSOP, ptttype.PERM_POLICE, ptttype.PERM_POLICE_MAN, ptttype.PERM_BOARD, ptttype.PERM_VIOLATELAW, ptttype.PERM_BM) | rustBits(random, 2, ptttype.PERM_LOGINOK) | ptttype.PERM_POST*rustPick(random, ptttype.PERM(1), 1, 1, 0),
			Over18:         random.Intn(2) == 0,
			Numlogindays:   rustPick(random, 0, 9, 10, 99, 100, 2559, 9999),
			BadPost:        rustPick(random, 0, 0, 1, 54, 55, 56, 254, 255),
			CooldownNanoTS: rustPick[types.NanoTS](random, -3600, -1, 5, 65, 600, 86400) * types.NanoTS(time.Second),
			Posttime:       rustPick(random, 0, 1, 2, 3, 9, 10, 11, types.POSTTIME_REJECT),
		},
		Board:     board,
		UserBoard: userBoard,
		Readable:  uint8(random.Intn(16)) & rustPick[uint8](random, 0, 0, 0, 15),
		Article:   schema.ArticlePermInfo{Owner: rustPick[bbs.UUserID](random, "normal", "bm", "other", ""), IsDeleted: random.Intn(4) == 0},
	}
	if random.Intn(3) == 0 {
		// Few of the others get to the last checks.
		each.BoardID, each.Readable = "10_name", 0
		each.User.Userlevel = ptttype.PERM_POST
		each.User.CooldownNanoTS = rustPick[types.NanoTS](random, -1, 5, 65, 600, 86400) * types.NanoTS(time.Second)
		each.Board.Brdname, each.Board.Level = "name", 0
		each.Board.BrdAttr = rustBits(random, 8, ptttype.BRD_COOLDOWN)
		each.Board.PostLimitLogins, each.Board.PostLimitBadpost = rustPick(random, 0, 0, 0, 1), rustPick(random, 0, 0, 0, 200)
		each.UserBoard = &schema.UserBoard{BoardFriend: true, BoardBucketExpireNanoTS: -types.NanoTS(time.Hour)}
	}
	return each
}

func rustPermResults(each *rustPermCase) []string {
	user, board, userBoard, now := each.User, each.Board, each.UserBoard, rustNow()
	user.CooldownNanoTS += now
	if userBoard != nil {
		copied := *userBoard
		copied.BoardBucketExpireNanoTS += now
		userBoard = &copied
	}
	readable, err := checkUserBoardPermReadableCore(each.UserID, each.BoardID, &user, &board, userBoard)
	results := []string{
		rustErrText(checkUserBoardPermCreatableCore(&user)),
		rustReadableText(readable, err),
		rustErrText(checkUserArticlePermEditableCore(each.UserID, each.BoardID, "", &each.Article)),
		rustErrText(checkUserArticlePermDeletableCore(each.UserID, each.BoardID, "", &each.Article, rustReadable(each.Readable))),
	}
	if userBoard == nil {
		return results
	}
	return append(results, rustErrText(checkUserBoardPermPostableCore(each.UserID, each.BoardID, &user, &board, userBoard, rustReadable(each.Readable))))
}

func rustPermCallResults(user *UserInfo, boardID bbs.BBoardID) []string {
	articleIDs := []bbs.ArticleID{"missing"}
	for _, each := range rustArticles {
		articleIDs = append(articleIDs, each.ArticleID)
	}
	readable, err := CheckUserBoardPermReadable(user, boardID, nil)
	results := []string{
		rustErrText(CheckUserBoardPermCreatable(user, nil)),
		rustReadableText(readable, err),
		rustErrText(CheckUserBoardPermPostable(user, boardID, nil)),
		rustErrText(CheckUserBoardPermEditable(user, boardID, nil)),
		rustMapText(CheckUserArticlesPermEditable(user, boardID, nil, nil, nil)),
		rustMapText(CheckUserArticlesPermDeletable(user, boardID, articleIDs[:1], nil, nil)),
	}
	for _, articleID := range articleIDs {
		results = append(results,
			rustErrText(CheckUserArticlePermReadable(user, boardID, articleID, true, nil)),
			rustErrText(CheckUserArticlePermReadable(user, boardID, articleID, false, nil)),
			rustErrText(CheckUserArticlePermEditable(user, boardID, articleID, true, nil)),
			rustErrText(CheckUserArticlePermEditable(user, boardID, articleID, false, nil)),
			rustErrText(CheckUserArticlePermDeletable(user, boardID, articleID, nil)),
		)
	}
	for _, readable := range []*UserBoardPermReadable{nil, {}, {IsBM: true}} {
		editable, deletable, err := CheckUserArticlesPermEditableDeletable(user, boardID, articleIDs, readable, nil)
		results = append(results,
			rustMapText(CheckUserArticlesPermEditable(user, boardID, articleIDs, readable, nil)),
			rustMapText(CheckUserArticlesPermDeletable(user, boardID, articleIDs, readable, nil)),
			rustMapText(editable, err),
			rustMapText(deletable, err),
		)
	}
	return results
}

// TestRustPerms writes the decisions of every function about permissions.
func TestRustPerms(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	for _, board := range rustBoards {
		_, err := schema.Board_c.Update(bson.M{"bid": board.BBoardID}, board)
		require.NoError(t, err)
	}
	const normalPosttime = 7
	random := rand.New(rand.NewSource(1))
	cases := []*rustPermCase{}
	for range 1000 {
		each := rustRandomPermCase(random)
		require.NoError(t, rustSetPosttime(each.UserID, normalPosttime))
		each.Expected = rustPermResults(each)
		stored, err := schema.GetUserPermInfo(each.UserID)
		require.NoError(t, err)
		each.Posttime = stored.Posttime
		cases = append(cases, each)
	}

	require.NoError(t, schema.RustEmptyDatabases())
	userBoards := []*schema.UserBoard{}
	articles := []*schema.ArticlePermInfo{}
	for _, board := range rustBoards {
		_, err := schema.Board_c.Update(bson.M{"bid": board.BBoardID}, board)
		require.NoError(t, err)
		userBoards = append(userBoards, rustUserBoards(board.BBoardID)...)
		for _, each := range rustArticles {
			article := *each
			article.BBoardID = board.BBoardID
			articles = append(articles, &article)
		}
	}
	for _, each := range userBoards {
		_, err := schema.UserBoard_c.Update(bson.M{"user_id": each.UserID, "bid": each.BBoardID}, each)
		require.NoError(t, err)
	}
	for _, each := range articles {
		_, err := schema.Article_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID}, each)
		require.NoError(t, err)
	}
	userIDs := []bbs.UUserID{"guest", "nobody"}
	for _, each := range rustUsers {
		require.NoError(t, rustSetPosttime(each.UserID, 0))
		_, err := schema.User_c.Update(bson.M{"user_id": each.UserID}, each)
		require.NoError(t, err)
		userIDs = append(userIDs, each.UserID)
	}

	calls := []*rustPermCall{}
	for _, board := range append([]*schema.BoardPermInfo{{BBoardID: "missing"}}, rustBoards[2:]...) {
		for _, userID := range userIDs {
			for _, isOver18 := range []bool{true, false} {
				if !isOver18 && !board.IsOver18 {
					continue
				}
				user := &UserInfo{UserID: userID, IsOver18: isOver18}
				expected := rustPermCallResults(user, board.BBoardID)
				calls = append(calls, &rustPermCall{UserID: userID, IsOver18: isOver18, BoardID: board.BBoardID, Expected: expected})
			}
		}
	}

	raw, err := bson.Marshal(bson.M{"cases": cases, "calls": calls, "boards": rustBoards, "users": rustUsers, "user_boards": userBoards, "articles": articles})
	require.NoError(t, err)
	writeRustFile(t, "perms.bson", raw)
}

func rustSetPosttime(userID bbs.UUserID, posttime int) error {
	_, err := schema.User_c.Update(bson.M{"user_id": userID}, bson.M{"user_id": userID, "username": userID, "postitme": posttime})
	return err
}
