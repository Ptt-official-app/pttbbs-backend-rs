package api

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/oidcop"
	"github.com/Ptt-official-app/pttbbs-backend/queue"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	redis "github.com/go-redis/redis/v8"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// rustWriteScenario is a list of requests to the handlers that write articles, comments and ranks.
// The databases have what writes_db.json has before the first one, and keep what the steps have left.
type rustWriteScenario struct {
	Name  string           `json:"name"`
	Steps []*rustWriteStep `json:"steps"`
}

type rustWriteStep struct {
	Wrapper string `json:"wrapper"`
	Target  string `json:"target"`
	Body    string `json:"body"`
	User    string `json:"user"`
	// Setup has commands of MongoDB in extended JSON.
	Setup []json.RawMessage `json:"setup"`
	// Lock is the key of a lock that somebody else holds.
	Lock    string            `json:"lock"`
	Answers []rustWriteAnswer `json:"answers"`

	// Status is 0 when the handler panics.
	Status       int                `json:"status"`
	ResponseBody string             `json:"response_body"`
	Requests     []rustWriteRequest `json:"requests"`
	// Locks are those that are left.
	Locks []string `json:"locks"`
	// Stored has the collections that have changed, with the documents that were not there before.
	Stored map[string]*rustWriteCollection `json:"stored"`
}

type rustWriteCollection struct {
	Number  int   `json:"number"`
	Changed []any `json:"changed"`
}

// rustWriteAnswer is what go-pttbbs answers. In the body, `{written}` are the lines of the content
// that it has got.
type rustWriteAnswer struct {
	Status int    `json:"status"`
	Body   string `json:"body"`
	// IsLate makes the answer come after the timeout.
	IsLate bool `json:"is_late"`
	// TakesLocks lets somebody else have the locks before the answer comes.
	TakesLocks bool `json:"takes_locks"`
}

type rustWriteRequest struct {
	Text string `json:"text"`
	// Locks are those that are held during the request, with the seconds until they end.
	Locks []string `json:"locks"`
}

var rustWriteCollections = []string{"article", "board", "comment", "content_block", "rank", "user", "user_read_article", "user_read_board"}

var rustWriteRoutes = map[string]struct {
	method  string
	route   string
	wrapper gin.HandlerFunc
}{
	"CreateArticle":    {"POST", CREATE_ARTICLE_R, CreateArticleWrapper},
	"EditArticle":      {"POST", EDIT_ARTICLE_R, EditArticleDetailWrapper},
	"CrossPost":        {"POST", CROSS_POST_R, CrossPostWrapper},
	"DeleteArticles":   {"POST", DELETE_ARTICLES_R, DeleteArticlesWrapper},
	"CreateComment":    {"POST", CREATE_COMMENT_R, CreateCommentWrapper},
	"ReplyComments":    {"POST", REPLY_COMMENTS_R, ReplyCommentsWrapper},
	"DeleteComments":   {"POST", DELETE_COMMENTS_R, DeleteCommentsWrapper},
	"CreateRank":       {"POST", CREATE_RANK_R, CreateRankWrapper},
	"GetArticleDetail": {"GET", GET_ARTICLE_R, GetArticleDetailWrapper},
	"GetArticleBlocks": {"GET", GET_ARTICLE_BLOCKS_R, GetArticleBlocksWrapper},
	"cron":             {"GET", "/cron/:bid/:aid", rustReadAsCron},
}

// rustReadAsCron reads an article in the way of the cron jobs.
func rustReadAsCron(c *gin.Context) {
	_, _, md5, _, _, _, _, _, summary, size, hash, status, err := TryGetArticleContentInfo("SYSOP", bbs.BBoardID(c.Param("bid")), bbs.ArticleID(c.Param("aid")), nil, true, false, false)
	if err != nil {
		c.String(status, "%v", err)
		return
	}
	c.String(status, "%s %d %d %d", md5, summary.CreateTime, size, hash)
}

// rustWriteTimes gives names to the times that a handler takes from the clock.
type rustWriteTimes struct {
	start time.Time
	names map[uint64]string
}

// The first are the ids that begin with a time.
var rustWriteTimePattern = regexp.MustCompile(`[A-Za-z0-9_-]{11}:|\d+`)

func (n *rustWriteTimes) name(nanoTS uint64) (name string, ok bool) {
	if nanoTS < uint64(n.start.UnixNano()) || nanoTS > uint64(time.Now().UnixNano()) {
		return "", false
	}
	if _, ok := n.names[nanoTS]; !ok {
		n.names[nanoTS] = fmt.Sprintf("{time %d}", len(n.names))
	}
	return n.names[nanoTS], true
}

func (n *rustWriteTimes) replace(text string) string {
	return rustWriteTimePattern.ReplaceAllStringFunc(text, func(found string) string {
		if id, ok := strings.CutSuffix(found, ":"); ok {
			raw, err := base64.RawURLEncoding.DecodeString(id)
			if err != nil {
				return found
			}
			if name, ok := n.name(binary.BigEndian.Uint64(raw)); ok {
				return name + ":"
			}
			return found
		}
		number, err := strconv.ParseUint(found, 10, 64)
		if err != nil {
			return found
		}
		if len(found) == 10 && number >= uint64(n.start.Unix()) && number <= uint64(time.Now().Unix()) {
			return "{seconds}"
		}
		if name, ok := n.name(number); ok {
			return name
		}
		return found
	})
}

// replaceIn replaces the times of a JSON value, in the order of its keys.
func (n *rustWriteTimes) replaceIn(value any) any {
	switch value := value.(type) {
	case string:
		return n.replace(value)
	case []any:
		for idx := range value {
			value[idx] = n.replaceIn(value[idx])
		}
	case map[string]any:
		keys := []string{}
		for key := range value {
			keys = append(keys, key)
		}
		slices.Sort(keys)
		for _, key := range keys {
			value[key] = n.replaceIn(value[key])
		}
	}
	return value
}

type rustWriteDatabase struct {
	*testing.T
	mongo *mongo.Database
	redis *redis.Client
}

func rustConnectWriteDatabase(t *testing.T) *rustWriteDatabase {
	client, err := mongo.Connect(t.Context(), options.Client().ApplyURI("mongodb://127.0.0.1:27017"))
	require.NoError(t, err)
	redisDB, err := strconv.Atoi(os.Getenv("PTTBBS_TEST_REDIS_DB"))
	require.NoError(t, err)
	// rustSetup has checked that these are test databases.
	return &rustWriteDatabase{t, client.Database(schema.MONGO_DBNAME), redis.NewClient(&redis.Options{Addr: "127.0.0.1:6379", DB: redisDB})}
}

// empty also lets MongoDB take every document again.
func (d *rustWriteDatabase) empty() {
	for _, name := range rustWriteCollections {
		d.run(rustRefuse(name, "{}"))
		_, err := d.mongo.Collection(name).DeleteMany(context.Background(), bson.D{})
		require.NoError(d, err)
	}
	require.NoError(d, d.redis.FlushDB(context.Background()).Err())
}

func (d *rustWriteDatabase) run(command json.RawMessage) {
	document := bson.D{}
	require.NoError(d, bson.UnmarshalExtJSON(command, true, &document))
	require.NoError(d, d.mongo.RunCommand(context.Background(), document).Err(), string(command))
}

// documents are in the order in which they were stored.
func (d *rustWriteDatabase) documents(name string) (documents []bson.Raw) {
	opts := options.Find().SetProjection(bson.M{"_id": 0}).SetSort(bson.M{"$natural": 1})
	cursor, err := d.mongo.Collection(name).Find(context.Background(), bson.D{}, opts)
	require.NoError(d, err)
	require.NoError(d, cursor.All(context.Background(), &documents))
	return documents
}

func rustExtendedJSON(t *testing.T, document any) (value any) {
	text, err := bson.MarshalExtJSON(document, true, false)
	require.NoError(t, err)
	require.NoError(t, json.Unmarshal(text, &value))
	return value
}

// locks have the name of who holds them, unless that is a handler.
func (d *rustWriteDatabase) locks(isWithSeconds bool) (locks []string) {
	locks = []string{}
	keys, err := d.redis.Keys(context.Background(), schema.RDB_PREFIX_LOCK+"*").Result()
	require.NoError(d, err)
	slices.Sort(keys)
	for _, key := range keys {
		lock := key
		if value, _ := d.redis.Get(context.Background(), key).Result(); value == "somebody" {
			lock += " of somebody"
		}
		if isWithSeconds {
			ttl, err := d.redis.PTTL(context.Background(), key).Result()
			require.NoError(d, err)
			lock += fmt.Sprintf(" %d", (ttl+time.Second-1)/time.Second)
		}
		locks = append(locks, lock)
	}
	return locks
}

func (d *rustWriteDatabase) giveLock(key string) {
	require.NoError(d, d.redis.Set(context.Background(), key, "somebody", 100*time.Second).Err())
}

// rustWriteRecorder is go-pttbbs with the answers of a step.
type rustWriteRecorder struct {
	*rustWriteDatabase
	mutex   sync.Mutex
	times   *rustWriteTimes
	step    *rustWriteStep
	answers []rustWriteAnswer
	token   string
	// before has the documents of each collection.
	before map[string]map[string]bool
}

func (r *rustWriteRecorder) ServeHTTP(w http.ResponseWriter, request *http.Request) {
	r.mutex.Lock()
	defer r.mutex.Unlock()
	content, _ := io.ReadAll(request.Body)
	params := struct {
		Content [][]byte `json:"content"`
		Aids    []string `json:"aids"`
	}{}
	_ = json.Unmarshal(content, &params)
	text := string(content)
	if params.Aids != nil {
		// They are the keys of a map.
		slices.Sort(params.Aids)
		sorted, _ := json.Marshal(map[string]any{"aids": params.Aids})
		require.Len(r, sorted, len(text))
		text = string(sorted)
	}
	authorization := request.Header.Get("Authorization")
	if r.token != "" {
		authorization = strings.ReplaceAll(authorization, r.token, "{token}")
	}
	text = strings.Join([]string{request.Method, request.RequestURI, text, authorization, request.Header.Get("X-Forwarded-For")}, " ")
	r.step.Requests = append(r.step.Requests, rustWriteRequest{r.times.replace(text), r.locks(true)})
	if len(r.answers) == 0 {
		w.WriteHeader(599)
		return
	}
	answer := r.answers[0]
	r.answers = r.answers[1:]
	if answer.TakesLocks {
		keys, err := r.redis.Keys(context.Background(), schema.RDB_PREFIX_LOCK+"*").Result()
		require.NoError(r, err)
		for _, key := range keys {
			r.giveLock(key)
		}
	}
	if answer.IsLate {
		time.Sleep(1200 * time.Millisecond)
	}
	written := base64.StdEncoding.EncodeToString(bytes.Join(params.Content, []byte{'\n'}))
	w.WriteHeader(answer.Status)
	_, _ = w.Write([]byte(strings.ReplaceAll(answer.Body, "{written}", written)))
}

func (r *rustWriteRecorder) serve() {
	step := r.step
	route, ok := rustWriteRoutes[step.Wrapper]
	require.True(r, ok, step.Wrapper)
	request := httptest.NewRequest(route.method, step.Target, strings.NewReader(step.Body))
	request.Header.Add("Cookie", types.IS_OVER_18_NAME+"="+types.IS_OVER_18_VALUE)
	r.token = ""
	if step.User != "" {
		token, _, _, err := genAccessAndRefreshTokens(r.Context(), step.User, types.WEB_CLIENT_ID, "")
		require.NoError(r, err)
		r.token = token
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
	step.Status, step.ResponseBody = recorder.Code, r.times.replace(recorder.Body.String())
}

func (r *rustWriteRecorder) changes() (changes map[string]*rustWriteCollection) {
	changes = map[string]*rustWriteCollection{}
	for _, name := range rustWriteCollections {
		change := &rustWriteCollection{Changed: []any{}}
		stored := map[string]bool{}
		for _, document := range r.documents(name) {
			require.False(r, stored[string(document)], "two documents are the same")
			stored[string(document)] = true
			if !r.before[name][string(document)] {
				change.Changed = append(change.Changed, r.times.replaceIn(rustExtendedJSON(r.T, document)))
			}
		}
		change.Number = len(stored)
		if len(change.Changed) > 0 || len(stored) != len(r.before[name]) {
			changes[name] = change
		}
		r.before[name] = stored
	}
	return changes
}

func (r *rustWriteRecorder) record(step *rustWriteStep) {
	for _, command := range step.Setup {
		r.run(command)
	}
	if len(step.Setup) > 0 || len(r.before) == 0 {
		r.changes()
	}
	keys, err := r.redis.Keys(context.Background(), schema.RDB_PREFIX_LOCK+"*").Result()
	require.NoError(r, err)
	for _, key := range keys {
		require.NoError(r, r.redis.Del(context.Background(), key).Err())
	}
	if step.Lock != "" {
		r.giveLock(step.Lock)
	}
	r.step, r.answers = step, step.Answers
	step.Requests = []rustWriteRequest{}
	types.EXPIRE_HTTP_REQUEST_TS = 10
	if slices.ContainsFunc(step.Answers, func(each rustWriteAnswer) bool { return each.IsLate }) {
		types.EXPIRE_HTTP_REQUEST_TS = 1
	}
	r.serve()
	// The comments that a reader has queued are stored now.
	queue.Close()
	require.NoError(r, queue.Start())
	// A late answer.
	r.mutex.Lock()
	defer r.mutex.Unlock()
	step.Answers = step.Answers[:len(step.Answers)-len(r.answers)]
	step.Locks, step.Stored = r.locks(false), r.changes()
}

// TestRustWrites writes what the handlers that write articles, comments and ranks answer, what they
// send to go-pttbbs, and what they store.
func TestRustWrites(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)
	_, err := oidcop.NewProvider()
	require.NoError(t, err)
	database := rustConnectWriteDatabase(t)
	defer database.empty()
	require.NoError(t, queue.Start())
	defer queue.Close()

	recorder := &rustWriteRecorder{rustWriteDatabase: database}
	server := httptest.NewServer(recorder)
	defer server.Close()
	origPrefix, origExpire := types.GO_PTTBBS_PREFIX, types.EXPIRE_HTTP_REQUEST_TS
	types.GO_PTTBBS_PREFIX = server.URL + "/v1"
	defer func() { types.GO_PTTBBS_PREFIX, types.EXPIRE_HTTP_REQUEST_TS = origPrefix, origExpire }()

	database.empty()
	rustStoreWriteDB(t)
	stored := map[string][]bson.Raw{}
	fixture := map[string][]any{}
	for _, name := range rustWriteCollections {
		stored[name] = database.documents(name)
		fixture[name] = []any{}
		for _, document := range stored[name] {
			fixture[name] = append(fixture[name], rustExtendedJSON(t, document))
		}
	}

	scenarios := rustWriteScenarios()
	for _, scenario := range scenarios {
		start := time.Now()
		database.empty()
		require.NoError(t, schema.UpdateClient(schema.NewClient(types.WEB_CLIENT_ID, types.CLIENT_TYPE_APP, nil, "localhost")))
		for name, documents := range stored {
			for _, document := range documents {
				_, err := database.mongo.Collection(name).InsertOne(t.Context(), document)
				require.NoError(t, err)
			}
		}
		recorder.times = &rustWriteTimes{start: time.Now(), names: map[uint64]string{}}
		recorder.before = map[string]map[string]bool{}
		for _, step := range scenario.Steps {
			recorder.record(step)
		}
		t.Log(scenario.Name, len(scenario.Steps), time.Since(start))
	}
	writeRustJSON(t, "writes_db.json", []map[string][]any{fixture})
	writeRustJSON(t, "writes.json", scenarios)
}
