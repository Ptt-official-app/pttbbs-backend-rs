package schema

import (
	"math/rand"
	"reflect"
	"strings"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	ptttypes "github.com/Ptt-official-app/go-pttbbs/types"
	"github.com/Ptt-official-app/pttbbs-backend/boardd"
	"github.com/Ptt-official-app/pttbbs-backend/mand"
	"github.com/Ptt-official-app/pttbbs-backend/mockhttp"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

const rustRandomCases = 150

// writeRustTestcases writes the variables of the tests that are too large to copy, and the summaries of
// the articles that the mocked backend answers with.
func writeRustTestcases(t *testing.T) {
	initTest11()
	generalSummaries := []*ArticleSummary{}
	generalWithRegexes := []*ArticleSummaryWithRegex{}
	for _, each := range mockhttp.LoadGeneralArticles(nil).Articles {
		generalSummaries = append(generalSummaries, NewArticleSummary(each, 0))
		generalWithRegexes = append(generalWithRegexes, NewArticleSummaryWithRegex(each, 0, false))
	}
	raw, err := bson.Marshal(bson.D{
		{Key: "testComments0", Value: testComments0},
		{Key: "testComments1", Value: testComments1},
		{Key: "testReply0", Value: testReply0},
		{Key: "testExpectedReply0", Value: testExpectedReply0},
		{Key: "testReply1", Value: testReply1},
		{Key: "testExpectedReply1", Value: testExpectedReply1},
		{Key: "testCommentSummaries0", Value: testCommentSummaries0},
		{Key: "testContent11Utf8", Value: testContent11Utf8},
		{Key: "testUserFavorites0", Value: testUserFavorites0},
		{Key: "testUserFavorites1", Value: testUserFavorites1},
		{Key: "generalSummaries", Value: generalSummaries},
		{Key: "generalWithRegexes", Value: generalWithRegexes},
	})
	require.NoError(t, err)
	writeRustBSON(t, "testcases.bson", raw)
}

func rustPick(random *rand.Rand, items []string, n int) string {
	text := strings.Builder{}
	for range random.Intn(n + 1) {
		text.WriteString(items[random.Intn(len(items))])
	}
	return text.String()
}

func rustTitles(random *rand.Rand) []string {
	titles := []string{
		"", " ", "Re:", "re:Fw:", " RE:rE: fw:FW: ", "[轉錄]", "[轉錄][轉錄]Re:", "Re :abc", "Re：全形", "[轉錄 ]標題", "[轉錄",
		"[]標題", "[1234", "[1234]", "[1234] ", "[ ab ]標題", "[    ]標題", "[123一]標題", "[一二]", "[一二三]標題", "[一2三]標題",
		"[é1]é", "[éé]é", "[😀😀]😀", "[ab\u3000]標題", "\u3000[閒聊]\u3000標題\u3000", "\u0085Re:\u00a0標題\u2028", "\u200b標題",
		"\ufeffRe:標題", "\x00標題\x00", "\tRe:\n[問題]\r\n標題\v\f", "[閒聊]Re: 標題", "\u212ae:標題", "ＲＥ:標題", "e\u0301e\u0301",
		"^.*$ (a|b)+ \\d {1} [a-z]", "👨‍👩‍👧‍👦家庭",
	}
	prefixes := []string{"Re:", "RE:", "re:", "Fw:", "fW:", "[轉錄]", " ", "\u3000", "\t"}
	bodies := []string{"[", "]", "[閒聊]", "[NBA ]", "a", "1", " ", "\u3000", "é", "一", "標題", "😀", "Re:", "Fw:", "[轉錄]", "\u0301", "."}
	for range rustRandomCases {
		title := rustPick(random, prefixes, 4)
		if random.Intn(10) > 0 {
			title += rustPick(random, bodies, 8) + "結尾"
		}
		titles = append(titles, title)
	}
	return titles
}

func rustBig5(random *rand.Rand) []byte {
	fragments := []string{"[\xb0\xdd\xc3D]", "\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3", "abc", " ", "\xa4", "\xff\xfd", "\xa1@", "\x80\x80", "\x1b[1m", "\x00", "\xf9\xd6"}
	return []byte(rustPick(random, fragments, 6))
}

func rustInt(random *rand.Rand) int64 {
	edges := []int64{0, 1, -1, 1 << 31, 1<<31 - 1, -1 << 31, 1<<63 - 1, -1 << 63, 1234567890}
	if random.Intn(2) == 0 {
		return edges[random.Intn(len(edges))]
	}
	return int64(random.Uint64())
}

func rustRandomContent(random *rand.Rand) (content [][]*types.Rune) {
	texts := []string{"", "", "", " ", "\t", "\r", " \t\r", "a ", "a\t\r", "\u3000", "標題\r ", "\xa4\r", "\r\r\xe6", "\x00 "}
	for range random.Intn(6) {
		var line []*types.Rune
		for range random.Intn(4) {
			line = append(line, &types.Rune{Utf8: texts[random.Intn(len(texts))], Big5: []byte("a")})
		}
		if line == nil && random.Intn(2) == 0 {
			line = []*types.Rune{}
		}
		content = append(content, line)
	}
	return content
}

// writeRustCases writes the results of the functions that do not use a database.
func writeRustCases(t *testing.T) {
	random := rand.New(rand.NewSource(1))
	cases := bson.D{}

	parsed := bson.A{}
	titles := rustTitles(random)
	for _, title := range titles {
		subjectType, withClass := parseSubjectEx(title)
		theClass, realTitle := parseTitle(title)
		parsed = append(parsed, bson.D{
			{Key: "title", Value: title}, {Key: "subject_type", Value: subjectType}, {Key: "with_class", Value: withClass},
			{Key: "class", Value: theClass}, {Key: "real_title", Value: realTitle}, {Key: "regex", Value: articleTitleToTitleRegex(title)},
		})
	}
	cases = append(cases, bson.E{Key: "titles", Value: parsed})

	searches := bson.A{}
	for i, title := range titles {
		keywords := []string{}
		for range random.Intn(4) {
			keyword := []rune(titles[random.Intn(len(titles))])
			if random.Intn(2) == 0 {
				keyword = []rune(title)
			}
			start := random.Intn(len(keyword) + 1)
			keywords = append(keywords, string(keyword[start:min(len(keyword), start+random.Intn(9))]))
		}
		runeList := [][]rune{}
		for _, keyword := range keywords {
			runeList = append(runeList, []rune(keyword))
		}
		firstPattern, patternList := getArticleSummariesByRegexPatternList("1_board", runeList)
		createNanoTS := types.NanoTS(rustInt(random))
		descending := i%2 == 0
		query, err := bson.Marshal(getArticleSummariesByRegexSetQuery("1_board", firstPattern, patternList, createNanoTS, "a", descending))
		require.NoError(t, err)
		orderedQuery := bson.D{}
		require.NoError(t, bson.Unmarshal(query, &orderedQuery))
		searches = append(searches, bson.D{
			{Key: "title", Value: title}, {Key: "keywords", Value: keywords}, {Key: "create_nano_ts", Value: createNanoTS}, {Key: "descending", Value: descending},
			{Key: "is_to_validate", Value: getArticleSummariesByRegexIsToValidate(runeList)},
			{Key: "is_valid", Value: getArticleSummariesByRegexIsValidTitle(title, keywords, runeList)},
			{Key: "first_pattern", Value: firstPattern},
			{Key: "query", Value: withSortedKeys(orderedQuery)},
		})
	}
	cases = append(cases, bson.E{Key: "searches", Value: searches})

	posts := bson.A{}
	filenames := []string{"M.1608388506.A.85D", "G.1234567890.A.000", "M.0000000001.A.FFF", "M.9999999999.A.ABC", "M.1234567890.B", "M.abcdefghij.A.ABC", "", "M.1234567890.A.ABCDEFGHIJKLMNOPQRSTUVW", "M.1234567890.A.XYZ", "M.+123456789.A.ABC"}
	for i, title := range titles {
		post := &boardd.Post{
			Filename: filenames[i%len(filenames)], Title: title, ModifiedNsec: rustInt(random), NumRecommends: int32(rustInt(random)),
			Owner: "SYSOP", Filemode: int32(rustInt(random)),
		}
		posts = append(posts, bson.D{
			{Key: "filename", Value: post.Filename}, {Key: "title", Value: title}, {Key: "modified_nsec", Value: post.ModifiedNsec},
			{Key: "num_recommends", Value: post.NumRecommends}, {Key: "filemode", Value: post.Filemode},
			{Key: "summary", Value: NewArticleSummaryWithRegexFromPBArticle("1_board", post, 5, i%2 == 0)},
		})
	}
	cases = append(cases, bson.E{Key: "posts", Value: posts})

	summaries := bson.A{}
	for i := range rustRandomCases {
		each := &bbs.ArticleSummary{
			BBoardID: "1_board", ArticleID: "a", IsDeleted: i%3 == 0, CreateTime: ptttypes.Time4(rustInt(random)), MTime: ptttypes.Time4(rustInt(random)),
			Recommend: int8(rustInt(random)), Owner: "SYSOP", FullTitle: rustBig5(random), Money: int32(rustInt(random)), Filemode: ptttype.FileMode(rustInt(random)),
			Class: rustBig5(random), Idx: "idx", RealTitle: rustBig5(random), SubjectType: ptttype.SubjectType(random.Intn(5)),
		}
		summaries = append(summaries, bson.D{
			{Key: "create_time", Value: int32(each.CreateTime)}, {Key: "mtime", Value: int32(each.MTime)}, {Key: "is_deleted", Value: each.IsDeleted},
			{Key: "recommend", Value: int32(each.Recommend)}, {Key: "money", Value: each.Money}, {Key: "filemode", Value: int32(each.Filemode)},
			{Key: "full_title", Value: each.FullTitle}, {Key: "class", Value: each.Class}, {Key: "real_title", Value: each.RealTitle}, {Key: "subject_type", Value: each.SubjectType},
			{Key: "summary", Value: NewArticleSummary(each, 5)},
			{Key: "with_regex", Value: NewArticleSummaryWithRegex(each, 6, i%2 == 0)},
			{Key: "edit", Value: NewArticleEditSummary(7, each.RealTitle, each.FullTitle, each.Class, 8)},
		})
	}
	cases = append(cases, bson.E{Key: "summaries", Value: summaries})

	entries := bson.A{}
	for i, path := range []string{"M.1234567890.A.ABC", "D1", "D1/D2/M.1234567890.A.ABC", "D1/x", "x/M.1234567890.A.ABC", "x/M.123", "M.abcdefghij", "M.-123456789", "/", "x/", "xx9999999999"} {
		entries = append(entries, bson.D{
			{Key: "path", Value: path},
			{Key: "summary", Value: NewManArticleSummaryFromPB(&mand.Entry{Path: path, Title: "標題", IsDir: i%2 == 0}, "1_board", "D1", 9, i)},
		})
	}
	cases = append(cases, bson.E{Key: "entries", Value: entries})

	comments := bson.A{}
	for i := range rustRandomCases {
		each := &Comment{TheType: ptttype.CommentType(i % 8), CommentID: []types.CommentID{"", "id", "id:R", ":R", "R"}[random.Intn(5)], MD5: "md5"}
		each.Content = rustRandomContent(random)
		before, err := bson.Marshal(each)
		require.NoError(t, err)
		sortTime := types.NanoTS(rustInt(random))
		each.CleanReply()
		cleaned, err := bson.Marshal(each)
		require.NoError(t, err)
		each.CleanComment()
		each.SetSortTime(sortTime)
		comments = append(comments, bson.D{
			{Key: "comment", Value: bson.Raw(before)}, {Key: "sort_time", Value: sortTime},
			{Key: "clean_reply", Value: bson.Raw(cleaned)}, {Key: "clean_comment", Value: each},
		})
	}
	cases = append(cases, bson.E{Key: "comments", Value: comments})

	blocks := bson.A{}
	for _, theLen := range []int{-1, 0, 1, 4, 5, 6, 100} {
		blocks = append(blocks, bson.D{{Key: "len", Value: theLen}, {Key: "block", Value: getBlock(theLen, 5)}})
	}
	cases = append(cases, bson.E{Key: "blocks", Value: blocks})

	empty := bson.D{
		{Key: "Article", Value: Article{}},
		{Key: "ArticleQuery", Value: ArticleQuery{}},
		{Key: "ArticleCreateQuery", Value: ArticleCreateQuery{}},
		{Key: "ArticleComments", Value: ArticleComments{}},
		{Key: "ArticleContentInfo", Value: ArticleContentInfo{}},
		{Key: "ArticleContentMTime", Value: ArticleContentMTime{}},
		{Key: "ArticleIsDeleted", Value: ArticleIsDeleted{}},
		{Key: "ArticleDetailSummary", Value: ArticleDetailSummary{}},
		{Key: "ArticleEditSummary", Value: ArticleEditSummary{}},
		{Key: "ArticleFirstComments", Value: ArticleFirstComments{}},
		{Key: "ArticleNComments", Value: ArticleNComments{}},
		{Key: "ArticlePermInfo", Value: ArticlePermInfo{}},
		{Key: "ArticleRank", Value: ArticleRank{}},
		{Key: "ArticleSummary", Value: ArticleSummary{}},
		{Key: "ArticleSummaryWithRegex", Value: ArticleSummaryWithRegex{}},
		{Key: "Comment", Value: Comment{}},
		{Key: "CommentQuery", Value: CommentQuery{}},
		{Key: "CommentArticleQuery", Value: CommentArticleQuery{}},
		{Key: "CommentDBCS", Value: CommentDBCS{}},
		{Key: "CommentIsDeleted", Value: CommentIsDeleted{}},
		{Key: "CommentMD5", Value: CommentMD5{}},
		{Key: "CommentSortTime", Value: CommentSortTime{}},
		{Key: "CommentSummary", Value: CommentSummary{}},
		{Key: "ContentBlock", Value: ContentBlock{}},
		{Key: "ContentBlockQuery", Value: ContentBlockQuery{}},
		{Key: "ManArticle", Value: ManArticle{}},
		{Key: "ManArticleQuery", Value: ManArticleQuery{}},
		{Key: "ManArticleContentInfo", Value: ManArticleContentInfo{}},
		{Key: "ManArticleContentMTime", Value: ManArticleContentMTime{}},
		{Key: "ManArticleDetailSummary", Value: ManArticleDetailSummary{}},
		{Key: "ManArticleSummary", Value: ManArticleSummary{}},
		{Key: "Rank", Value: Rank{}},
		{Key: "RankAgged", Value: RankAgged{}},
		{Key: "RankIsDeleted", Value: RankIsDeleted{}},
		{Key: "UserArticle", Value: UserArticle{}},
	}
	fields := bson.D{}
	for _, each := range empty {
		tags := []string{}
		for _, field := range reflect.VisibleFields(reflect.TypeOf(each.Value)) {
			tags = append(tags, field.Name+" "+field.Tag.Get("bson"))
		}
		fields = append(fields, bson.E{Key: each.Key, Value: tags})
	}
	cases = append(cases, bson.E{Key: "empty", Value: empty}, bson.E{Key: "fields", Value: fields})

	raw, err := bson.Marshal(cases)
	require.NoError(t, err)
	writeRustBSON(t, "article_cases.bson", raw)
}
