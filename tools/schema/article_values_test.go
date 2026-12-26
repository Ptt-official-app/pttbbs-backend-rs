package schema

import (
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// The values here are the same as in src/schema/go_article_values_test.rs.

const rustNow = types.NanoTS(1234567890123456789)

func rustContent() [][]*types.Rune {
	color := types.Color{Foreground: types.COLOR_FOREGROUND_BLACK, Background: types.COLOR_BACKGROUND_WHITE, Highlight: true}
	return [][]*types.Rune{
		{{Utf8: rustText, Big5: []byte("\xb4\xfa"), DBCS: []byte{}, DBCSStr: "dbcs", Color0: color, Color1: types.DefaultColor}, {}},
		{},
		nil,
	}
}

func rustArticle() *Article {
	return &Article{
		Version: 1, BBoardID: "1_board", ArticleID: "whole", BoardArticleID: "1_board:whole",
		IsDeleted: true, Filename: "M.1234567890.A.ABC", CreateTime: rustNow, MTime: rustNow + 1, Recommend: -100,
		Owner: "SYSOP", FullTitle: "Re: [測試] " + rustText, Title: rustText, Money: 1 << 40, Class: "測試", Filemode: 255,
		TitleRegex: []string{"測", "試"}, Idx: "1234567890@whole", UpdateNanoTS: rustNow + 2,
		ContentMTime: rustNow + 3, ContentMD5: "md5", ContentID: "content", Content: rustContent(), ContentPrefix: rustContent()[:1],
		IP: "127.0.0.1", Host: "臺灣", BBS: "批踢踢實業坊", ContentUpdateNanoTS: rustNow + 4,
		SignatureDBCS: []byte("--\n\xb4\xfa"), SignatureMD5: "signature",
		FirstCommentsMD5: "first", FirstCommentsLastTime: rustNow + 5, FirstCommentsUpdateNanoTS: rustNow + 6,
		NComments: 7, CommentsUpdateNanoTS: rustNow + 8, Rank: -9, RankToUpdateNanoTS: rustNow + 10, RankUpdateNanoTS: rustNow + 11,
		SubjectType: ptttype.SUBJECT_DELETED, IsBottom: true,
	}
}

func rustArticleSummary(articleID bbs.ArticleID) *ArticleSummaryWithRegex {
	return &ArticleSummaryWithRegex{
		BBoardID: "1_board", ArticleID: articleID, BoardArticleID: types.ToBoardArticleID("1_board", articleID),
		CreateTime: rustNow, MTime: rustNow + 1, Recommend: 3, Owner: "SYSOP", FullTitle: "Fw: [閒聊] ab", Title: "ab", Money: 4,
		Class: "閒聊", Filemode: ptttype.FILE_MARKED, TitleRegex: articleTitleToTitleRegex("ab"), Idx: "1234567890@" + string(articleID),
		UpdateNanoTS: rustNow, NComments: 5, Rank: 6, SubjectType: ptttype.SUBJECT_FORWARD, IsBottom: true,
	}
}

func rustContentInfo() *ArticleContentInfo {
	return &ArticleContentInfo{
		ContentMD5: "md5", Content: rustContent(), ContentPrefix: [][]*types.Rune{}, IP: "127.0.0.1", Host: "臺灣", BBS: "批踢踢實業坊",
		ContentUpdateNanoTS: rustNow, SignatureDBCS: []byte{}, SignatureMD5: "signature",
	}
}

func rustComments() []*Comment {
	return []*Comment{
		{
			BBoardID: "1_board", ArticleID: "whole", CommentID: "full", TheType: ptttype.COMMENT_TYPE_REPLY, RefIDs: []types.CommentID{"other"},
			CreateTime: rustNow, Owner: "SYSOP", Content: rustContent(), IP: "127.0.0.1", Host: "臺灣", MD5: "md5",
			FirstCreateTime: rustNow + 1, InferredCreateTime: rustNow + 2, NewCreateTime: rustNow + 3, SortTime: rustNow + 4,
			TheDate: "02/29 12:34", DBCS: []byte("\xb1\xc0"), DBCSStr: "推", EditNanoTS: rustNow + 5, UpdateNanoTS: rustNow,
		},
		{BBoardID: "1_board", ArticleID: "whole", CommentID: "empty", RefIDs: []types.CommentID{}},
		{BBoardID: "1_board", ArticleID: "whole", CommentID: "removed", DeleteReason: "reason"},
	}
}

func rustContentBlocks() []*ContentBlock {
	return []*ContentBlock{
		{BBoardID: "1_board", ArticleID: "whole", ContentID: "content", Idx: 0, Content: rustContent(), UpdateNanoTS: rustNow},
		{BBoardID: "1_board", ArticleID: "whole", ContentID: "content", Idx: 1},
	}
}

func rustManArticle() *ManArticle {
	return &ManArticle{
		Version: 1, BBoardID: "1_board", ArticleID: "D1/M.1234567890.A.ABC", LevelIdx: "D1", IsDeleted: true, CreateTime: rustNow, MTime: rustNow + 1,
		Title: rustText, Filemode: 255, IsDir: true, UpdateNanoTS: rustNow + 2, ContentMTime: rustNow + 3, ContentMD5: "md5",
		ContentID: "content", Content: rustContent(), ContentUpdateNanoTS: rustNow + 4, Idx: 5,
	}
}

func rustManArticleSummary() *ManArticleSummary {
	return &ManArticleSummary{
		BBoardID: "1_board", ArticleID: "D2", LevelIdx: "", CreateTime: rustNow, MTime: rustNow + 1, Title: rustText, IsDir: true,
		UpdateNanoTS: rustNow, Idx: 1,
	}
}

func rustManContentInfo() *ManArticleContentInfo {
	return &ManArticleContentInfo{ContentMD5: "md5", Content: rustContent(), ContentUpdateNanoTS: rustNow}
}

func rustUserArticle() *UserArticle {
	return &UserArticle{
		UserID: "SYSOP", BoardID: "1_board", ArticleID: "whole", BoardArticleID: "1_board:whole", ReadUpdateNanoTS: rustNow,
		ArticleBlocked: true, ArticleBlockedReason: rustText, ArticleBlockedUpdateNanoTS: rustNow + 1,
		ArticleReported: true, ArticleReportedReason: rustText, ArticleReportedUpdateNanoTS: rustNow + 2,
	}
}

func writeRustArticles(t *testing.T) {
	_, err := Article_c.CreateOnly(&ArticleQuery{BBoardID: "1_board", ArticleID: "whole"}, rustArticle())
	require.NoError(t, err)
	require.NoError(t, UpdateArticleSummaryWithRegexes([]*ArticleSummaryWithRegex{rustArticleSummary("summary"), rustArticleSummary("deleted")}, rustNow))
	require.NoError(t, DeleteArticles("1_board", []bbs.ArticleID{"deleted"}, rustNow+1))
	require.NoError(t, UpdateArticleContentInfo("1_board", "content", rustContentInfo()))
	require.NoError(t, UpdateArticleContentMTime("1_board", "content", rustNow))
	require.NoError(t, UpdateArticleFirstComments(&ArticleFirstComments{
		BBoardID: "1_board", ArticleID: "content", FirstCommentsMD5: "first", FirstCommentsLastTime: rustNow, FirstCommentsUpdateNanoTS: rustNow + 1,
	}))
	rank, err := UpdateArticleRank("1_board", "content", -2, rustNow)
	require.NoError(t, err)
	require.Equal(t, -2, rank)

	require.NoError(t, UpdateComments(rustComments(), rustNow))
	require.NoError(t, RemoveCommentIDs("1_board", "whole", []types.CommentID{"removed"}, rustNow, ""))
	require.NoError(t, UpdateArticleCommentsByArticleID("1_board", "content", rustNow))

	require.NoError(t, UpdateContentBlocks(rustContentBlocks(), rustNow))
	require.NoError(t, UpdateManContentBlocks(rustContentBlocks(), rustNow))

	_, err = ManArticle_c.CreateOnly(&ManArticleQuery{BBoardID: "1_board", LevelIdx: "D1", Idx: 5}, rustManArticle())
	require.NoError(t, err)
	require.NoError(t, UpdateManArticleSummaries([]*ManArticleSummary{rustManArticleSummary()}, rustNow))
	require.NoError(t, UpdateManArticleContentInfo("1_board", "D2/M.1234567890.A.ABC", rustManContentInfo()))
	require.NoError(t, UpdateManArticleContentMTime("1_board", "D2/M.1234567890.A.ABC", rustNow))

	_, err = UpdateRank("1_board", "whole", "SYSOP", -1, rustNow)
	require.NoError(t, err)
	_, err = UserArticle_c.CreateOnly(bson.D{{Key: USER_ARTICLE_USER_ID_b, Value: "SYSOP"}}, rustUserArticle())
	require.NoError(t, err)
}

func readRustArticles(t *testing.T) {
	article := &Article{}
	require.NoError(t, Article_c.FindOne(&ArticleQuery{BBoardID: "1_board", ArticleID: "whole"}, article, nil))
	require.Equal(t, rustArticle(), article)
	summary, err := GetArticleSummaryWithRegex("1_board", "summary")
	require.NoError(t, err)
	require.Equal(t, rustArticleSummary("summary"), summary)
	deleted, err := GetArticleSummaryWithRegex("1_board", "deleted")
	require.NoError(t, err)
	expectedDeleted := rustArticleSummary("deleted")
	expectedDeleted.IsDeleted = true
	expectedDeleted.UpdateNanoTS = rustNow + 1
	require.Equal(t, expectedDeleted, deleted)
	contentInfo, err := GetArticleContentInfo("1_board", "content", true)
	require.NoError(t, err)
	require.Equal(t, rustContentInfo(), contentInfo)
	detail, err := GetArticleDetailSummary("1_board", "content")
	require.NoError(t, err)
	require.Equal(t, &ArticleDetailSummary{
		BBoardID: "1_board", ArticleID: "content", BoardArticleID: "1_board:content", ContentMTime: rustNow, ContentMD5: "md5", ContentUpdateNanoTS: rustNow,
		FirstCommentsMD5: "first", FirstCommentsLastTime: rustNow, FirstCommentsUpdateNanoTS: rustNow + 1, CommentsUpdateNanoTS: rustNow,
		IP: "127.0.0.1", Host: "臺灣", BBS: "批踢踢實業坊", Rank: -2,
	}, detail)

	comments, err := GetCommentMapByCommentIDs("1_board", "whole", []types.CommentID{"full", "empty", "removed"})
	require.NoError(t, err)
	expectedComments := rustComments()
	expectedComments[2].IsDeleted = true
	expectedComments[2].UpdateNanoTS = rustNow
	require.Len(t, comments, len(expectedComments))
	for _, expected := range expectedComments {
		require.Equal(t, expected, comments[expected.CommentID])
	}

	contentBlocks, err := GetAllContentBlocks("1_board", "whole", "content")
	require.NoError(t, err)
	require.Equal(t, rustContentBlocks(), contentBlocks)
	contentBlocks, err = GetAllManContentBlocks("1_board", "whole", "content")
	require.NoError(t, err)
	require.Equal(t, rustContentBlocks(), contentBlocks)

	manArticle := &ManArticle{}
	require.NoError(t, ManArticle_c.FindOne(&ManArticleQuery{BBoardID: "1_board", LevelIdx: "D1", Idx: 5}, manArticle, nil))
	require.Equal(t, rustManArticle(), manArticle)
	manSummaries, err := GetManArticleSummaries("1_board", "")
	require.NoError(t, err)
	require.Equal(t, []*ManArticleSummary{rustManArticleSummary()}, manSummaries)
	manContentInfo, err := GetManArticleContentInfo("1_board", "D2/M.1234567890.A.ABC", true)
	require.NoError(t, err)
	require.Equal(t, rustManContentInfo(), manContentInfo)
	manContentMTime, err := GetManArticleContentMTime("1_board", "D2/M.1234567890.A.ABC")
	require.NoError(t, err)
	require.Equal(t, rustNow, manContentMTime.ContentMTime)

	rank := &Rank{}
	require.NoError(t, Rank_c.FindOne(bson.M{RANK_OWNER_b: "SYSOP"}, rank, nil))
	require.Equal(t, &Rank{BBoardID: "1_board", ArticleID: "whole", Owner: "SYSOP", Rank: -1, UpdateNanoTS: rustNow}, rank)
	userArticle := &UserArticle{}
	require.NoError(t, UserArticle_c.FindOne(bson.M{USER_ARTICLE_USER_ID_b: "SYSOP"}, userArticle, nil))
	require.Equal(t, rustUserArticle(), userArticle)
}
