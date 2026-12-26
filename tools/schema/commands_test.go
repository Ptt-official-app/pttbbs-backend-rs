package schema

import (
	"bytes"
	"context"
	"sort"
	"strconv"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
)

// rustProfile returns what MongoDB has executed since the last call.
func rustProfile(t *testing.T, database *mongo.Database) []bson.D {
	ctx := context.Background()
	setProfilingLevel := func(level int) {
		require.NoError(t, database.RunCommand(ctx, bson.D{{Key: "profile", Value: level}}).Err())
	}
	setProfilingLevel(0)
	profile := database.Collection("system.profile")
	cursor, err := profile.Find(ctx, bson.M{"op": bson.M{"$in": bson.A{"query", "update", "remove", "command"}}, "command.profile": bson.M{"$exists": false}})
	require.NoError(t, err)
	entries := []struct {
		Op      string `bson:"op"`
		NS      string `bson:"ns"`
		Command bson.D `bson:"command"`
	}{}
	require.NoError(t, cursor.All(ctx, &entries))
	require.NoError(t, profile.Drop(ctx))
	setProfilingLevel(2)

	executed := []bson.D{}
	for _, entry := range entries {
		executed = append(executed, bson.D{
			{Key: "op", Value: entry.Op},
			{Key: "ns", Value: entry.NS[len(database.Name())+1:]},
			{Key: "command", Value: normalized(entry.Command)},
		})
	}
	return executed
}

// normalized removes what differs between two runs or between the drivers, and sorts the keys of what
// Go builds as a map. The order of the fields to sort by, and of those to write, is kept.
func normalized(command bson.D) bson.D {
	kept := bson.D{}
	for _, each := range command {
		switch each.Key {
		case "lsid", "$clusterTime", "$db", "txnNumber", "maxTimeMS":
			continue
		case "q", "query", "filter", "projection", "pipeline":
			each.Value = withSortedKeys(each.Value)
		case "u", "update":
			update, ok := each.Value.(bson.D)
			if !ok { // the name of the collection
				break
			}
			sort.Slice(update, func(i, j int) bool { return update[i].Key < update[j].Key })
			for i := range update {
				if update[i].Key == "$unset" {
					update[i].Value = withSortedKeys(update[i].Value)
				}
			}
		}
		kept = append(kept, each)
	}
	return kept
}

func withSortedKeys(value any) any {
	switch value := value.(type) {
	case bson.D:
		for i := range value {
			value[i].Value = withSortedKeys(value[i].Value)
		}
		sort.Slice(value, func(i, j int) bool { return value[i].Key < value[j].Key })
	case bson.A:
		for i := range value {
			value[i] = withSortedKeys(value[i])
		}
	}
	return value
}

type rustCall struct {
	name string
	run  func() error
}

func rustSummaries(updateNanoTS types.NanoTS, articleIDs ...bbs.ArticleID) (summaries []*ArticleSummary) {
	for _, articleID := range articleIDs {
		summaries = append(summaries, &ArticleSummary{BBoardID: "1_board", ArticleID: articleID, BoardArticleID: types.ToBoardArticleID("1_board", articleID), UpdateNanoTS: updateNanoTS})
	}
	return summaries
}

func rustNumberedComments(n int) (comments []*Comment) {
	for i := range n {
		comments = append(comments, &Comment{BBoardID: "1_board", ArticleID: "a", CommentID: types.CommentID(strconv.Itoa(i)), UpdateNanoTS: 1})
	}
	return comments
}

func rustNumberedCommentSummaries(n int) (summaries []*CommentSummary) {
	for i := range n {
		summaries = append(summaries, &CommentSummary{CommentID: types.CommentID(strconv.Itoa(i))})
	}
	return summaries
}

func rustNumberedContentBlocks(n int, updateNanoTS types.NanoTS) (blocks []*ContentBlock) {
	for i := range n {
		blocks = append(blocks, &ContentBlock{BBoardID: "1_board", ArticleID: "a", ContentID: "c", Idx: i, UpdateNanoTS: updateNanoTS})
	}
	return blocks
}

func rustManSummaries(updateNanoTS types.NanoTS, n int) (summaries []*ManArticleSummary) {
	for i := range n {
		summaries = append(summaries, &ManArticleSummary{BBoardID: "1_board", ArticleID: "D1/M.1234567890.A.ABC", LevelIdx: "D1", Idx: i, UpdateNanoTS: updateNanoTS})
	}
	return summaries
}

// rustCalls has the same calls as src/schema/go_article_commands_test.rs. A call depends on what
// those before it have stored.
func rustCalls() []rustCall {
	ids := []bbs.ArticleID{"a", "b"}
	calls := []rustCall{}
	add := func(name string, run func() error) { calls = append(calls, rustCall{name, run}) }

	add("UpdateArticleSummaries: none", func() error { return UpdateArticleSummaries(nil, 1) })
	add("UpdateArticleSummaries: new", func() error { return UpdateArticleSummaries(rustSummaries(1, "a", "b"), 1) })
	add("UpdateArticleSummaries: one is new", func() error { return UpdateArticleSummaries(rustSummaries(2, "a", "c"), 2) })
	add("UpdateArticleSummaryWithRegexes: none", func() error { return UpdateArticleSummaryWithRegexes(nil, 1) })
	add("UpdateArticleSummaryWithRegexes: one is new", func() error {
		return UpdateArticleSummaryWithRegexes([]*ArticleSummaryWithRegex{
			{BBoardID: "1_board", ArticleID: "d", BoardArticleID: "1_board:d", TitleRegex: []string{"x"}, CreateTime: 5, Idx: "5@d"},
			{BBoardID: "1_board", ArticleID: "a", BoardArticleID: "1_board:a", TitleRegex: []string{"x"}, Title: "x", CreateTime: 6, Idx: "6@a", UpdateNanoTS: 3},
		}, 3)
	})
	add("UpdateArticleEditSummary", func() error {
		return UpdateArticleEditSummary("1_board", "a", NewArticleEditSummary(1, []byte("ab"), []byte("[c]ab"), []byte("c"), 4), 4)
	})
	add("UpdateArticleEditSummary: older", func() error { return UpdateArticleEditSummary("1_board", "a", &ArticleEditSummary{}, 4) })
	add("UpdateArticleContentInfo: new", func() error { return UpdateArticleContentInfo("1_board", "e", &ArticleContentInfo{}) })
	add("UpdateArticleContentInfo", func() error {
		return UpdateArticleContentInfo("1_board", "a", &ArticleContentInfo{ContentID: "c", ContentUpdateNanoTS: 7})
	})
	add("UpdateArticleContentInfo: older", func() error {
		return UpdateArticleContentInfo("1_board", "a", &ArticleContentInfo{ContentUpdateNanoTS: 7})
	})
	add("GetArticleContentInfo", func() error { _, err := GetArticleContentInfo("1_board", "a", false); return err })
	add("GetArticleContentInfo: content", func() error { _, err := GetArticleContentInfo("1_board", "a", true); return err })
	add("UpdateArticleContentMTime", func() error { return UpdateArticleContentMTime("1_board", "a", 8) })
	add("GetArticleContentMTime", func() error { _, err := GetArticleContentMTime("1_board", "a"); return err })
	add("UpdateArticleFirstComments", func() error {
		return UpdateArticleFirstComments(&ArticleFirstComments{BBoardID: "1_board", ArticleID: "a", FirstCommentsUpdateNanoTS: 9})
	})
	add("UpdateArticleComments", func() error {
		return UpdateArticleComments(&ArticleComments{BBoardID: "1_board", ArticleID: "a", CommentsUpdateNanoTS: 10})
	})
	add("UpdateArticleCommentsByArticleID", func() error { return UpdateArticleCommentsByArticleID("1_board", "a", 11) })
	add("UpdateArticleRank", func() error { _, err := UpdateArticleRank("1_board", "a", -3, 12); return err })
	add("UpdateArticleRank: unknown", func() error { _, err := UpdateArticleRank("1_board", "unknown", 1, 12); return err })

	add("GetArticleDetailSummary", func() error { _, err := GetArticleDetailSummary("1_board", "a"); return err })
	add("GetArticleDetailSummaries", func() error { _, err := GetArticleDetailSummaries("1_board", "", false, 0, false); return err })
	add("GetArticleDetailSummaries: from", func() error { _, err := GetArticleDetailSummaries("1_board", "5@d", false, 2, true); return err })
	add("GetArticleDetailSummaries: descending", func() error { _, err := GetArticleDetailSummaries("1_board", "5@d", true, 3, false); return err })
	add("GetArticleNCommentsByArticleIDs", func() error { _, err := GetArticleNCommentsByArticleIDs("1_board", ids); return err })
	add("GetArticlePermInfo", func() error { _, err := GetArticlePermInfo("1_board", "a"); return err })
	add("GetArticlesPermInfo", func() error { _, err := GetArticlesPermInfo("1_board", ids); return err })
	add("GetArticleSummary", func() error { _, err := GetArticleSummary("1_board", "a"); return err })
	add("GetArticleSummaryWithRegex", func() error { _, err := GetArticleSummaryWithRegex("1_board", "a"); return err })
	add("GetArticleSummariesByBoardArticleIDs", func() error {
		_, err := GetArticleSummariesByBoardArticleIDs([]types.BoardArticleID{"1_board:a"})
		return err
	})
	add("GetArticleSummariesByOwnerID", func() error { _, err := GetArticleSummariesByOwnerID("SYSOP", 0, false, 4); return err })
	add("GetArticleSummariesByOwnerID: from", func() error { _, err := GetArticleSummariesByOwnerID("SYSOP", 5, false, 0); return err })
	add("GetArticleSummariesByOwnerID: descending", func() error { _, err := GetArticleSummariesByOwnerID("SYSOP", 5, true, 4); return err })
	add("GetBottomArticleSummaries", func() error { _, err := GetBottomArticleSummaries("1_board"); return err })
	add("GetArticleSummaries", func() error { _, err := GetArticleSummaries("1_board", "", true, 5); return err })
	add("GetArticleSummaries: from", func() error { _, err := GetArticleSummaries("1_board", "5@d", false, 5); return err })
	add("GetArticleSummaries: descending", func() error { _, err := GetArticleSummaries("1_board", "5@d", true, 5); return err })
	byRegex := func(name string, keywords []string, createNanoTS types.NanoTS, articleID bbs.ArticleID, descending bool, limit int) {
		add("GetArticleSummariesByRegex: "+name, func() error {
			_, _, err := GetArticleSummariesByRegex("1_board", keywords, createNanoTS, articleID, descending, limit)
			return err
		})
	}
	byRegex("no keyword", nil, 0, "", false, 1)
	byRegex("limit 0", []string{"x"}, 0, "", false, 0)
	byRegex("special characters", []string{"^.*$", "a(b"}, 0, "", false, 2)
	byRegex("long keywords", []string{"一二三四五六", "", "1234567"}, 6, "a", false, 2)
	byRegex("descending", []string{"x"}, 6, "a", true, 2)
	byRegex("ab", []string{"ab"}, 0, "", true, 1)
	add("UpdateArticleSummaryWithRegexes: same words", func() error {
		summaries := []*ArticleSummaryWithRegex{}
		for i := range 4 {
			articleID := bbs.ArticleID("w" + strconv.Itoa(i))
			summaries = append(summaries, &ArticleSummaryWithRegex{BBoardID: "1_board", ArticleID: articleID, TitleRegex: []string{"一二三四五"}, CreateTime: types.NanoTS(i/2 + 7)})
		}
		return UpdateArticleSummaryWithRegexes(summaries, 1)
	})
	byRegex("rounds", []string{"一二三四五六"}, 0, "", false, 1)
	byRegex("descending rounds", []string{"一二三四五六"}, 0, "", true, 1)
	add("ResetArticleIsBottom", func() error { return ResetArticleIsBottom("1_board") })
	add("DeleteArticles", func() error { return DeleteArticles("1_board", ids, 20) })
	add("DeleteArticles: nil", func() error { return DeleteArticles("1_board", nil, 20) })
	add("DeleteArticlesByBoardID", func() error { return DeleteArticlesByBoardID("1_board", 21) })

	add("UpdateComments: none", func() error { return UpdateComments(nil, 1) })
	add("UpdateComments: two blocks", func() error { return UpdateComments(rustNumberedComments(MAX_COMMENT_BLOCK+1), 1) })
	add("UpdateComments: two blocks again", func() error { return UpdateComments(rustNumberedComments(MAX_COMMENT_BLOCK+1), 1) })
	add("UpdateComments: one is new", func() error {
		return UpdateComments([]*Comment{{BBoardID: "1_board", ArticleID: "a", CommentID: "new"}, {BBoardID: "1_board", ArticleID: "a", CommentID: "1", UpdateNanoTS: 2}}, 2)
	})
	add("GetCommentMapByCommentIDs", func() error {
		_, err := GetCommentMapByCommentIDs("1_board", "unknown", []types.CommentID{"1", "2"})
		return err
	})
	add("GetComments", func() error { _, err := GetComments("1_board", "a", 0, "1", false, 3); return err })
	add("GetComments: from", func() error { _, err := GetComments("1_board", "a", 1, "1", false, 0); return err })
	add("GetComments: descending", func() error { _, err := GetComments("1_board", "a", 1, "1", true, 3); return err })
	add("CountComments", func() error { _, err := CountComments("1_board", "a"); return err })
	add("GetAllCommentDBCSs", func() error { _, err := GetAllCommentDBCSs("1_board", "a"); return err })
	add("GetAllCommentMD5s", func() error { _, err := GetAllCommentMD5s("1_board", "a"); return err })
	add("GetCommentSortTimeMapByCommentIDs", func() error {
		_, err := GetCommentSortTimeMapByCommentIDs("1_board", "a", []types.CommentID{"1"})
		return err
	})
	add("GetCommentSummaries", func() error { _, err := GetCommentSummaries("1_board", "a", 1, 2); return err })
	add("GetBasicCommentSummariesByOwnerID", func() error { _, err := GetBasicCommentSummariesByOwnerID("SYSOP", 0, false, 3); return err })
	add("GetBasicCommentSummariesByOwnerID: from", func() error { _, err := GetBasicCommentSummariesByOwnerID("SYSOP", 1, false, 3); return err })
	add("GetBasicCommentSummariesByOwnerID: descending", func() error { _, err := GetBasicCommentSummariesByOwnerID("SYSOP", 1, true, 3); return err })
	add("UpdateCommentSummaries: none", func() error { return UpdateCommentSummaries("1_board", "a", nil, 3) })
	add("UpdateCommentSummaries: two blocks", func() error {
		return UpdateCommentSummaries("1_board", "a", rustNumberedCommentSummaries(MAX_COMMENT_SUMMARY_BLOCK+1), 3)
	})
	add("RemoveCommentIDs: none", func() error { return RemoveCommentIDs("1_board", "a", nil, 4, "reason") })
	add("RemoveCommentIDs", func() error { return RemoveCommentIDs("1_board", "a", []types.CommentID{"1", "2"}, 4, "reason") })
	add("RecoverCommentIDs: none", func() error { return RecoverCommentIDs(nil) })
	add("RecoverCommentIDs", func() error {
		return RecoverCommentIDs([]*CommentQuery{{BBoardID: "1_board", ArticleID: "a", CommentID: "1"}, {BBoardID: "1_board", ArticleID: "a", CommentID: "2"}})
	})
	add("DeleteCommentsByArticles", func() error { return DeleteCommentsByArticles("1_board", ids, 5) })

	add("UpdateContentBlocks: none", func() error { return UpdateContentBlocks(nil, 1) })
	add("UpdateContentBlocks: two blocks", func() error { return UpdateContentBlocks(rustNumberedContentBlocks(MAX_CONTENT_BLOCK+1, 1), 1) })
	add("UpdateContentBlocks: two blocks again", func() error { return UpdateContentBlocks(rustNumberedContentBlocks(MAX_CONTENT_BLOCK+1, 1), 1) })
	add("UpdateContentBlocks", func() error { return UpdateContentBlocks(rustNumberedContentBlocks(1, 2), 2) })
	add("GetContentBlock", func() error { _, err := GetContentBlock("1_board", "a", "c", 1); return err })
	add("GetContentBlock: unknown", func() error { _, err := GetContentBlock("1_board", "a", "c", 100); return err })
	add("GetContentBlocks", func() error { _, err := GetContentBlocks("1_board", "a", "c", 1, 2); return err })
	add("GetAllContentBlocks", func() error { _, err := GetAllContentBlocks("1_board", "a", "c"); return err })
	add("UpdateManContentBlocks", func() error { return UpdateManContentBlocks(rustNumberedContentBlocks(1, 1), 1) })
	add("GetManContentBlock", func() error { _, err := GetManContentBlock("1_board", "a", "c", 0); return err })
	add("GetManContentBlocks", func() error { _, err := GetManContentBlocks("1_board", "a", "c", 1, 2); return err })
	add("GetAllManContentBlocks", func() error { _, err := GetAllManContentBlocks("1_board", "a", "c"); return err })

	manID := types.ManArticleID("D1/M.1234567890.A.ABC")
	add("UpdateManArticleSummaries: none", func() error { return UpdateManArticleSummaries(nil, 1) })
	add("UpdateManArticleSummaries: new", func() error { return UpdateManArticleSummaries(rustManSummaries(1, 1), 1) })
	add("UpdateManArticleSummaries: one is new", func() error { return UpdateManArticleSummaries(rustManSummaries(2, 2), 2) })
	add("UpdateManArticleContentInfo: new", func() error { return UpdateManArticleContentInfo("1_board", "new", &ManArticleContentInfo{}) })
	add("UpdateManArticleContentInfo", func() error {
		return UpdateManArticleContentInfo("1_board", manID, &ManArticleContentInfo{ContentID: "c", ContentUpdateNanoTS: 3})
	})
	add("GetManArticleContentInfo", func() error { _, err := GetManArticleContentInfo("1_board", manID, false); return err })
	add("GetManArticleContentInfo: content", func() error { _, err := GetManArticleContentInfo("1_board", manID, true); return err })
	add("UpdateManArticleContentMTime", func() error { return UpdateManArticleContentMTime("1_board", manID, 4) })
	add("GetManArticleContentMTime", func() error { _, err := GetManArticleContentMTime("1_board", manID); return err })
	add("GetManArticleDetailSummary", func() error { _, err := GetManArticleDetailSummary("1_board", manID); return err })
	add("GetManArticleDetailSummaries", func() error { _, err := GetManArticleDetailSummaries("1_board", "D1"); return err })
	add("GetManArticleSummaries", func() error { _, err := GetManArticleSummaries("1_board", "D1"); return err })
	add("RemoveManArticleSummaries", func() error { return RemoveManArticleSummaries("1_board", "D1", 1) })

	add("UpdateRank: new", func() error { _, err := UpdateRank("1_board", "a", "SYSOP", 1, 1); return err })
	add("UpdateRank", func() error { _, err := UpdateRank("1_board", "a", "SYSOP", -1, 2); return err })
	add("UpdateRank: older", func() error { _, err := UpdateRank("1_board", "a", "SYSOP", 1, 2); return err })
	add("SumRank", func() error { _, err := SumRank("1_board", "a"); return err })
	add("SumRankByBoardID", func() error { _, err := SumRankByBoardID("1_board", nil); return err })
	add("SumRankByBoardID: no article", func() error { _, err := SumRankByBoardID("1_board", []bbs.ArticleID{}); return err })
	add("SumRankByBoardID: articles", func() error { _, err := SumRankByBoardID("1_board", ids); return err })
	add("DeleteRanks", func() error { return DeleteRanks("1_board", ids, 3) })
	add("FindUserArticles", func() error { _, err := FindUserArticles("SYSOP", "1_board", ids); return err })
	return calls
}

// writeRustCommands writes the error of each call and the commands that MongoDB executed for it,
// one per line.
func writeRustCommands(t *testing.T, database *mongo.Database) {
	rustProfile(t, database)
	text := bytes.NewBufferString("[\n")
	for i, call := range rustCalls() {
		result := ""
		if err := call.run(); err != nil {
			result = err.Error()
		}
		executed := rustProfile(t, database)
		if i > 0 {
			text.WriteString(",\n")
		}
		line, err := bson.MarshalExtJSON(bson.D{{Key: "name", Value: call.name}, {Key: "error", Value: result}, {Key: "executed", Value: executed}}, true, false)
		require.NoError(t, err)
		text.Write(line)
	}
	text.WriteString("\n]")
	writeRustFile(t, "article_commands.json", text.Bytes())
	require.NoError(t, database.RunCommand(context.Background(), bson.D{{Key: "profile", Value: 0}}).Err())
}
