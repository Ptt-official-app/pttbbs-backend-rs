package schema

import (
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/db"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// The values here are the same as in src/schema/go_user_values_test.rs.

func rustBoard() *Board {
	return &Board{
		Version: 1, BBoardID: "1_whole", Brdname: "Brdname 測試", Title: rustText, BrdAttr: 1<<31 | 5, BoardType: "BoardType 測試",
		Category: "Category 測試", NUser: 8, BMs: []bbs.UUserID{"SYSOP", "test"}, Total: 1 << 40, LastPostTime: rustNow + 11,
		UpdateTime: rustNow + 12, VoteLimitLogins: 13, PostLimitLogins: 14, VoteLimitBadpost: -15, PostLimitBadpost: 16,
		ParentID: "1_board", NVote: -18, VoteClosingTime: rustNow + 19, Level: 1<<31 | 5, LastSetTime: rustNow + 21,
		PostExpire: -1 << 31, PostType: []string{"a", rustText}, PostTemplate: []bool{true, false}, EndGambleNanoTS: rustNow + 25,
		FastRecommendPause: rustNow + 26, IsDeleted: true, UpdateNanoTS: rustNow + 28, Gid: -1 << 31, Bid: -1 << 31,
		IdxByName: "IdxByName 測試", IdxByClass: "IdxByClass 測試", ChessCountry: 7, IsPopular: true, IsOver18: true,
		IsOver18UpdateNanoTS: rustNow + 36, IsNoStats: true, IsGroupBoard: true, IsHide: true, IsPostMask: true, IsAnonymous: true,
		IsDefaultAnonymous: true, IsNoCredit: true, IsVoteBoard: true, IsWarnEOL: true, IsNoComment: true, IsAngelAnonymous: true,
		IsSymLink: true, IsNoBoo: true, IsBoardMemberOnlyPost: true, IsGuestPost: true, IsCooldown: true, IsIPLogComment: true,
		IsNoReply: true, IsAlignedComment: true, IsNoSelfDelPost: true, IsBMMaskContent: true, LemmyID: 58, LemmyUpdateNS: rustNow + 59,
	}
}

func rustBoardSummary() *BoardSummary {
	return &BoardSummary{
		BBoardID: "2_summary", Brdname: "summary", Title: rustText, BrdAttr: 1<<31 | 5, BoardType: "BoardType 測試",
		Category: "Category 測試", NUser: 7, BMs: []bbs.UUserID{}, Total: 1 << 40, LastPostTime: rustNow + 10, UpdateNanoTS: rustNow + 12,
		ParentID: "1_board", Gid: -1 << 31, Bid: 2, IdxByName: "IdxByName 測試", IdxByClass: "IdxByClass 測試", IsPopular: true,
		IsOver18: true, IsOver18UpdateNanoTS: rustNow + 20, IsNoStats: true, IsGroupBoard: true, IsHide: true, IsPostMask: true,
		IsAnonymous: true, IsDefaultAnonymous: true, IsNoCredit: true, IsVoteBoard: true, IsWarnEOL: true, IsNoComment: true,
		IsAngelAnonymous: true, IsSymLink: true, IsNoBoo: true, IsBoardMemberOnlyPost: true, IsGuestPost: true, IsCooldown: true,
		IsIPLogComment: true, IsNoReply: true, IsAlignedComment: true, IsNoSelfDelPost: true, IsBMMaskContent: true, LemmyID: -42,
		LemmyUpdateNS: rustNow + 43,
	}
}

func rustBoardDetail() *BoardDetail {
	return &BoardDetail{
		BBoardID: "3_detail", Brdname: "detail", Title: rustText, BrdAttr: 1<<31 | 5, BoardType: "BoardType 測試", Category: "Category 測試",
		NUser: 7, Total: 1 << 40, LastPostTime: rustNow + 10, UpdateTime: rustNow + 11, VoteLimitLogins: -12, PostLimitLogins: 13,
		VoteLimitBadpost: 14, PostLimitBadpost: -15, ParentID: "1_board", NVote: 17, VoteClosingTime: rustNow + 18, Level: 1<<31 | 5,
		LastSetTime: rustNow + 20, PostExpire: -1 << 31, PostType: []string{"a", rustText}, PostTemplate: []bool{},
		EndGambleNanoTS: rustNow + 24, FastRecommendPause: rustNow + 25, UpdateNanoTS: rustNow + 27, Gid: -1 << 31, Bid: 3,
		IdxByName: "IdxByName 測試", IdxByClass: "IdxByClass 測試", ChessCountry: 7,
	}
}

func rustBoardBanUser() *BoardBanUser {
	return &BoardBanUser{
		BoardID: "1_board", UserID: "UserID", EndNanoTS: rustNow + 3, PosterID: "PosterID", Reason: "Reason 測試",
		UpdateNanoTS: rustNow + 6,
	}
}

func rustBoardFriend() *BoardFriend {
	return &BoardFriend{
		BoardID: "1_board", UserID: "UserID", UpdateNanoTS: rustNow + 3,
	}
}

func rustUser() *User {
	return &User{
		Version: 1, UserID: "whole", Username: "Username 測試", UsernameNS: rustNow + 4, FamilyName: "FamilyName 測試",
		GivenName: "GivenName 測試", Locale: "Locale 測試", Realname: rustText, Nickname: "Nickname 測試", IsGovernmentID: true,
		IsGovernmentIDNS: rustNow + 11, Uflag: 1<<31 | 5, Userlevel: 1<<31 | 5, Numlogindays: 14, Numposts: -15,
		Firstlogin: rustNow + 16, Lastlogin: rustNow + 17, LastIP: "LastIP 測試", LastHost: "LastHost 測試", Money: 1 << 40,
		PttEmail: "PttEmail 測試", Justify: "Justify 測試", Over18: true, PagerUIType: 224, Pager: 3, Invisible: true, Exmailbox: 1<<31 + 27,
		Career: "Career 測試", Role: 1<<31 + 29, LastSeen: rustNow + 30, TimeSetAngel: rustNow + 31, TimePlayAngel: rustNow + 32,
		LastSong: rustNow + 33, LoginView: 1<<31 + 34, Vlcount: 35, FiveWin: -36, FiveLose: 37, FiveTie: 38, ChcWin: -39, ChcLose: 40,
		ChcTie: 41, Conn6Win: -42, Conn6Lose: 43, Conn6Tie: 44, GoWin: -45, GoLose: 46, GoTie: 47, DarkWin: -48, DarkLose: 49,
		DarkTie: 50, UaVersion: 201, Signature: 202, BadPost: 53, MyAngel: "MyAngel", ChessEloRating: 55,
		TimeRemoveBadPost: rustNow + 56, TimeViolateLaw: rustNow + 57, IsDeleted: true, UpdateNanoTS: rustNow + 59,
		UserLevel2: 1<<31 | 5, UpdateNanoTS2: rustNow + 61, Avatar: []byte("\xb4\xfa\x00"), AvatarNanoTS: rustNow + 63,
		CooldownNanoTS: rustNow + 64, CooldownUpdateNanoTS: rustNow + 65, Posttime: -66, PosttimeUpdateNanoTS: rustNow + 67,
	}
}

func rustUserDetail() *UserDetail {
	return &UserDetail{
		UserID: "detail", Username: "detail", Realname: rustText, Nickname: "Nickname 測試", IsGovernmentID: true, Uflag: 1<<31 | 5,
		Userlevel: 1<<31 | 5, Numlogindays: 8, Numposts: -9, Firstlogin: rustNow + 10, Lastlogin: rustNow + 11, LastIP: "LastIP 測試",
		LastHost: "LastHost 測試", Money: 1 << 40, PttEmail: "a+<b>@example.com", Justify: "Justify 測試", Over18: true, PagerUIType: 218,
		Pager: 3, Invisible: true, Exmailbox: 1<<31 + 21, Career: "Career 測試", Role: 1<<31 + 23, LastSeen: rustNow + 24,
		TimeSetAngel: rustNow + 25, TimePlayAngel: rustNow + 26, LastSong: rustNow + 27, LoginView: 1<<31 + 28, Vlcount: 29,
		FiveWin: -30, FiveLose: 31, FiveTie: 32, ChcWin: -33, ChcLose: 34, ChcTie: 35, Conn6Win: -36, Conn6Lose: 37, Conn6Tie: 38,
		GoWin: -39, GoLose: 40, GoTie: 41, DarkWin: -42, DarkLose: 43, DarkTie: 44, UaVersion: 245, Signature: 246, BadPost: 47,
		MyAngel: "MyAngel", ChessEloRating: 49, TimeRemoveBadPost: rustNow + 50, TimeViolateLaw: rustNow + 51,
		UpdateNanoTS: rustNow + 53, UserLevel2: 1<<31 | 5, UpdateNanoTS2: rustNow + 55,
	}
}

func rustUserAloha() *UserAloha {
	return &UserAloha{
		UserID: "UserID", AlohaID: "AlohaID", UpdateNanoTS: rustNow + 3,
	}
}

func rustUserFriend() *UserFriend {
	return &UserFriend{
		UserID: "UserID", FriendID: "FriendID", UpdateNanoTS: rustNow + 3,
	}
}

func rustUserReject() *UserReject {
	return &UserReject{
		UUserID: "UUserID", RejectID: "RejectID", UpdateNanoTS: rustNow + 3,
	}
}

func rustUserBoard() *UserBoard {
	return &UserBoard{
		UserID: "UserID", BBoardID: "1_board", ReadUpdateNanoTS: rustNow + 3, BoardFriend: true, BoardFriendUpdateNanoTS: rustNow + 5,
		BoardBucketExpireNanoTS: rustNow + 6, BoardBucketReason: "BoardBucketReason 測試", BoardBucketUpdateNanoTS: rustNow + 8,
		BoardBlocked: true, BoardBlockedReason: "BoardBlockedReason 測試", BoardBlockedUpdateNanoTS: rustNow + 11, BoardReported: true,
		BoardReportedReason: "BoardReportedReason 測試", BoardReportedUpdateNanoTS: rustNow + 14,
	}
}

func rustUserReadBoard() *UserReadBoard {
	return &UserReadBoard{
		UserID: "SYSOP", BBoardID: "1_board", ReadUpdateNanoTS: rustNow + 3,
	}
}

func rustUserReadArticle() *UserReadArticle {
	return &UserReadArticle{
		UserID: "reader", BoardID: "1_board", ArticleID: "article", BoardArticleID: "1_board:article", ReadUpdateNanoTS: rustNow + 5,
	}
}

func rustFolder() *UserFavorites {
	return &UserFavorites{
		UserID: "SYSOP", DoubleBufferIdx: 1, FavIdx: 1, LevelIdx: ":1:2", Idx: 5, UpdateNanoTS: rustNow + 6, MTime: rustNow + 7,
		TheType: 2, Attr: 9, TheID: 10, FolderTitle: rustText,
		FolderMeta: &FolderMeta{
			FavNum: 1, NBoards: 2, NLines: -3, NFolders: 4,
		},
	}
}

func rustFavorite() *UserFavorites {
	return &UserFavorites{
		UserID: "SYSOP", DoubleBufferIdx: 1, FavIdx: 2, LevelIdx: ":1:2", Idx: 5, UpdateNanoTS: rustNow + 6, MTime: rustNow + 7,
		TheType: 2, Attr: 9, TheID: 10, FolderTitle: "",
	}
}

func rustUserFavoritesMeta() *UserFavoritesMeta {
	return &UserFavoritesMeta{
		UserID: "SYSOP", DoubleBufferIdx: 2, UpdateNanoTS: rustNow + 3, MTime: rustNow + 4,
		FolderMeta: FolderMeta{
			FavNum: 1, NBoards: 2, NLines: -3, NFolders: 4,
		},
	}
}

func rustUserVisit() *UserVisit {
	return &UserVisit{
		UserID: "SYSOP", Action: "Action 測試", UpdateNanoTS: rustNow + 3,
	}
}

func rustUserEmail() *UserEmail {
	return &UserEmail{UserID: "SYSOP", Email: "a+<b>@example.com", IsDefault: true, CreateNanoTS: rustNow, UpdateNanoTS: rustNow + 1}
}

func rustUserIDEmail() *UserIDEmail {
	return &UserIDEmail{UserID: "SYSOP", IDEmail: "a+<b>@example.com", IsSet: true, UpdateNanoTS: rustNow + 1}
}

// createRustValues stores whole documents, most of which have no function that writes them.
func createRustValues(t *testing.T) {
	for _, each := range []struct {
		collection *db.Collection
		query      bson.M
		value      any
	}{
		{Board_c, bson.M{BOARD_BBOARD_ID_b: "1_whole"}, rustBoard()},
		{BoardBanuser_c, bson.M{"user_id": "UserID"}, rustBoardBanUser()},
		{BoardFriend_c, bson.M{"user_id": "UserID"}, rustBoardFriend()},
		{User_c, bson.M{USER_USER_ID_b: "whole"}, rustUser()},
		{UserAloha_c, bson.M{"user_id": "UserID"}, rustUserAloha()},
		{UserFriend_c, bson.M{"user_id": "UserID"}, rustUserFriend()},
		{UserReject_c, bson.M{"user_id": "UUserID"}, rustUserReject()},
		{UserBoard_c, bson.M{USER_BOARD_USER_ID_b: "UserID"}, rustUserBoard()},
	} {
		_, err := each.collection.CreateOnly(each.query, each.value)
		require.NoError(t, err)
	}
}

func writeRustUsers(t *testing.T) {
	createRustValues(t)
	require.NoError(t, UpdateBoardSummaries([]*BoardSummary{rustBoardSummary()}, rustNow))
	require.NoError(t, UpdateBoardDetails([]*BoardDetail{rustBoardDetail()}, rustNow))
	require.NoError(t, UpdateUserDetail(rustUserDetail()))
	require.NoError(t, CreateUsername("named", rustText, rustNow))
	require.NoError(t, UpdateUserIsGovernmentID("named", true, rustNow+1))
	require.NoError(t, SetUserIsGovernmentIDOver18("named", rustNow+2))

	require.NoError(t, UpdateUserReadBoards([]*UserReadBoard{rustUserReadBoard()}, rustNow))
	require.NoError(t, UpdateUserReadArticle(rustUserReadArticle()))

	require.NoError(t, CreateUserEmail("SYSOP", "a+<b>@example.com", false, rustNow))
	require.NoError(t, CreateUserEmail("test", "default@example.com", true, rustNow))
	require.NoError(t, UpdateUserEmailIsDefault("SYSOP", "a+<b>@example.com", true, rustNow+1))
	require.NoError(t, UpdateUserEmailIsDefault("test", "default@example.com", false, rustNow+1))
	require.NoError(t, CreateUserIDEmail("SYSOP", "a+<b>@example.com", rustNow))
	require.NoError(t, UpdateUserIDEmailIsSet("SYSOP", "a+<b>@example.com", true, rustNow+1))
	require.NoError(t, CreateUserIDEmail("test", "not-set@example.com", rustNow))

	favorites := []*UserFavorites{rustFolder(), rustFavorite()}
	require.NoError(t, UpdateUserFavorites("SYSOP", 1, favorites, rustNow, rustNow))
	require.NoError(t, UpdateUserFavoritesMeta(rustUserFavoritesMeta()))
	require.NoError(t, UpdateUserVisit(rustUserVisit()))
	require.NoError(t, SetUserVisitCount(-1<<63))
}

func requireOnlyDocument[T any](t *testing.T, find func(query any, result any, projection any) error, field string, value any, expected *T) {
	got := new(T)
	require.NoError(t, find(bson.M{field: value}, got, nil))
	require.Equal(t, expected, got)
}

func readRustUsers(t *testing.T) {
	requireOnlyDocument(t, Board_c.FindOne, "bid", "1_whole", rustBoard())
	requireOnlyDocument(t, BoardBanuser_c.FindOne, "user_id", "UserID", rustBoardBanUser())
	requireOnlyDocument(t, BoardFriend_c.FindOne, "user_id", "UserID", rustBoardFriend())
	requireOnlyDocument(t, User_c.FindOne, "user_id", "whole", rustUser())
	requireOnlyDocument(t, UserAloha_c.FindOne, "user_id", "UserID", rustUserAloha())
	requireOnlyDocument(t, UserFriend_c.FindOne, "user_id", "UserID", rustUserFriend())
	requireOnlyDocument(t, UserReject_c.FindOne, "user_id", "UUserID", rustUserReject())
	requireOnlyDocument(t, UserBoard_c.FindOne, "user_id", "UserID", rustUserBoard())
	requireOnlyDocument(t, UserVisit_c.FindOne, "user_id", "SYSOP", rustUserVisit())

	summary, err := GetBoardSummary("2_summary")
	require.NoError(t, err)
	require.Equal(t, rustBoardSummary(), summary)
	detail, err := GetBoardDetail("3_detail", nil)
	require.NoError(t, err)
	require.Equal(t, rustBoardDetail(), detail)
	userDetail, err := GetUserDetailByUserID("detail")
	require.NoError(t, err)
	require.Equal(t, rustUserDetail(), userDetail)
	requireOnlyDocument(t, User_c.FindOne, "user_id", "named", &User{
		UserID: "named", Username: rustText, UsernameNS: rustNow, IsGovernmentID: true, IsGovernmentIDNS: rustNow + 2, Over18: true,
	})

	readBoards, err := FindUserReadBoards("SYSOP", []bbs.BBoardID{"1_board"})
	require.NoError(t, err)
	require.Equal(t, []*UserReadBoard{rustUserReadBoard()}, readBoards)
	readArticles, err := FindUserReadArticlesByBoardArticleIDs("reader", []types.BoardArticleID{"1_board:article"})
	require.NoError(t, err)
	require.Equal(t, []*UserReadArticle{rustUserReadArticle()}, readArticles)

	email, err := GetUserEmailByEmail("a+<b>@example.com")
	require.NoError(t, err)
	require.Equal(t, rustUserEmail(), email)
	email, err = GetUserEmailByEmail("default@example.com")
	require.NoError(t, err)
	require.False(t, email.IsDefault)
	idEmail, err := GetUserIDEmailByUserID("SYSOP", rustNow)
	require.NoError(t, err)
	require.Equal(t, rustUserIDEmail(), idEmail)
	idEmail, err = GetUserIDEmailByEmail("not-set@example.com", rustNow)
	require.NoError(t, err)
	require.Equal(t, &UserIDEmail{UserID: "test", IDEmail: "not-set@example.com", UpdateNanoTS: rustNow}, idEmail)

	favorites, err := GetAllUserFavorites("SYSOP", 1, rustFolder().MTime)
	require.NoError(t, err)
	require.Equal(t, []*UserFavorites{rustFolder(), rustFavorite()}, favorites)
	meta, err := GetUserFavoritesMeta("SYSOP")
	require.NoError(t, err)
	require.Equal(t, rustUserFavoritesMeta(), meta)
	require.EqualValues(t, -1<<63, GetUserVisitCount())
}
