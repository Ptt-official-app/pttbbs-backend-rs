package main

import (
	"encoding/json"
	"math"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptt/fav"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

type function struct {
	name  string
	args  func(r random) []any
	call  func(args []any) []any
	edges [][]any
}

func userBoardInfo(args []any) *apitypes.UserBoardInfo {
	return &apitypes.UserBoardInfo{Read: args[0].(bool), Fav: args[1].(bool), Stat: args[2].(ptttype.BoardStatAttr)}
}

func (r random) userBoardInfo() []any {
	return []any{r.IntN(2) == 0, r.IntN(2) == 0, ptttype.BoardStatAttr(r.IntN(256))}
}

func (r random) commentID() types.CommentID {
	return pick(r, types.CommentID("EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ"), "a:R", "", "<@>")
}

// index returns something like the text of a serialized index.
func (r random) index(separator string) string {
	text := pick(r, "", "0", "123", "-5", "+7", "007", "1_000", " 1", "a", "9223372036854775807", "9223372036854775808", "中")
	for range pick(r, 0, 1, 1, 1, 2) {
		text += separator + pick(r, "", "0", "12", "-5", "+7", "x", "9223372036854775808", "EYFhmOhREkA:Es26", "中")
	}
	return text
}

var functions = []function{
	{
		name: "NewArticleCommentFromArticle",
		args: func(r random) []any { return []any{filled[schema.ArticleSummary](r)} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewArticleCommentFromArticle(args[0].(*schema.ArticleSummary)))}
		},
		edges: [][]any{{&schema.ArticleSummary{BBoardID: "1_board", ArticleID: "1VrooM21"}}, {&schema.ArticleSummary{}}},
	},
	{
		name: "NewArticleCommentFromComment",
		args: func(r random) []any { return []any{filled[schema.ArticleSummary](r), filled[schema.CommentSummary](r)} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewArticleCommentFromComment(args[0].(*schema.ArticleSummary), args[1].(*schema.CommentSummary)))}
		},
		edges: [][]any{
			{&schema.ArticleSummary{}, &schema.CommentSummary{BBoardID: "1_board", ArticleID: "1VrooM21"}},
			{&schema.ArticleSummary{BBoardID: "1_board", ArticleID: "1VrooM21"}, &schema.CommentSummary{}},
		},
	},
	{
		name: "NewArticleSummary",
		args: func(r random) []any { return []any{filled[schema.ArticleSummary](r), r.userID()} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewArticleSummary(args[0].(*schema.ArticleSummary), args[1].(bbs.UUserID)))}
		},
		edges: [][]any{
			{&schema.ArticleSummary{BBoardID: "1_board", ArticleID: "1VrooM21"}, bbs.UUserID("")},
			{&schema.ArticleSummary{BBoardID: "1_board", IsDeleted: true, Title: "x"}, bbs.UUserID("")},
			{&schema.ArticleSummary{BBoardID: "1_board"}, bbs.UUserID("")},
		},
	},
	{
		name: "NewArticleSummaryFromWithRegex",
		args: func(r random) []any { return []any{filled[schema.ArticleSummaryWithRegex](r), r.userID()} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewArticleSummaryFromWithRegex(args[0].(*schema.ArticleSummaryWithRegex), args[1].(bbs.UUserID)))}
		},
		edges: [][]any{
			{&schema.ArticleSummaryWithRegex{BBoardID: "1_board", ArticleID: "1VrooM21"}, bbs.UUserID("")},
			{&schema.ArticleSummaryWithRegex{BBoardID: "1_board", IsDeleted: true, Title: "x"}, bbs.UUserID("")},
			{&schema.ArticleSummaryWithRegex{BBoardID: "1_board"}, bbs.UUserID("")},
		},
	},
	{
		name: "NewBoardDetail",
		args: func(r random) []any { return []any{filled[schema.BoardDetail](r), r.text(), r.userID()} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewBoardDetail(args[0].(*schema.BoardDetail), args[1].(string), args[2].(bbs.UUserID)))}
		},
		edges: [][]any{{&schema.BoardDetail{BBoardID: "1_board"}, "", bbs.UUserID("")}},
	},
	{
		name: "NewBoardSummary",
		args: func(r random) []any {
			return append([]any{filled[schema.BoardSummary](r), r.text(), r.userID()}, r.userBoardInfo()...)
		},
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewBoardSummary(args[0].(*schema.BoardSummary), args[1].(string), userBoardInfo(args[3:]), args[2].(bbs.UUserID)))}
		},
		edges: [][]any{
			{&schema.BoardSummary{BBoardID: "1_board"}, "", bbs.UUserID(""), false, false, ptttype.BoardStatAttr(0)},
			{&schema.BoardSummary{BBoardID: "1_board", Bid: 5, BrdAttr: ptttype.BRD_GROUPBOARD}, "", bbs.UUserID(""), false, false, ptttype.BoardStatAttr(0)},
		},
	},
	{
		name: "NewBoardSummaryFromUserFavorites",
		args: func(r random) []any {
			favorite := filled[schema.UserFavorites](r)
			favorite.TheType = fav.FavT(r.IntN(5))
			var board *schema.BoardSummary
			if r.IntN(4) != 0 {
				board = filled[schema.BoardSummary](r)
			}
			return append([]any{r.userID(), favorite, board}, r.userBoardInfo()...)
		},
		call: func(args []any) []any {
			board, _ := args[2].(*schema.BoardSummary)
			return []any{toJSON(apitypes.NewBoardSummaryFromUserFavorites(args[0].(bbs.UUserID), args[1].(*schema.UserFavorites), board, userBoardInfo(args[3:])))}
		},
		edges: [][]any{
			{bbs.UUserID(""), &schema.UserFavorites{TheType: fav.FAVT_LINE}, nil, false, false, ptttype.BoardStatAttr(0)},
			{bbs.UUserID(""), &schema.UserFavorites{TheType: fav.FAVT_FOLDER}, nil, false, false, ptttype.BoardStatAttr(0)},
			{bbs.UUserID(""), &schema.UserFavorites{TheType: fav.FAVT_BOARD}, nil, false, false, ptttype.BoardStatAttr(0)},
		},
	},
	{
		name: "NewComment",
		args: func(r random) []any { return []any{filled[schema.Comment](r), r.userID()} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewComment(args[0].(*schema.Comment), args[1].(bbs.UUserID)))}
		},
		edges: [][]any{{&schema.Comment{BBoardID: "1_board", ArticleID: "1VrooM21"}, bbs.UUserID("")}},
	},
	{
		name: "NewManArticleSummary",
		args: func(r random) []any { return []any{filled[schema.ManArticleSummary](r), r.userID()} },
		call: func(args []any) []any {
			return []any{toJSON(apitypes.NewManArticleSummary(args[0].(*schema.ManArticleSummary), args[1].(bbs.UUserID)))}
		},
		edges: [][]any{{&schema.ManArticleSummary{BBoardID: "1_board"}, bbs.UUserID("")}},
	},
	{
		name: "FArticleID.ToArticleID",
		args: func(r random) []any {
			return []any{pick(r, apitypes.FArticleID("M.1608386280.A.BC9"), "G.1234567890.A.123", "M.1608386280.A", "", "x", "中文", "M.1608386280.A.BC9.and.something.longer.than.a.name")}
		},
		call: func(args []any) []any {
			id := args[0].(apitypes.FArticleID)
			return []any{id.ToArticleID(), id.ToManArticleID()}
		},
	},
	{
		name: "SerializeArticleCommentIdx",
		args: func(r random) []any {
			return []any{pick(r, apitypes.ARTICLE_COMMENT_TYPE_ARTICLE, apitypes.ARTICLE_COMMENT_TYPE_COMMENT), r.index("@")}
		},
		call: func(args []any) []any {
			return []any{apitypes.SerializeArticleCommentIdx(args[0].(apitypes.ArticleCommentType), args[1].(string))}
		},
	},
	{
		name: "DeserializeArticleCommentIdx",
		args: func(r random) []any { return []any{r.index("#")} },
		call: func(args []any) []any {
			theType, idx, err := apitypes.DeserializeArticleCommentIdx(args[0].(string))
			return []any{theType, idx, errorText(err)}
		},
		edges: [][]any{{""}, {"#"}, {"a#"}, {"c#1#2"}},
	},
	{
		name: "SerializeContentIdx",
		args: func(r random) []any {
			return []any{types.ContentID(pick(r, "", "EYFhmOhREkA:Es26", "^")), int(r.integer())}
		},
		call: func(args []any) []any {
			return []any{apitypes.SerializeContentIdx(args[0].(types.ContentID), args[1].(int))}
		},
	},
	{
		name: "DeserializeContentIdx",
		args: func(r random) []any { return []any{r.index("^")} },
		call: func(args []any) []any {
			contentID, idx, err := apitypes.DeserializeContentIdx(args[0].(string))
			return []any{contentID, idx, errorText(err)}
		},
		edges: [][]any{{""}, {"^"}, {"^0"}, {"a^1^2"}},
	},
	{
		name: "SerializeCommentIdx",
		args: func(r random) []any { return []any{types.NanoTS(r.integer()), r.commentID()} },
		call: func(args []any) []any {
			return []any{apitypes.SerializeCommentIdx(args[0].(types.NanoTS), args[1].(types.CommentID))}
		},
	},
	{
		name: "DeserializeCommentIdx",
		args: func(r random) []any { return []any{r.index("@")} },
		call: func(args []any) []any {
			nanoTS, commentID := apitypes.DeserializeCommentIdx(args[0].(string))
			return []any{nanoTS, commentID}
		},
		edges: [][]any{{""}, {"@"}, {"0@"}, {"1@a@"}},
	},
	{
		name: "DeleteCommentParams.ToComment",
		args: func(r random) []any {
			comment := filled[schema.Comment](r)
			comment.Owner = bbs.UUserID(r.convertibleBytes())
			return []any{r.convertible(), comment, bbs.UUserID(r.convertible()), types.NanoTS(r.integer())}
		},
		call: func(args []any) []any {
			params := &apitypes.DeleteCommentParams{Reason: args[0].(string)}
			return []any{params.ToComment(args[1].(*schema.Comment), args[2].(bbs.UUserID), "127.0.0.1", args[3].(types.NanoTS))}
		},
		edges: [][]any{
			{"", &schema.Comment{}, bbs.UUserID(""), types.NanoTS(0)},
			{"\r", &schema.Comment{Owner: "\xc3"}, bbs.UUserID("SYSOP"), types.NanoTS(1)},
			{"中", &schema.Comment{Owner: "\xe4\xb8\xad\xe4\xb8"}, bbs.UUserID("SYSOP"), types.NanoTS(1)},
		},
	},
	{
		name: "ReplyCommentParams.ToComment",
		args: func(r random) []any {
			content := filled[schema.Comment](r).Content
			for _, line := range content {
				for _, each := range line {
					if each == nil {
						continue
					}
					each.Utf8 = r.convertibleBytes()
					if r.IntN(4) != 0 {
						each.DBCS = nil
						each.Color0, each.Color1 = types.DefaultColor, types.DefaultColor
					}
				}
			}
			return []any{r.commentID(), content, r.userID(), r.text(), r.boardID(), r.articleID(), types.NanoTS(r.integer()), types.NanoTS(r.integer())}
		},
		call: func(args []any) []any {
			params := &apitypes.ReplyCommentParams{CommentID: args[0].(types.CommentID), Content: args[1].([][]*types.Rune)}
			return []any{params.ToComment(args[2].(bbs.UUserID), args[3].(string), args[4].(bbs.BBoardID), args[5].(bbs.ArticleID), args[6].(types.NanoTS), args[7].(types.NanoTS))}
		},
		edges: [][]any{
			replyOf(nil),
			replyOf([][]*types.Rune{}),
			replyOf([][]*types.Rune{{}}),
			replyOf([][]*types.Rune{nil}),
			replyOf([][]*types.Rune{{}, {}}),
			replyOf([][]*types.Rune{{{Utf8: "a", Color0: types.DefaultColor, Color1: types.DefaultColor}}}),
		},
	},
	{
		name:  "DeleteCommentParams from JSON",
		args:  func(r random) []any { return []any{r.paramsText("reason", `"誤植"`)} },
		call:  func(args []any) []any { return fromJSON(args[0].(string), &apitypes.DeleteCommentParams{}) },
		edges: [][]any{{`{"cid":"a","reason":"<b>"}`}, {`{"cid":1}`}, {`{"CID":"a","Reason":3}`}, {`{}`}, {`null`}},
	},
	{
		name: "ReplyCommentParams from JSON",
		args: func(r random) []any {
			return []any{r.paramsText("content", `[[{"text":"中","color0":{"foreground":37}},null],null,[]]`)}
		},
		call:  func(args []any) []any { return fromJSON(args[0].(string), &apitypes.ReplyCommentParams{}) },
		edges: [][]any{{`{"cid":"a","content":null}`}, {`{"content":"x"}`}, {`{"content":[[{"text":1}]]}`}, {`{}`}},
	},
}

func replyOf(content [][]*types.Rune) []any {
	return []any{types.CommentID("a"), content, bbs.UUserID("SYSOP"), "", bbs.BBoardID("1_board"), bbs.ArticleID("a"), types.NanoTS(math.MaxInt64), types.NanoTS(1)}
}

func (r random) paramsText(field string, value string) string {
	value = pick(r, value, value, "null", "1", `"x"`, "[]", "{}")
	return pick(r, `{"cid":"a","`, `{"cid":null,"`, `{"cid":[],"`, `{"unknown":1,"`) + field + `":` + value + pick(r, "}", "}", "", "} x")
}

func fromJSON(text string, params any) []any {
	err := json.Unmarshal([]byte(text), params)
	return []any{toJSON(params), errorText(err)}
}
