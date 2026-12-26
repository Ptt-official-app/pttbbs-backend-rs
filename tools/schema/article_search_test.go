package schema

import (
	"fmt"
	"strings"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
)

// writeRustSearches writes what GetArticleSummariesByRegex finds and executes. On every board, all
// 60 titles match the 5-gram of the keyword, and some contain the whole keyword, so a small limit
// needs more rounds than one search may have.
func writeRustSearches(t *testing.T, database *mongo.Database) {
	validOf := map[bbs.BBoardID]func(i int) bool{
		"1_clusters": func(i int) bool { return i%7 < 3 },
		"2_sparse":   func(i int) bool { return i%20 == 0 },
		"3_dense":    func(i int) bool { return i%2 == 0 },
		"4_none":     func(int) bool { return false },
	}
	boards := []bbs.BBoardID{"1_clusters", "2_sparse", "3_dense", "4_none"}
	articles := []*ArticleSummaryWithRegex{}
	articlesOf := map[bbs.BBoardID][]*ArticleSummaryWithRegex{}
	for _, board := range boards {
		for i := range 60 {
			title := "aaaaab invalid aaaaa"
			if validOf[board](i) {
				title = "aaaaaa valid"
			}
			articleID := bbs.ArticleID(fmt.Sprintf("a%02d", i))
			// Three articles have the same time.
			createTime := i/3 + 1
			articlesOf[board] = append(articlesOf[board], &ArticleSummaryWithRegex{
				BBoardID: board, ArticleID: articleID, BoardArticleID: types.ToBoardArticleID(board, articleID),
				Title: title, TitleRegex: articleTitleToTitleRegex(title),
				CreateTime: types.NanoTS(createTime), Idx: fmt.Sprintf("%d@%s", createTime, articleID), UpdateNanoTS: 1,
			})
		}
		articles = append(articles, articlesOf[board]...)
	}
	require.NoError(t, UpdateArticleSummaryWithRegexes(articles, 1))

	rustProfile(t, database)
	searches := bson.A{}
	search := func(board bbs.BBoardID, keywords []string, start int, descending bool, limit int) {
		createNanoTS, articleID := types.NanoTS(0), bbs.ArticleID("")
		if start >= 0 {
			createNanoTS, articleID = articlesOf[board][start].CreateTime, articlesOf[board][start].ArticleID
		}
		result, nextIdx, err := GetArticleSummariesByRegex(board, keywords, createNanoTS, articleID, descending, limit)
		require.NoError(t, err)
		var articleIDs []string
		if result != nil {
			articleIDs = []string{}
		}
		for _, each := range result {
			articleIDs = append(articleIDs, string(each.ArticleID))
		}
		searches = append(searches, bson.D{
			{Key: "name", Value: fmt.Sprintf("%s [%s] from %d, descending: %v, limit: %d", board, strings.Join(keywords, ","), start, descending, limit)},
			{Key: "bid", Value: board}, {Key: "keywords", Value: keywords}, {Key: "create_nano_ts", Value: createNanoTS}, {Key: "aid", Value: articleID},
			{Key: "descending", Value: descending}, {Key: "limit", Value: limit},
			{Key: "article_ids", Value: articleIDs}, {Key: "next_idx", Value: nextIdx}, {Key: "executed", Value: rustProfile(t, database)},
		})
	}
	for _, descending := range []bool{false, true} {
		for _, board := range boards {
			for _, start := range []int{-1, 31} {
				for _, limit := range []int{-2, -1, 0, 1, 2, 3, 5, 6} {
					search(board, []string{"aaaaaa"}, start, descending, limit)
				}
			}
		}
		// Nothing is dropped after it is read.
		search("1_clusters", []string{"aaaaa"}, -1, descending, 4)
		search("unknown", []string{"aaaaaa"}, -1, descending, 4)
	}
	require.NoError(t, database.RunCommand(t.Context(), bson.D{{Key: "profile", Value: 0}}).Err())

	raw, err := bson.Marshal(bson.D{{Key: "articles", Value: articles}, {Key: "searches", Value: searches}})
	require.NoError(t, err)
	writeRustBSON(t, "article_searches.bson", raw)
}
