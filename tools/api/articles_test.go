package api

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	pttbbstypes "github.com/Ptt-official-app/go-pttbbs/types"
	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/Ptt-official-app/pttbbs-backend/oidcop"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// rustArticleDB has what is stored before the requests.
type rustArticleDB struct {
	Boards       []*schema.Board        `bson:"boards"`
	Users        []*schema.UserDetail   `bson:"users"`
	UserBoards   []*schema.UserBoard    `bson:"user_boards"`
	Articles     []*schema.Article      `bson:"articles"`
	Blocks       []*schema.ContentBlock `bson:"blocks"`
	Comments     []*schema.Comment      `bson:"comments"`
	UserArticles []*schema.UserArticle  `bson:"user_articles"`
	ManArticles  []*schema.ManArticle   `bson:"man_articles"`
	ManBlocks    []*schema.ContentBlock `bson:"man_blocks"`
}

// rustArticleCase is one GET. `Reads` has the times of reading that it has changed. The body of a
// request that ends in a panic is `panic`.
type rustArticleCase struct {
	Handler  string   `bson:"handler"`
	User     string   `bson:"user"`
	IsOver18 bool     `bson:"over18"`
	IsGuests bool     `bson:"all_guest"`
	Target   string   `bson:"target"`
	Status   int      `bson:"status"`
	Body     string   `bson:"body"`
	Reads    []string `bson:"reads"`
}

const (
	rustArticleTime = 1_700_000_000
	// Content which was fetched at this time is always recent.
	rustFuture = types.NanoTS(9_000_000_000_000_000_000)
	// Every stored time but rustFuture is before it.
	rustRecent   = types.NanoTS(1_750_000_000_000_000_000)
	rustMaxPages = 8
)

var rustArticleRoutes = map[string]struct {
	route string
	wrap  gin.HandlerFunc
}{
	"articles":       {LOAD_GENERAL_ARTICLES_R, LoadGeneralArticlesWrapper},
	"bottom":         {LOAD_BOTTOM_ARTICLES_R, LoadBottomArticlesWrapper},
	"detail":         {GET_ARTICLE_R, GetArticleDetailWrapper},
	"blocks":         {GET_ARTICLE_BLOCKS_R, GetArticleBlocksWrapper},
	"comments":       {LOAD_ARTICLE_COMMENTS_R, LoadArticleCommentsWrapper},
	"manuals":        {LOAD_MAN_ARTICLES_R, LoadManArticlesWrapper},
	"manual":         {GET_MAN_ARTICLE_R, GetManArticleDetailWrapper},
	"manual blocks":  {GET_MAN_ARTICLE_BLOCKS_R, GetManArticleBlocksWrapper},
	"user articles":  {LOAD_USER_ARTICLES_R, LoadUserArticlesWrapper},
	"user comments":  {LOAD_USER_COMMENTS_R, LoadUserCommentsWrapper},
	"popular":        {LOAD_POPULAR_ARTICLES_R, LoadPopularArticlesWrapper},
	"guest articles": {LOAD_GENERAL_ARTICLES_R, LoadGeneralArticlesAllGuestWrapper},
	"guest bottom":   {LOAD_BOTTOM_ARTICLES_R, LoadBottomArticlesAllGuestWrapper},
	"guest detail":   {GET_ARTICLE_R, GetArticleDetailAllGuestWrapper},
	"guest blocks":   {GET_ARTICLE_BLOCKS_R, GetArticleBlocksAllGuestWrapper},
	"guest comments": {LOAD_ARTICLE_COMMENTS_R, LoadArticleCommentsAllGuestWrapper},
}

func rustContent(text string) [][]*types.Rune {
	return [][]*types.Rune{
		{{Utf8: text, Big5: []byte("big5"), DBCS: []byte("dbcs"), DBCSStr: "dbcs"}, {Utf8: "<&>", Color0: types.Color{Foreground: types.COLOR_FOREGROUND_RED, Background: types.COLOR_BACKGROUND_BLACK}, Color1: types.DefaultColor}},
		{},
	}
}

func rustFArticleID(time int) apitypes.FArticleID {
	return apitypes.FArticleID(fmt.Sprintf("M.%d.A.%03X", time, time%4096))
}

func rustBlocks(boardID bbs.BBoardID, articleID bbs.ArticleID, contentID types.ContentID, n int) (blocks []*schema.ContentBlock) {
	for idx := range n {
		blocks = append(blocks, &schema.ContentBlock{BBoardID: boardID, ArticleID: articleID, ContentID: contentID, Idx: idx, Content: rustContent(fmt.Sprintf("%s 第 %d 段", contentID, idx))})
	}
	return blocks
}

// addArticle stores an article with comments and with n blocks of content.
func (d *rustArticleDB) addArticle(boardID bbs.BBoardID, time int, owner bbs.UUserID, nBlocks int, comments []*schema.Comment, change func(article *schema.Article)) {
	articleID := rustFArticleID(time).ToArticleID()
	createTime := types.NanoTS(time) * 1e9
	title := fmt.Sprintf("[問卦] 標題很長的測試 %d", time%100)
	article := &schema.Article{
		BBoardID: boardID, ArticleID: articleID, BoardArticleID: types.ToBoardArticleID(boardID, articleID),
		CreateTime: createTime, MTime: createTime + 500e9, Recommend: time%7 - 3, Owner: owner,
		FullTitle: title, Title: title, TitleRegex: schema.RustTitleRegex(title), Money: time % 5, Class: "問卦", Filemode: ptttype.FILE_MARKED,
		Idx: bbs.SerializeArticleIdxStr(&bbs.ArticleSummary{ArticleID: articleID, CreateTime: pttbbstypes.Time4(time)}),
		// The time of reading is compared with those of the article, not with this one.
		UpdateNanoTS: 1, ContentMTime: createTime, ContentUpdateNanoTS: rustFuture,
		ContentMD5: "md5", ContentID: types.ContentID(fmt.Sprintf("c%d", time)), ContentPrefix: rustContent("前言"),
		IP: "192.0.2.7", Host: "測試網路", BBS: "測試站", SignatureMD5: "signature",
		NComments: len(comments), Rank: time % 3, SubjectType: ptttype.SUBJECT_NORMAL,
	}
	if change != nil {
		change(article)
	}
	d.Articles = append(d.Articles, article)
	d.Blocks = append(d.Blocks, rustBlocks(boardID, articleID, article.ContentID, nBlocks)...)
	d.addComments(boardID, articleID, createTime, comments)
}

func (d *rustArticleDB) addComments(boardID bbs.BBoardID, articleID bbs.ArticleID, createTime types.NanoTS, comments []*schema.Comment) {
	for idx, each := range comments {
		each.BBoardID, each.ArticleID = boardID, articleID
		each.CommentID = types.CommentID(fmt.Sprintf("%s:%d", articleID, idx))
		each.CreateTime = createTime + types.NanoTS(idx+1)*60e9
		each.SortTime = each.CreateTime + types.NanoTS(idx)*100
		each.Content, each.IP, each.Host = rustContent(fmt.Sprintf("推文 %d", idx)), "192.0.2.8", "別的網路"
		d.Comments = append(d.Comments, each)
	}
}

func rustComments(owners ...bbs.UUserID) (comments []*schema.Comment) {
	for idx, owner := range owners {
		comments = append(comments, &schema.Comment{Owner: owner, TheType: ptttype.CommentType(idx%4 + 1)})
	}
	return comments
}

func rustArticleData() *rustArticleDB {
	d := &rustArticleDB{}
	addBoard := func(boardID bbs.BBoardID, brdname string, attr ptttype.BrdAttr, change func(board *schema.Board)) {
		board := &schema.Board{BBoardID: boardID, Brdname: brdname, BrdAttr: attr, BMs: []bbs.UUserID{"bm"}, Title: "標題 " + brdname}
		if change != nil {
			change(board)
		}
		d.Boards = append(d.Boards, board)
		d.UserBoards = append(d.UserBoards, rustUserBoards(boardID)...)
	}
	isPopular := func(board *schema.Board) { board.IsPopular = true }
	addBoard("10_plain", "plain", 0, nil)
	addBoard("11_hidden", "hidden", ptttype.BRD_HIDE, nil)
	addBoard("12_adult", "adult", 0, func(board *schema.Board) { board.IsOver18 = true })
	addBoard("13_level", "level", 0, func(board *schema.Board) { board.Level = ptttype.PERM_BM | ptttype.PERM_LOGINOK })
	addBoard("popular", "popular", 0, isPopular)
	addBoard("unpopular", "unpopular", 0, nil)
	addBoard("black", "black", 0, isPopular)
	addBoard("white", "white", 0, nil)
	addBoard("hothidden", "hothidden", ptttype.BRD_HIDE, isPopular)
	addBoard("hotadult", "hotadult", 0, func(board *schema.Board) { board.IsPopular, board.IsOver18 = true, true })

	for _, each := range rustUsers {
		d.Users = append(d.Users, &schema.UserDetail{UserID: each.UserID, Username: string(each.UserID), Nickname: "暱稱 " + string(each.UserID), Userlevel: each.Userlevel, Over18: each.Over18})
	}

	// 1. One board with every kind of article and comment.
	comments := rustComments("adult", "writer", "bm", "writer", "adult", "writer", "guest")
	comments[2].TheType, comments[2].RefIDs = ptttype.COMMENT_TYPE_REPLY, []types.CommentID{"first", "second"}
	comments[3].IsDeleted, comments[3].DeleteReason = true, "a reason"
	comments[4].Content = nil
	time := rustArticleTime
	next := func() int { time++; return time }
	d.addArticle("10_plain", next(), "writer", 12, comments, nil)
	d.addArticle("10_plain", next(), "adult", 1, nil, func(article *schema.Article) {
		article.SubjectType, article.Title = ptttype.SUBJECT_REPLY, "標題很長的測驗"
	})
	d.addArticle("10_plain", next(), "writer", 2, rustComments("writer", "bm"), func(article *schema.Article) { article.IsDeleted = true })
	d.addArticle("10_plain", next(), "bm", 0, nil, func(article *schema.Article) { article.IsBottom, article.ContentID = true, "" })
	d.addArticle("10_plain", next(), "writer", 1, rustComments("writer"), func(article *schema.Article) {
		article.IsBottom, article.CreateTime, article.SubjectType = true, 0, ptttype.SUBJECT_FORWARD
	})
	d.addArticle("10_plain", next(), "writer", 1, nil, func(article *schema.Article) { article.IsBottom, article.IsDeleted = true, true })
	d.addArticle("10_plain", next(), "nobody", 1, rustComments("writer", "writer"), nil)
	// This is not the user "adult".
	d.addArticle("10_plain", next(), "Adult", 1, rustComments("Adult", "Writer"), nil)

	// 2. A user in readable and unreadable boards by turns.
	for range 3 {
		for _, boardID := range []bbs.BBoardID{"11_hidden", "12_adult", "13_level", "11_hidden", "10_plain"} {
			d.addArticle(boardID, next(), "writer", 1, rustComments("writer"), func(article *schema.Article) { article.IsBottom = true })
		}
	}
	d.addComments("10_plain", rustFArticleID(next()).ToArticleID(), types.NanoTS(time)*1e9, rustComments("writer"))

	for _, boardID := range []bbs.BBoardID{"popular", "unpopular", "black", "white", "hothidden", "hotadult"} {
		for range 3 {
			d.addArticle(boardID, next(), "owner", 2, rustComments("other", "other"), func(article *schema.Article) { article.IsBottom = true })
		}
	}

	// 3. What was read: long ago, at the time of the article, among the comments, and at last.
	for _, userID := range []bbs.UUserID{"adult", "sysop", "guest"} {
		for idx, article := range d.Articles {
			readAt := []types.NanoTS{0, article.CreateTime, article.CreateTime + 1, article.CreateTime + 60e9 + 50, article.MTime, article.MTime + 1}[idx%6]
			if idx%7 == 2 {
				continue
			}
			d.UserArticles = append(d.UserArticles, &schema.UserArticle{UserID: userID, BoardID: article.BBoardID, ArticleID: article.ArticleID, BoardArticleID: article.BoardArticleID, ReadUpdateNanoTS: readAt})
		}
	}

	// 4. The digest of each board.
	for _, board := range d.Boards[:4] {
		add := func(articleID types.ManArticleID, level types.ManArticleID, nBlocks int, change func(article *schema.ManArticle)) {
			createTime := types.NanoTS(next()) * 1e9
			article := &schema.ManArticle{
				BBoardID: board.BBoardID, ArticleID: articleID, LevelIdx: level, CreateTime: createTime, MTime: createTime + 1e9,
				Title: "精華 " + string(articleID), IsDir: nBlocks == 0, Idx: 100 - time%100,
				ContentMTime: createTime + 1e9, ContentMD5: "md5", ContentID: types.ContentID(fmt.Sprintf("m%d", time)), ContentUpdateNanoTS: rustFuture,
			}
			if change != nil {
				change(article)
			}
			d.ManArticles = append(d.ManArticles, article)
			d.ManBlocks = append(d.ManBlocks, rustBlocks(board.BBoardID, bbs.ArticleID(articleID), article.ContentID, nBlocks)...)
		}
		add("D001", "", 0, nil)
		add("M002", "", 7, nil)
		add("D001/M003", "D001", 1, nil)
		add("D001/M004", "D001", 1, func(article *schema.ManArticle) { article.IsDeleted = true })
	}
	return d
}

// store stores everything but the times of reading.
func (d *rustArticleDB) store(t *testing.T) {
	require.NoError(t, schema.UpdateClient(schema.NewClient(types.WEB_CLIENT_ID, types.CLIENT_TYPE_APP, nil, "localhost")))
	update := func(err error) { require.NoError(t, err) }
	for _, each := range d.Boards {
		_, err := schema.Board_c.Update(bson.M{"bid": each.BBoardID}, each)
		update(err)
	}
	for _, each := range d.Users {
		_, err := schema.User_c.Update(bson.M{"user_id": each.UserID}, each)
		update(err)
	}
	for _, each := range d.Articles {
		_, err := schema.Article_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID}, each)
		update(err)
	}
	for _, each := range d.Blocks {
		_, err := schema.ContentBlock_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID, "Cid": each.ContentID, "idx": each.Idx}, each)
		update(err)
	}
	for _, each := range d.Comments {
		_, err := schema.Comment_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID, "cid": each.CommentID}, each)
		update(err)
	}
	for _, each := range d.ManArticles {
		_, err := schema.ManArticle_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID}, each)
		update(err)
	}
	for _, each := range d.ManBlocks {
		_, err := schema.ManContentBlock_c.Update(bson.M{"bid": each.BBoardID, "aid": each.ArticleID, "Cid": each.ContentID, "idx": each.Idx}, each)
		update(err)
	}
}

// storeReads stores the times of reading again.
func (d *rustArticleDB) storeReads(t *testing.T) {
	require.NoError(t, schema.RustEmptyReads())
	for _, each := range d.UserBoards {
		_, err := schema.UserBoard_c.Update(bson.M{"user_id": each.UserID, "bid": each.BBoardID}, each)
		require.NoError(t, err)
	}
	for _, each := range d.UserArticles {
		_, err := schema.UserArticle_c.Update(bson.M{"user_id": each.UserID, "bid": each.BoardID, "aid": each.ArticleID}, each)
		require.NoError(t, err)
	}
}

func rustReadText(text string, readAt types.NanoTS) string {
	if readAt > rustRecent {
		return text + " now"
	}
	return fmt.Sprintf("%s %d", text, readAt)
}

// changedReads returns the times of reading that are not those of storeReads.
func (d *rustArticleDB) changedReads(t *testing.T) (changed []string) {
	stored := map[string]bool{}
	board := func(each *schema.UserBoard) string {
		return rustReadText(fmt.Sprintf("%s %s", each.UserID, each.BBoardID), each.ReadUpdateNanoTS)
	}
	article := func(each *schema.UserArticle) string {
		return rustReadText(fmt.Sprintf("%s %s %s %s", each.UserID, each.BoardID, each.ArticleID, each.BoardArticleID), each.ReadUpdateNanoTS)
	}
	for _, each := range d.UserBoards {
		stored[board(each)] = true
	}
	for _, each := range d.UserArticles {
		stored[article(each)] = true
	}
	userBoards, userArticles := []*schema.UserBoard{}, []*schema.UserArticle{}
	require.NoError(t, schema.UserBoard_c.Find(bson.M{}, 0, &userBoards, nil, nil))
	require.NoError(t, schema.UserArticle_c.Find(bson.M{}, 0, &userArticles, nil, nil))
	texts := []string{}
	for _, each := range userBoards {
		texts = append(texts, board(each))
	}
	for _, each := range userArticles {
		texts = append(texts, article(each))
	}
	changed = []string{}
	for _, each := range texts {
		if !stored[each] {
			changed = append(changed, each)
		}
	}
	return changed
}

type rustArticleRecorder struct {
	t      *testing.T
	db     *rustArticleDB
	tokens map[string]string
	cases  []*rustArticleCase
}

func (r *rustArticleRecorder) get(handler string, user string, isOver18 bool, target string) *rustArticleCase {
	each := &rustArticleCase{Handler: handler, User: user, IsOver18: isOver18, IsGuests: types.IS_ALL_GUEST, Target: target}
	request := httptest.NewRequest("GET", target, nil)
	if user != "guest" {
		request.Header.Add("Authorization", "Bearer "+r.tokens[user])
		request.Header.Add("X-CSRFToken", rustCSRFToken)
		request.Header.Add("Cookie", "csrftoken="+rustCSRFToken)
	}
	if isOver18 {
		request.Header.Add("Cookie", "over18=1")
	}
	router := gin.New()
	router.Use(gin.CustomRecoveryWithWriter(io.Discard, func(c *gin.Context, _ any) { c.String(500, "panic") }))
	router.GET(rustArticleRoutes[handler].route, rustArticleRoutes[handler].wrap)
	recorder := httptest.NewRecorder()
	router.ServeHTTP(recorder, request)

	each.Status, each.Body = recorder.Code, recorder.Body.String()
	each.Reads = r.db.changedReads(r.t)
	if len(each.Reads) > 0 {
		r.db.storeReads(r.t)
	}
	r.cases = append(r.cases, each)
	return each
}

// follow gets pages until there is no next one.
func (r *rustArticleRecorder) follow(handler string, user string, target string, query string) {
	startIdx := ""
	for range rustMaxPages {
		each := r.get(handler, user, true, target+"?"+query+"&start_idx="+url.QueryEscape(startIdx))
		result := &struct {
			NextIdx string `json:"next_idx"`
		}{}
		require.NoError(r.t, json.Unmarshal([]byte(each.Body), result))
		if result.NextIdx == "" {
			return
		}
		startIdx = result.NextIdx
	}
}

func (r *rustArticleRecorder) recordBoards(prefix string, brdnames []string, users []string, articlesOf map[string][]string) {
	for _, brdname := range brdnames {
		board := "/board/" + brdname
		articleIDs := articlesOf[brdname]
		if len(articleIDs) == 0 {
			articleIDs = []string{string(rustFArticleID(1))}
		}
		for _, user := range users {
			for _, isOver18 := range []bool{true, false} {
				if !isOver18 && !strings.Contains(brdname, "adult") {
					continue
				}
				r.get(prefix+"articles", user, isOver18, board+"/articles?limit=3")
				r.get(prefix+"articles", user, isOver18, board+"/articles?limit=2&title="+url.QueryEscape("測試"))
				r.get(prefix+"bottom", user, isOver18, board+"/articles/bottom")
				for _, articleID := range articleIDs {
					r.get(prefix+"detail", user, isOver18, board+"/article/"+articleID)
					r.get(prefix+"blocks", user, isOver18, board+"/articleblocks/"+articleID+"?limit=1")
					r.get(prefix+"comments", user, isOver18, board+"/article/"+articleID+"/comments?limit=2")
				}
				r.get(prefix+"comments", user, isOver18, board+"/article/"+string(rustFArticleID(2))+"/comments")
				if prefix != "" {
					continue
				}
				r.get("manuals", user, isOver18, board+"/manuals")
				r.get("manuals", user, isOver18, board+"/manuals?level_idx=D001")
				for _, articleID := range []string{"M002", "D001", "D001/M003", "D001/M004", "missing"} {
					r.get("manual", user, isOver18, board+"/manual/"+articleID)
					r.get("manual blocks", user, isOver18, board+"/manualblocks/"+articleID+"?limit=2")
				}
			}
		}
	}
}

// recordPages gets every page, and sends queries that are not valid.
func (r *rustArticleRecorder) recordPages(article string) {
	board := "/board/plain"
	keyword := func(keywords string) string { return "&title=" + url.QueryEscape(keywords) }
	for _, isDescending := range []bool{true, false} {
		for _, limit := range []int{1, 3, 200} {
			query := fmt.Sprintf("limit=%d&desc=%v", limit, isDescending)
			r.follow("articles", "adult", board+"/articles", query)
			for _, keywords := range []string{"標題很長的測驗", "測試 問卦", "沒有"} {
				r.follow("articles", "adult", board+"/articles", query+keyword(keywords))
			}
			r.follow("comments", "adult", board+"/article/"+article+"/comments", query)
			for _, user := range []string{"guest", "child", "friend", "adult", "sysop"} {
				if limit == 1 && user != "adult" {
					continue
				}
				r.follow("user articles", user, "/user/writer/articles", query)
				r.follow("user comments", user, "/user/writer/comments", query)
			}
		}
	}
	for _, limit := range []int{1, 5, 12} {
		r.follow("blocks", "adult", board+"/articleblocks/"+article, fmt.Sprintf("limit=%d", limit))
		r.follow("manual blocks", "adult", board+"/manualblocks/M002", fmt.Sprintf("limit=%d", limit))
	}

	targets := map[string]string{
		"articles": board + "/articles", "comments": board + "/article/" + article + "/comments", "blocks": board + "/articleblocks/" + article,
		"manual blocks": board + "/manualblocks/M002", "user articles": "/user/writer/articles", "user comments": "/user/writer/comments", "popular": "/articles/popular",
	}
	startIdxs := []string{
		"x", "@", "1@", "1@2@3", "1700000003@x", "1700000003@1VrooM00", "99999999999999999999@x", "-1@x", "c#1700000100000000000@x", "a#1700000100000000000@x", "c#x", "#", "##",
		"1700000100000000000@x", "x^1", "^", "x^", "x^y", "^1", "x^-1", "x^1^2", "c1700000001^3", "m1700000043^3", "c1700000001^99999999999999999999",
	}
	for _, handler := range []string{"articles", "comments", "blocks", "manual blocks", "user articles", "user comments", "popular"} {
		target := targets[handler]
		r.get(handler, "adult", true, target)
		for _, query := range []string{"limit=-1", "limit=0", "limit=200", "limit=201", "limit=4611686018427387904", "limit=x", "limit=", "desc=x", "desc=", "a=%zz"} {
			r.get(handler, "adult", true, target+"?"+query)
			if handler == "articles" {
				r.get(handler, "adult", true, target+"?"+query+keyword("測試"))
			}
		}
		for _, startIdx := range startIdxs {
			query := "?limit=2&start_idx=" + url.QueryEscape(startIdx)
			r.get(handler, "adult", true, target+query)
			if handler == "articles" {
				r.get(handler, "adult", true, target+query+keyword("測試"))
			}
		}
	}
	for _, keywords := range []string{strings.Repeat("測試 ", 9) + "測試", strings.Repeat("測試 ", 10) + "測試", strings.Repeat(" ", 20) + "測試", " ", ".*", "(", "[問卦]"} {
		r.get("articles", "adult", true, board+"/articles?limit=1"+keyword(keywords))
	}
	for _, owner := range []string{"nobody", "missing", "bm"} {
		r.get("user articles", "adult", true, "/user/"+owner+"/articles")
		r.get("user comments", "adult", true, "/user/"+owner+"/comments")
	}
}

// TestRustArticles writes the responses of the handlers that read articles.
func TestRustArticles(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)
	types.SERVICE_MODE = types.TEST

	_, err := oidcop.NewProvider()
	require.NoError(t, err)
	db := rustArticleData()
	db.store(t)
	db.storeReads(t)

	r := &rustArticleRecorder{t: t, db: db, tokens: map[string]string{}}
	for _, user := range db.Users {
		r.tokens[user.Username], _, _, err = genAccessAndRefreshTokens(t.Context(), user.Username, types.WEB_CLIENT_ID, "")
		require.NoError(t, err)
	}
	articlesOf := map[string][]string{}
	for _, article := range db.Articles {
		brdname := string(article.BBoardID[strings.Index(string(article.BBoardID), "_")+1:])
		if brdname != "plain" && len(articlesOf[brdname]) > 0 || len(articlesOf[brdname]) == 6 {
			continue
		}
		articlesOf[brdname] = append(articlesOf[brdname], string(apitypes.ToFArticleID(article.ArticleID)))
	}

	r.recordBoards("", []string{"plain"}, []string{"guest", "sysop", "adult", "bm"}, articlesOf)
	r.recordBoards("", []string{"hidden"}, []string{"guest", "child", "bm", "friend", "blocked"}, articlesOf)
	r.recordBoards("", []string{"adult"}, []string{"guest", "sysop", "adult", "child"}, articlesOf)
	r.recordBoards("", []string{"level"}, []string{"guest", "adult", "child"}, articlesOf)
	r.recordBoards("", []string{"missing"}, []string{"guest"}, articlesOf)
	r.recordPages(articlesOf["plain"][0])

	enableAllGuestMode(t)
	BRDNAME_WHITE_LIST_MAP.Store(&map[string]int{"white": 1, "missing": 1})
	BRDNAME_BLACK_LIST_MAP.Store(&map[string]bool{"black": true, "popular": false})
	brdnames := []string{"popular", "unpopular", "black", "white", "hothidden", "hotadult", "missing"}
	r.recordBoards("guest ", brdnames, []string{"guest", "sysop"}, articlesOf)
	r.follow("guest articles", "guest", "/board/popular/articles", "limit=1&desc=false")

	raw, err := bson.Marshal(bson.M{"db": db, "cases": r.cases})
	require.NoError(t, err)
	writeRustFile(t, "articles.bson", raw)
}
