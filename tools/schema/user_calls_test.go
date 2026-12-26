package schema

import (
	"context"
	"math"
	"reflect"
	"runtime"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// rustRecorder makes calls and keeps their arguments, their results and what MongoDB executes. The
// Rust version makes the same calls and compares the rest.
type rustRecorder struct {
	t        *testing.T
	database *mongo.Database
	calls    bson.A
}

// call also records what MongoDB executes.
func (r *rustRecorder) call(function any, args ...any) {
	entry := r.run(function, args)
	executed := rustProfile(r.t, r.database)
	for i := range executed {
		executed[i] = withoutMapOrder(withoutCurrentTime(executed[i]).(bson.D))
	}
	r.calls = append(r.calls, append(entry, bson.E{Key: "executed", Value: executed}))
}

func (r *rustRecorder) callWithoutProfile(function any, args ...any) {
	r.calls = append(r.calls, r.run(function, args))
}

// stored records the documents of a collection.
func (r *rustRecorder) stored(collection string) {
	r.callWithoutProfile(r.rustStored, collection)
	rustProfile(r.t, r.database)
}

func (r *rustRecorder) run(function any, args []any) bson.D {
	value := reflect.ValueOf(function)
	name := strings.TrimSuffix(runtime.FuncForPC(value.Pointer()).Name(), "-fm")
	name = name[strings.LastIndex(name, ".")+1:]
	in, encoded := []reflect.Value{}, bson.A{}
	require.Len(r.t, args, value.Type().NumIn(), name)
	for i, arg := range args {
		converted := reflect.Zero(value.Type().In(i))
		if arg != nil {
			converted = reflect.ValueOf(arg).Convert(value.Type().In(i))
		}
		in = append(in, converted)
		encoded = append(encoded, converted.Interface())
	}
	// Some functions change their arguments.
	before := withSortedKeys(r.decoded(encoded))

	results, errorText := r.results(value, in)
	return bson.D{
		{Key: "name", Value: name},
		{Key: "args", Value: before},
		{Key: "error", Value: errorText},
		{Key: "results", Value: results},
	}
}

func (r *rustRecorder) results(function reflect.Value, in []reflect.Value) (results any, errorText string) {
	defer func() {
		if recover() != nil {
			results, errorText = nil, "panic"
		}
	}()
	encoded := bson.A{}
	for _, out := range function.Call(in) {
		if out.Type() != reflect.TypeFor[error]() {
			encoded = append(encoded, out.Interface())
		} else if err, ok := out.Interface().(error); ok {
			return nil, strings.ReplaceAll(err.Error(), r.database.Name(), "<database>")
		}
	}
	return r.decoded(encoded), ""
}

// decoded returns the values as they are stored.
func (r *rustRecorder) decoded(values bson.A) any {
	raw, err := bson.Marshal(bson.D{{Key: "values", Value: values}})
	require.NoError(r.t, err)
	document := bson.D{}
	require.NoError(r.t, bson.Unmarshal(raw, &document))
	return document[0].Value
}

func (r *rustRecorder) write(name string) {
	raw, err := bson.Marshal(bson.D{{Key: "calls", Value: r.calls}})
	require.NoError(r.t, err)
	writeRustBSON(r.t, name, raw)
}

func (r *rustRecorder) rustStore(collection string, document bson.D) error {
	_, err := r.database.Collection(collection).InsertOne(context.Background(), document)
	return err
}

func (r *rustRecorder) rustStored(collection string) ([]bson.D, error) {
	sort := bson.D{}
	for _, key := range []string{"bid", "aid", "user_id", "email", "dbuffer_idx", "fav_idx"} {
		sort = append(sort, bson.E{Key: key, Value: 1})
	}
	opts := options.Find().SetProjection(bson.M{"_id": 0}).SetSort(sort)
	cursor, err := r.database.Collection(collection).Find(context.Background(), bson.D{}, opts)
	if err != nil {
		return nil, err
	}
	found := []bson.D{}
	err = cursor.All(context.Background(), &found)
	for i := range found {
		found[i] = withoutCurrentTime(withSortedKeys(found[i])).(bson.D)
	}
	return found, err
}

// withoutCurrentTime replaces what a function reads from the clock.
func withoutCurrentTime(value any) any {
	switch value := value.(type) {
	case bson.D:
		for i := range value {
			value[i].Value = withoutCurrentTime(value[i].Value)
		}
	case bson.A:
		for i := range value {
			value[i] = withoutCurrentTime(value[i])
		}
	case int64:
		ago := time.Now().UnixNano() - value
		if 0 <= ago && ago < int64(time.Minute) {
			return "now"
		}
		if ago -= int64(10 * time.Minute); 0 <= ago && ago < int64(time.Minute) {
			return "10 minutes ago"
		}
	}
	return value
}

// withoutMapOrder sorts the fields that are set by an update that is a map in Go. These have two
// fields, and no struct has.
func withoutMapOrder(entry bson.D) bson.D {
	for _, option := range entry[2].Value.(bson.D) {
		update, ok := option.Value.(bson.D)
		if option.Key == "u" && ok && len(update[0].Value.(bson.D)) == 2 {
			withSortedKeys(update)
		}
	}
	return entry
}

func rustSetRawVisitCount(text string) error {
	return rdb.Set(context.Background(), REDIS_USER_VISIT_COUNT, text, 0).Err()
}

func rustIDEmailExpirations() (isSet types.NanoTS, isNotSet types.NanoTS) {
	return types.EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS, types.EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS
}

// writeRustUserCalls writes the calls that src/schema/go_user_calls_test.rs repeats. A call depends
// on what those before it have stored.
func writeRustUserCalls(t *testing.T, database *mongo.Database) {
	r := &rustRecorder{t: t, database: database}
	r.recordConversions()
	r.write("user_conversions.bson")

	emptyRustDatabases(t, database)
	client = nil
	connectRust(t) // for the indexes
	r.calls = nil
	rustProfile(t, database)
	r.recordBoards()
	r.recordBoardQueries()
	r.recordUsers()
	r.recordUserReads()
	r.recordEmails()
	r.recordIDEmails()
	r.recordFavorites()
	r.recordVisits()
	r.recordRandomUpdates()
	require.NoError(t, database.RunCommand(context.Background(), bson.D{{Key: "profile", Value: 0}}).Err())
	r.write("user_calls.bson")
}

func rustBoardSummaries(updateNanoTS types.NanoTS, boardIDs ...bbs.BBoardID) (summaries []*BoardSummary) {
	for _, boardID := range boardIDs {
		summaries = append(summaries, &BoardSummary{BBoardID: boardID, Brdname: string(boardID[2:]), UpdateNanoTS: updateNanoTS})
	}
	return summaries
}

func (r *rustRecorder) recordBoards() {
	for _, summaries := range [][]*BoardSummary{nil, {}} {
		r.call(UpdateBoardSummaries, summaries, 1)
	}
	r.call(UpdateBoardDetails, nil, 1)
	r.call(UpdateBoardSummaries, rustBoardSummaries(5, "1_a", "2_b"), 5)
	r.call(UpdateBoardSummaries, rustBoardSummaries(6, "1_a", "3_c"), 6)
	// The argument decides what is older, not the elements.
	r.call(UpdateBoardSummaries, rustBoardSummaries(9, "1_a"), 6)
	r.call(UpdateBoardSummaries, rustBoardSummaries(1, "1_a"), 7)
	r.stored("board")
	details := []*BoardDetail{{BBoardID: "1_a", Title: "detail", UpdateNanoTS: 8}, {BBoardID: "4_d", Title: "new", UpdateNanoTS: 8}}
	r.call(UpdateBoardDetails, details, 8)
	r.call(UpdateBoardDetails, []*BoardDetail{{BBoardID: "1_a", Title: "equal"}}, 8)
	r.call(UpdateBoardDetails, []*BoardDetail{{BBoardID: "5_e", Title: "first"}, {BBoardID: "5_e", Title: "second"}}, 1)
	r.call(r.rustStore, "board", bson.D{{Key: "bid", Value: "6_deleted"}, {Key: "deleted", Value: true}, {Key: "update_nano_ts", Value: 1}})
	r.call(r.rustStore, "board", bson.D{{Key: "bid", Value: "7_no_time"}})
	r.call(UpdateBoardSummaries, rustBoardSummaries(9, "6_deleted", "7_no_time", "8_new"), 9)
	r.call(UpdateBoardDetails, []*BoardDetail{{BBoardID: "6_deleted"}, {BBoardID: "7_no_time"}}, 9)
	r.stored("board")

	for _, boardID := range []bbs.BBoardID{"1_a", "6_deleted", "unknown", ""} {
		r.call(GetBoardSummary, boardID)
		r.call(GetBoardPermInfo, boardID)
		r.call(GetBoardLemmyInfo, boardID)
		r.call(GetBoardIsPopular, boardID)
		for _, fields := range []map[string]bool{nil, {}, {BOARD_TITLE_b: true, BOARD_UPDATE_NANO_TS_b: true}} {
			r.call(GetBoardDetail, boardID, fields)
		}
	}
}

func (r *rustRecorder) recordBoardQueries() {
	for i, name := range []string{"Alpha", "beta", "beta.x", "Gamma", "gone", "other"} {
		summary := &BoardSummary{
			BBoardID: bbs.BBoardID(name), Brdname: name, Gid: 20, Bid: ptttype.Bid(10 + i), NUser: i * 7 % 5, IsPopular: i%2 == 0,
			IdxByName: strings.ToLower(name), IdxByClass: string(rune('f'-i)) + "$" + name, UpdateNanoTS: 1,
		}
		if name == "gone" {
			summary.IsDeleted = true
		}
		if name == "other" {
			summary.Gid = 21
		}
		r.call(UpdateBoardSummaries, []*BoardSummary{summary}, 1)
	}

	for _, sortBy := range []ptttype.BSortBy{ptttype.BSORT_BY_NAME, ptttype.BSORT_BY_CLASS, 2, -1} {
		for _, startIdx := range []string{"", "beta", "d"} {
			for _, isAsc := range []bool{true, false} {
				for _, limit := range []int{-1, 0, 1, 2} {
					r.call(GetBoardBidsByClsID, 20, startIdx, isAsc, limit, sortBy)
				}
				r.call(GetBoardSummariesByClsID, 20, startIdx, isAsc, 2, sortBy)
			}
		}
	}
	r.call(GetBoardBidsByClsID, 0, "", true, 0, 0)
	r.call(GetBoardSummariesByClsID, 99, "", true, 0, 1)
	for _, start := range []string{"", "beta", "zzz", "$gte"} {
		for _, descending := range []bool{false, true} {
			for _, withDeleted := range []bool{false, true} {
				for _, limit := range []int{-2, 0, 1, 2} {
					r.call(GetBoardIDs, start, descending, limit, withDeleted)
				}
			}
		}
	}
	for _, name := range []string{"Alpha", "alpha", "gone", "", "^A"} {
		r.call(GetBoardID, name)
	}
	for _, bid := range []ptttype.Bid{0, 10, 14, 99, -1} {
		r.call(GetBoardIDByPttbid, bid)
	}
	r.call(GetPopularBoardSummaries)
	r.call(GetBoardIsPopular, "Alpha")
	r.call(ResetBoardIsPopular)
	r.call(ResetBoardIsPopular)
	r.call(GetPopularBoardSummaries)
	for _, gid := range []ptttype.Bid{0, 1, 10, 99} {
		r.call(NewBoardSummary, &bbs.BoardSummary{Gid: gid}, 5)
		r.call(NewBoardDetail, &bbs.BoardDetail{Gid: gid}, 5)
		r.call(rustNewBoardSummaryFromPBBoard, &rustPBBoard{Parent: uint32(gid)}, 5)
	}
	r.call(r.rustStore, "board", bson.D{{Key: "bid", Value: "root"}, {Key: "brdname", Value: "root"}, {Key: "pttbid", Value: 1}})
	r.call(NewBoardSummary, &bbs.BoardSummary{Gid: 1}, 5)
	r.call(NewBoardDetail, &bbs.BoardDetail{Gid: 1}, 5)
}

func (r *rustRecorder) recordUsers() {
	detail := func(userID bbs.UUserID, username string, updateNanoTS types.NanoTS) *UserDetail {
		return &UserDetail{UserID: userID, Username: username, Over18: updateNanoTS%2 == 0, UpdateNanoTS: updateNanoTS}
	}
	r.call(UpdateUserDetail, detail("a", "A", 5))
	for _, updateNanoTS := range []types.NanoTS{4, 5, 6} {
		r.call(UpdateUserDetail, detail("a", "A", updateNanoTS))
	}
	r.call(UpdateUserDetail, detail("b", "A", 9))
	r.call(UpdateUserDetail, detail("b", "B", 9))
	r.call(UpdateUserDetail, detail("b", "A", 10))
	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "gone"}, {Key: "username", Value: "gone"}, {Key: "deleted", Value: true}, {Key: "update_nano_ts", Value: 1}})
	r.call(UpdateUserDetail, detail("gone", "gone", 9))
	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "bare"}, {Key: "username", Value: "bare"}})
	r.call(UpdateUserDetail, detail("bare", "bare", 9))

	r.call(CreateUsername, "new", "New", 3)
	r.call(CreateUsername, "new", "Newer", 4)
	r.call(CreateUsername, "c", "New", 5)
	r.call(UpdateUserIsGovernmentID, "new", true, 7)
	r.call(UpdateUserIsGovernmentID, "new", false, 6)
	r.call(UpdateUserIsGovernmentID, "unknown", true, 6)
	r.call(SetUserIsGovernmentIDOver18, "new", 5)
	r.call(SetUserIsGovernmentIDOver18, "unknown", 5)
	r.stored("user")

	// There is a time to compare with only after the first one is stored by another way.
	r.call(UpdateUserPosttime, "a", 3)
	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "poster"}, {Key: "username", Value: "poster"}, {Key: "posttime_update_nano_ts", Value: 1}})
	r.call(UpdateUserPosttime, "poster", 3)
	r.call(UpdateUserPosttime, "poster", -4)
	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "future"}, {Key: "username", Value: "future"}, {Key: "posttime_update_nano_ts", Value: math.MaxInt64}})
	r.call(UpdateUserPosttime, "future", 3)
	r.call(UpdateUserPosttime, "unknown", 3)
	r.stored("user")

	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "locale"}, {Key: "username", Value: "locale"}, {Key: "locale", Value: "zh-TW"}})
	r.call(r.rustStore, "user", bson.D{{Key: "user_id", Value: "empty locale"}, {Key: "username", Value: "empty locale"}, {Key: "locale", Value: bson.D{}}})
	for _, userID := range []bbs.UUserID{"a", "bare", "gone", "new", "locale", "empty locale", "guest", "unknown", ""} {
		r.call(GetUserDetailByUserID, userID)
		r.call(GetUserInfoSummary, userID)
		r.call(GetUserNameInfo, userID)
		r.call(GetUserNewInfo, userID)
		r.call(GetUserPermInfo, userID)
		r.call(GetUserProfile, userID)
		r.call(GetUserUsernameByUserID, userID)
	}
	for _, username := range []string{"A", "a", "gone", "New", "unknown", "", "^A"} {
		r.call(GetUserDetailByUsername, username)
		r.call(GetUserUsernameByUsername, username)
		r.call(GetUserUsernameOver18ByUsername, username)
	}
}

func (r *rustRecorder) recordUserReads() {
	board := func(boardID bbs.BBoardID, updateNanoTS types.NanoTS) *UserReadBoard {
		return &UserReadBoard{UserID: "a", BBoardID: boardID, ReadUpdateNanoTS: updateNanoTS}
	}
	for _, updateNanoTS := range []types.NanoTS{5, 4, 5, 6} {
		r.call(UpdateUserReadBoard, board("1_a", updateNanoTS))
	}
	for _, boards := range [][]*UserReadBoard{nil, {}, {board("2_b", 1), board("3_c", 2)}, {board("1_a", 1), board("4_d", 2)}, {board("1_a", 9), board("2_b", 9)}} {
		r.call(UpdateUserReadBoards, boards, 6)
	}
	r.call(UpdateUserReadBoards, []*UserReadBoard{board("1_a", 1), board("5_e", 7), board("5_e", 8)}, 7)
	r.call(r.rustStore, "user_read_board", bson.D{{Key: "user_id", Value: "a"}, {Key: "bid", Value: "blocked"}, {Key: "board_blocked", Value: true}})
	r.call(UpdateUserReadBoard, board("blocked", 9))
	r.stored("user_read_board")
	for _, boardIDs := range [][]bbs.BBoardID{nil, {}, {"1_a"}, {"5_e", "1_a", "unknown", "1_a"}, {"blocked"}} {
		r.call(FindUserReadBoards, "a", boardIDs)
		r.call(FindUserBoards, "a", boardIDs)
	}
	r.call(FindUserBoards, "unknown", []bbs.BBoardID{"1_a"})
	r.call(FindUserBoard, "a", "1_a")
	r.call(FindUserBoard, "a", "unknown")

	article := func(articleID bbs.ArticleID, updateNanoTS types.NanoTS) *UserReadArticle {
		return &UserReadArticle{UserID: "a", BoardID: "1_a", ArticleID: articleID, BoardArticleID: "wrong", ReadUpdateNanoTS: updateNanoTS}
	}
	for _, updateNanoTS := range []types.NanoTS{5, 4, 5, 6} {
		r.call(UpdateUserReadArticle, article("x", updateNanoTS))
	}
	r.call(UpdateUserReadArticle, &UserReadArticle{UserID: "a", BoardID: "2_b", ArticleID: "x", ReadUpdateNanoTS: 1})
	for _, articles := range [][]*UserReadArticle{nil, {}, {article("y", 1), article("z", 2)}, {article("x", 1), article("w", 2)}, {article("x", 9), article("y", 9)}} {
		r.call(UpdateUserReadArticles, articles, 6)
	}
	r.call(UpdateUserReadArticles, []*UserReadArticle{article("x", 1), article("v", 7), article("v", 8)}, 7)
	r.stored("user_read_article")
	for _, articleIDs := range [][]bbs.ArticleID{nil, {}, {"x"}, {"z", "x", "unknown", "x"}} {
		r.call(FindUserReadArticles, "a", "1_a", articleIDs)
		boardArticleIDs := []types.BoardArticleID{}
		if articleIDs == nil {
			boardArticleIDs = nil
		}
		for _, articleID := range articleIDs {
			boardArticleIDs = append(boardArticleIDs, types.ToBoardArticleID("1_a", articleID), types.ToBoardArticleID("2_b", articleID))
		}
		r.call(FindUserReadArticlesByBoardArticleIDs, "a", boardArticleIDs)
	}
}

func (r *rustRecorder) recordEmails() {
	r.call(CreateUserEmail, "a", "a@example.com", false, 5)
	r.call(CreateUserEmail, "a", "a@example.com", true, 6)
	r.call(CreateUserEmail, "b", "a@example.com", true, 7)
	r.call(CreateUserEmail, "a", "second@example.com", true, 5)
	r.call(CreateUserEmail, "b", "A@example.com", true, 5)
	r.stored("user_email")
	for _, updateNanoTS := range []types.NanoTS{4, 5, 6, 6, 7, 8} {
		r.call(UpdateUserEmailIsDefault, "a", "a@example.com", updateNanoTS != 7, updateNanoTS)
	}
	r.call(UpdateUserEmailIsDefault, "b", "a@example.com", true, 9)
	r.call(UpdateUserEmailIsDefault, "a", "unknown", true, 9)
	r.stored("user_email")
	for _, id := range []string{"a", "b", "a@example.com", "A@example.com", "unknown", "", "^a"} {
		r.call(GetUserEmailByUserID, id)
		r.call(GetUserEmailByEmail, id)
	}
}

func (r *rustRecorder) recordIDEmails() {
	r.callWithoutProfile(rustIDEmailExpirations)
	isSet, isNotSet := rustIDEmailExpirations()
	const start = types.NanoTS(1000)

	r.call(CreateUserIDEmail, "a", "a@example.com", start)
	r.call(CreateUserIDEmail, "b", "a@example.com", start)
	for _, updateNanoTS := range []types.NanoTS{start - 1, start, start + 1, start + isNotSet - 1} {
		r.call(CreateUserIDEmail, "a", "other@example.com", updateNanoTS)
		r.call(GetUserIDEmailByUserID, "a", updateNanoTS)
	}
	r.call(CreateUserIDEmail, "a", "other@example.com", start+isNotSet)
	r.call(GetUserIDEmailByEmail, "a@example.com", start+isNotSet)
	r.call(GetUserIDEmailByEmail, "other@example.com", start+isNotSet)
	r.call(CreateUserIDEmail, "b", "b@example.com", start)
	r.call(CreateUserIDEmail, "b", "other@example.com", start+isNotSet)
	r.stored("user_id_email")
	// An expired record is removed.
	r.call(GetUserIDEmailByEmail, "b@example.com", start+isNotSet-1)
	r.call(GetUserIDEmailByEmail, "b@example.com", start+isNotSet)
	r.call(GetUserIDEmailByUserID, "b", start)
	r.stored("user_id_email")

	r.call(CreateUserIDEmail, "c", "c@example.com", start)
	r.call(UpdateUserIDEmailIsSet, "c", "c@example.com", true, start)
	r.call(UpdateUserIDEmailIsSet, "c", "a@example.com", true, start+1)
	r.call(UpdateUserIDEmailIsSet, "a", "c@example.com", true, start+1)
	r.call(UpdateUserIDEmailIsSet, "c", "c@example.com", true, start+1)
	r.call(UpdateUserIDEmailIsSet, "c", "c@example.com", false, start+1)
	r.stored("user_id_email")
	for _, updateNanoTS := range []types.NanoTS{start + 1 + isNotSet, start + isSet, start + 1 + isSet} {
		r.call(GetUserIDEmailByUserID, "c", updateNanoTS)
		r.call(CreateUserIDEmail, "c", "new@example.com", updateNanoTS)
	}
	r.stored("user_id_email")
	r.call(UpdateUserIDEmailIsSet, "c", "new@example.com", true, start+2+isSet)
	r.call(UpdateUserIDEmailIsSet, "c", "new@example.com", false, start+3+isSet)
	r.call(GetUserIDEmailByUserID, "c", start+3+isSet+isNotSet)
	r.stored("user_id_email")

	// The difference between these times does not fit.
	for i, times := range [][2]types.NanoTS{{math.MinInt64, math.MaxInt64}, {math.MaxInt64, math.MinInt64}, {math.MinInt64, 0}, {1, math.MinInt64}} {
		userID := bbs.UUserID(rune('p' + i))
		r.call(CreateUserIDEmail, userID, string(userID), times[0])
		r.call(CreateUserIDEmail, userID, string(userID), times[1])
		r.call(GetUserIDEmailByUserID, userID, times[1])
	}
	r.stored("user_id_email")
}

func (r *rustRecorder) recordFavorites() {
	favorite := func(favIdx int, levelIdx LevelIdx, idx int, mTime types.NanoTS) *UserFavorites {
		return &UserFavorites{UserID: "a", FavIdx: favIdx, LevelIdx: levelIdx, Idx: idx, MTime: mTime, TheType: 1, TheID: 100 + favIdx%3}
	}
	r.call(UpdateUserFavorites, "a", 0, nil, 5, 5)
	r.call(UpdateUserFavorites, "a", 0, []*UserFavorites{}, 5, 5)
	// The numbers disagree with the places on purpose.
	first := []*UserFavorites{favorite(4, "", 0, 5), favorite(3, "", 1, 5), favorite(2, "", 2, 5), favorite(1, ":0", 0, 5), favorite(0, "", 3, 5)}
	first[2].TheType = 2
	first[2].FolderMeta = &FolderMeta{FavNum: 1, NBoards: 1}
	r.call(UpdateUserFavorites, "a", 0, first, 5, 5)
	r.stored("user_favorites")
	for _, mTime := range []types.NanoTS{4, 5, 6} {
		r.call(UpdateUserFavorites, "a", 0, []*UserFavorites{favorite(4, "", 0, mTime+10), favorite(5, "", 4, mTime)}, mTime, 100)
		r.stored("user_favorites")
	}
	r.call(UpdateUserFavorites, "a", 1, []*UserFavorites{favorite(0, "", 0, 5)}, 5, 5)
	r.call(UpdateUserFavorites, "b", 0, []*UserFavorites{favorite(0, "", 0, 5)}, 5, 5)
	r.stored("user_favorites")

	for _, mTime := range []types.NanoTS{5, 6, 7} {
		r.call(GetAllUserFavorites, "a", 0, mTime)
	}
	for _, levelIdx := range []LevelIdx{"", ":0"} {
		for _, startIdx := range []int{0, 1, 2, 9} {
			for _, ascending := range []bool{true, false} {
				for _, limit := range []int{-2, 0, 1, 2} {
					r.call(GetUserFavorites, "a", 0, levelIdx, startIdx, ascending, limit, 5)
				}
			}
		}
	}
	for _, pttbids := range [][]ptttype.Bid{nil, {}, {100}, {101, 100, 7}} {
		r.call(GetUserFavoriteIDsByPttbids, "a", 0, pttbids, 5)
	}
	r.call(GetUserFavoriteIDsByPttbids, "a", 0, []ptttype.Bid{100}, 99)

	for _, mTime := range []types.NanoTS{5, 4, 5, 6} {
		r.call(UpdateUserFavoritesMeta, &UserFavoritesMeta{UserID: "a", DoubleBufferIdx: int(mTime), MTime: mTime, UpdateNanoTS: 10 - mTime, FolderMeta: FolderMeta{FavNum: 1}})
	}
	for _, userID := range []bbs.UUserID{"a", "unknown"} {
		r.call(GetUserFavoritesMeta, userID)
		r.call(GetUserFavoritesMetaSummary, userID)
	}
}

func (r *rustRecorder) recordVisits() {
	for _, updateNanoTS := range []types.NanoTS{5, 4} {
		r.call(UpdateUserVisit, &UserVisit{UserID: "a", Action: "read", UpdateNanoTS: updateNanoTS})
	}
	r.stored("user_visit")
	r.call(CalculateAllUserVisitCounts)
	r.call(UpdateUserVisit, &UserVisit{UserID: "b", UpdateNanoTS: math.MaxInt64})
	r.call(CalculateAllUserVisitCounts)

	r.callWithoutProfile(GetUserVisitCount)
	for _, count := range []int64{0, -1, math.MaxInt64, math.MinInt64} {
		r.callWithoutProfile(SetUserVisitCount, count)
		r.callWithoutProfile(GetUserVisitCount)
	}
	for _, text := range []string{"12", "+5", "-7", " 12", "12 ", "1_000", "0x10", "010", "1.0", "", "-", "9223372036854775808", "-9223372036854775809", "一"} {
		r.callWithoutProfile(rustSetRawVisitCount, text)
		r.callWithoutProfile(GetUserVisitCount)
	}
}
