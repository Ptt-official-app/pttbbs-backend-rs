package cron

import (
	"context"
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/mand"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	redis "github.com/go-redis/redis/v8"
	"github.com/sirupsen/logrus"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials/insecure"
	"google.golang.org/grpc/metadata"
	"google.golang.org/grpc/status"
)

// rustCase is one round of a job on empty databases.
type rustCase struct {
	Name  string      `json:"name"`
	Setup []rustSetup `json:"setup"`
	// Lock is the key of a lock that somebody else holds.
	Lock string `json:"lock"`
	Job  string `json:"job"`
	// Answers are those of go-pttbbs, mand and PTT web in the order of the requests. Later requests
	// get Rest.
	Answers []rustAnswer `json:"answers"`
	Rest    rustAnswer   `json:"rest"`

	// Error is empty after a success, and `{panic}` when the job panics.
	Error     string `json:"error"`
	NRequests int    `json:"n_requests"`
	// Requests has the last ones.
	Requests []string `json:"requests"`
	Logs     []string `json:"logs"`
	// Stored has the collections that have changed.
	Stored map[string]*rustChange `json:"stored"`
	Redis  []string               `json:"redis"`
}

// rustSetup is a command of MongoDB in extended JSON. When Repeat is not 0, it inserts its document
// that many times, with `{n}` replaced by 0001, 0002, ... `{now-5s}` is a time.
type rustSetup struct {
	Repeat  int    `json:"repeat"`
	Command string `json:"command"`
}

type rustAnswer struct {
	// Status is the code of an error for mand, or 0.
	Status int    `json:"status"`
	Body   string `json:"body"`
	// IsLate makes the answer come after the timeout.
	IsLate  bool        `json:"is_late"`
	Entries []rustEntry `json:"entries"`
}

type rustEntry struct {
	Path  string `json:"path"`
	Title string `json:"title"`
	IsDir bool   `json:"is_dir"`
}

// rustChange has the number of documents, that of the documents which were not there before, and the
// last ones of these.
type rustChange struct {
	Number   int   `json:"number"`
	NChanged int   `json:"n_changed"`
	Changed  []any `json:"changed"`
}

const rustMaxShown = 20

var rustJobs = map[string]func() error{
	"LoadGeneralBoards":     LoadGeneralBoards,
	"LoadFullClassBoards":   LoadFullClassBoards,
	"LoadGeneralArticles":   LoadGeneralArticles,
	"LoadArticleDetails":    LoadArticleDetails,
	"LoadManArticles":       LoadManArticles,
	"LoadManArticleDetails": LoadManArticleDetails,
	"LoadPopularBoards":     LoadPopularBoards,
	"CalculateUserVisit":    func() error { CalculateUserVisit(); return nil },
}

// rustUpstream answers as go-pttbbs, PTT web and mand.
type rustUpstream struct {
	mand.UnimplementedManServiceServer
	mutex    sync.Mutex
	answers  []rustAnswer
	rest     rustAnswer
	requests []string
}

func (u *rustUpstream) next(request string) rustAnswer {
	u.requests = append(u.requests, request)
	if len(u.answers) == 0 {
		return u.rest
	}
	answer := u.answers[0]
	u.answers = u.answers[1:]
	return answer
}

func (u *rustUpstream) ServeHTTP(w http.ResponseWriter, request *http.Request) {
	u.mutex.Lock()
	defer u.mutex.Unlock()
	body, _ := io.ReadAll(request.Body)
	parts := []string{request.Method, request.RequestURI, string(body)}
	for _, name := range []string{"Content-Type", "X-Forwarded-For", "Authorization", "Cookie"} {
		parts = append(parts, request.Header.Get(name))
	}
	answer := u.next(strings.Join(parts, " "))
	if answer.IsLate {
		time.Sleep(1100 * time.Millisecond)
	}
	w.WriteHeader(answer.Status)
	_, _ = w.Write([]byte(answer.Body))
}

func (u *rustUpstream) nextOfMand(ctx context.Context, method string, request string) (rustAnswer, error) {
	timeout := "forever"
	if deadline, ok := ctx.Deadline(); ok {
		timeout = fmt.Sprintf("%ds", time.Until(deadline).Round(time.Second)/time.Second)
	}
	incoming, _ := metadata.FromIncomingContext(ctx)
	request = strings.Join([]string{method, request, timeout, strings.Join(incoming.Get("authorization"), ",")}, " ")
	answer := u.next(request)
	if answer.IsLate {
		time.Sleep(1100 * time.Millisecond)
	}
	if answer.Status != 0 {
		return answer, status.Error(codes.Code(answer.Status), answer.Body)
	}
	return answer, nil
}

func (u *rustUpstream) List(ctx context.Context, request *mand.ListRequest) (*mand.ListReply, error) {
	u.mutex.Lock()
	defer u.mutex.Unlock()
	answer, err := u.nextOfMand(ctx, "List", fmt.Sprintf("%q %q", request.BoardName, request.Path))
	if err != nil {
		return nil, err
	}
	reply := &mand.ListReply{IsSuccess: true}
	for _, each := range answer.Entries {
		reply.Entries = append(reply.Entries, &mand.Entry{BoardName: request.BoardName, Path: each.Path, Title: each.Title, IsDir: each.IsDir})
	}
	return reply, nil
}

func (u *rustUpstream) Article(ctx context.Context, request *mand.ArticleRequest) (*mand.ArticleReply, error) {
	u.mutex.Lock()
	defer u.mutex.Unlock()
	fields := fmt.Sprintf("%q %q %d %q %d %d", request.BoardName, request.Path, request.SelectType, request.CacheKey, request.Offset, request.MaxLength)
	answer, err := u.nextOfMand(ctx, "Article", fields)
	if err != nil {
		return nil, err
	}
	return &mand.ArticleReply{Content: []byte(answer.Body)}, nil
}

// rustLog keeps what the jobs log about their work, and what the loops log.
type rustLog struct {
	mutex sync.Mutex
	lines []string
	loops []string
}

func (l *rustLog) Levels() []logrus.Level { return logrus.AllLevels }

func (l *rustLog) Fire(entry *logrus.Entry) error {
	l.mutex.Lock()
	defer l.mutex.Unlock()
	if strings.HasPrefix(entry.Message, "Retry") {
		l.loops = append(l.loops, entry.Message)
	}
	if strings.HasPrefix(entry.Message, "cron.") || strings.HasPrefix(entry.Message, "loadArticleDetails:") {
		l.lines = append(l.lines, entry.Message)
	}
	return nil
}

// rustTimes names the times of a round: those that were taken from the clock have a number in their
// order, and those of the setup the seconds since the start.
type rustTimes struct {
	start, end uint64
	taken      []uint64
}

var (
	rustTimePattern  = regexp.MustCompile(`[A-Za-z0-9_-]{11}:|\d+`)
	rustSetupPattern = regexp.MustCompile(`\{now([+-]\d+)s\}`)
	rustRefusal      = regexp.MustCompile(`(Document failed validation): \{.*?\}\}(, Plan|\])`)
	rustPanicPattern = regexp.MustCompile(`(\(panic\): .* e: ).*`)
)

func (n *rustTimes) name(nanoTS uint64) string {
	if nanoTS >= n.start && nanoTS <= n.end {
		idx, ok := slices.BinarySearch(n.taken, nanoTS)
		if !ok {
			n.taken = slices.Insert(n.taken, idx, nanoTS)
		}
		return fmt.Sprintf("{time %d}", idx)
	}
	seconds := (int64(nanoTS) - int64(n.start)) / int64(time.Second)
	if seconds > -3600 && seconds < 3600 {
		return fmt.Sprintf("{now%+ds}", seconds)
	}
	return ""
}

func (n *rustTimes) replace(text string) string {
	return rustTimePattern.ReplaceAllStringFunc(text, func(found string) string {
		if id, ok := strings.CutSuffix(found, ":"); ok {
			raw, err := base64.RawURLEncoding.DecodeString(id)
			if err != nil {
				return found
			}
			if name := n.name(binary.BigEndian.Uint64(raw)); name != "" {
				return name + ":"
			}
			return found
		}
		number, err := strconv.ParseUint(found, 10, 64)
		if err != nil {
			return found
		}
		if name := n.name(number); name != "" {
			return name
		}
		return found
	})
}

func (n *rustTimes) replaceIn(value any) any {
	switch value := value.(type) {
	case string:
		return n.replace(value)
	case []any:
		for idx := range value {
			value[idx] = n.replaceIn(value[idx])
		}
	case map[string]any:
		for key := range value {
			value[key] = n.replaceIn(value[key])
		}
	}
	return value
}

type rustRecorder struct {
	*testing.T
	mongo    *mongo.Database
	redis    *redis.Client
	upstream *rustUpstream
	log      *rustLog
	// refusing is the collection with a validator.
	refusing string
	// hidden are parts of an error that are different in each run.
	hidden *strings.Replacer
}

func (r *rustRecorder) run(command string) {
	document := bson.D{}
	require.NoError(r, bson.UnmarshalExtJSON([]byte(command), true, &document), command)
	result := bson.M{}
	require.NoError(r, r.mongo.RunCommand(context.Background(), document).Decode(&result), command)
	require.Nil(r, result["writeErrors"], command)
	if name, ok := document.Map()["collMod"]; ok {
		r.refusing = name.(string)
	}
}

func (r *rustRecorder) collections() []string {
	names, err := r.mongo.ListCollectionNames(context.Background(), bson.D{})
	require.NoError(r, err)
	slices.Sort(names)
	return names
}

// empty also lets MongoDB take every document again.
func (r *rustRecorder) empty() {
	for _, name := range r.collections() {
		if name == r.refusing {
			r.run(fmt.Sprintf(`{"collMod":%q,"validator":{}}`, name))
		}
		_, err := r.mongo.Collection(name).DeleteMany(context.Background(), bson.D{})
		require.NoError(r, err)
	}
	require.NoError(r, r.redis.FlushDB(context.Background()).Err())
}

func (r *rustRecorder) documents() map[string][]bson.Raw {
	documents := map[string][]bson.Raw{}
	for _, name := range r.collections() {
		cursor, err := r.mongo.Collection(name).Find(context.Background(), bson.D{}, options.Find().SetProjection(bson.M{"_id": 0}))
		require.NoError(r, err)
		found := []bson.Raw{}
		require.NoError(r, cursor.All(context.Background(), &found))
		documents[name] = found
	}
	return documents
}

func (r *rustRecorder) changes(before map[string][]bson.Raw, times *rustTimes) map[string]*rustChange {
	changes := map[string]*rustChange{}
	for name, documents := range r.documents() {
		known := map[string]bool{}
		for _, each := range before[name] {
			known[string(each)] = true
		}
		change := &rustChange{Number: len(documents)}
		for _, each := range documents {
			if known[string(each)] {
				continue
			}
			text, err := bson.MarshalExtJSON(each, true, false)
			require.NoError(r, err)
			var value any
			require.NoError(r, json.Unmarshal(text, &value))
			change.Changed = append(change.Changed, value)
		}
		if len(change.Changed) == 0 && len(documents) == len(before[name]) {
			continue
		}
		change.NChanged = len(change.Changed)
		changes[name] = change
	}
	// Twice, because the numbers are only known after all times were seen.
	for _, change := range changes {
		copied := []any{}
		text, _ := json.Marshal(change.Changed)
		_ = json.Unmarshal(text, &copied)
		times.replaceIn(copied)
	}
	for _, change := range changes {
		lines := []string{}
		for _, each := range change.Changed {
			line, err := json.Marshal(times.replaceIn(each))
			require.NoError(r, err)
			lines = append(lines, string(line))
		}
		slices.Sort(lines)
		change.Changed = []any{}
		for _, line := range rustLast(lines) {
			change.Changed = append(change.Changed, json.RawMessage(line))
		}
	}
	return changes
}

func rustLast(lines []string) []string {
	return append([]string{}, lines[max(0, len(lines)-rustMaxShown):]...)
}

func (r *rustRecorder) record(each *rustCase) {
	each.Setup, each.Answers = append([]rustSetup{}, each.Setup...), append([]rustAnswer{}, each.Answers...)
	r.empty()
	r.refusing = ""
	now := time.Now()
	for _, setup := range each.Setup {
		command := rustSetupPattern.ReplaceAllStringFunc(setup.Command, func(found string) string {
			seconds, err := strconv.Atoi(rustSetupPattern.FindStringSubmatch(found)[1])
			require.NoError(r, err)
			return strconv.FormatInt(now.UnixNano()+int64(seconds)*int64(time.Second), 10)
		})
		if setup.Repeat != 0 {
			start, document, _ := strings.Cut(strings.TrimSuffix(command, "]}"), "[")
			documents := []string{}
			for idx := range setup.Repeat {
				documents = append(documents, strings.ReplaceAll(document, "{n}", fmt.Sprintf("%04d", idx+1)))
			}
			command = start + "[" + strings.Join(documents, ",") + "]}"
		}
		r.run(command)
	}
	if each.Lock != "" {
		require.NoError(r, r.redis.Set(context.Background(), each.Lock, "somebody", 100*time.Second).Err())
	}
	before := r.documents()
	r.log.lines = []string{}
	r.upstream.answers, r.upstream.rest, r.upstream.requests = each.Answers, each.Rest, []string{}
	types.EXPIRE_HTTP_REQUEST_TS = 10
	if slices.ContainsFunc(each.Answers, func(answer rustAnswer) bool { return answer.IsLate }) {
		types.EXPIRE_HTTP_REQUEST_TS = 1
	}

	each.Error = r.start(each.Job)

	// A late answer.
	r.upstream.mutex.Lock()
	defer r.upstream.mutex.Unlock()
	require.Empty(r, r.upstream.answers, each.Name)
	times := &rustTimes{start: uint64(now.UnixNano()), end: uint64(time.Now().UnixNano())}
	each.Stored = r.changes(before, times)
	each.NRequests, each.Requests = len(r.upstream.requests), rustLast(r.upstream.requests)
	each.Logs = []string{}
	for _, line := range rustLast(r.log.lines) {
		each.Logs = append(each.Logs, rustPanicPattern.ReplaceAllString(r.hide(line), "$1"))
	}
	lines, err := schema.RustRedis()
	require.NoError(r, err)
	slices.Sort(lines)
	each.Redis = append([]string{}, lines...)
}

func (r *rustRecorder) hide(text string) string {
	// Its details have an id.
	return rustRefusal.ReplaceAllString(r.hidden.Replace(text), "$1$2")
}

func (r *rustRecorder) start(job string) (failure string) {
	defer func() {
		if recover() != nil {
			failure = "{panic}"
		}
	}()
	require.Contains(r, rustJobs, job)
	if err := rustJobs[job](); err != nil {
		return "error: " + r.hide(err.Error())
	}
	return ""
}

// rustStart returns a recorder whose jobs only reach its upstream and the databases of a slot.
func rustStart(t *testing.T) *rustRecorder {
	types.SetIsTest("cron")
	t.Cleanup(func() { types.UnsetIsTest("cron") })
	types.SERVICE_MODE = types.PRODUCTION
	require.NoError(t, schema.ConnectRustSlot())
	client, err := mongo.Connect(t.Context(), options.Client().ApplyURI("mongodb://127.0.0.1:27017"))
	require.NoError(t, err)
	redisDB, err := strconv.Atoi(os.Getenv("PTTBBS_TEST_REDIS_DB"))
	require.NoError(t, err)

	upstream := &rustUpstream{}
	server := httptest.NewServer(upstream)
	t.Cleanup(server.Close)
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	require.NoError(t, err)
	man := grpc.NewServer()
	mand.RegisterManServiceServer(man, upstream)
	go func() { _ = man.Serve(listener) }()
	t.Cleanup(man.Stop)
	connection, err := grpc.NewClient(listener.Addr().String(), grpc.WithTransportCredentials(insecure.NewCredentials()))
	require.NoError(t, err)
	mand.Cli = mand.NewManServiceClient(connection)

	types.GO_PTTBBS_PREFIX = server.URL + "/v1"
	types.PTTWEB_HOTBOARD_URL = server.URL + "/hotboards.html"
	types.PTTWEB_BASE_URL = server.URL + "/web"
	types.LEMMY_PREFIX = server.URL + "/lemmy"
	types.PTTBBS_LEMMY_PREFIX = server.URL + "/pttbbs-lemmy"

	log := &rustLog{}
	logrus.SetOutput(io.Discard)
	logrus.AddHook(log)
	recorder := &rustRecorder{
		T:        t,
		mongo:    client.Database(schema.MONGO_DBNAME),
		redis:    redis.NewClient(&redis.Options{Addr: "127.0.0.1:6379", DB: redisDB}),
		upstream: upstream,
		log:      log,
		hidden:   strings.NewReplacer(server.URL, "{server}", schema.MONGO_DBNAME, "{db}"),
	}
	t.Cleanup(recorder.empty)
	return recorder
}

// writeRustJSON writes one case on each line, so that a change is easy to read.
func writeRustJSON[T any](t *testing.T, name string, cases []T) {
	lines := []string{}
	for _, each := range cases {
		line, err := json.Marshal(each)
		require.NoError(t, err)
		lines = append(lines, string(line))
	}
	path := filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name)
	content := "[\n" + strings.Join(lines, ",\n") + "\n]\n"
	require.NoError(t, os.WriteFile(path, []byte(content), 0o644))
}

// TestRustCases writes what the jobs send, log and store.
func TestRustCases(t *testing.T) {
	recorder := rustStart(t)
	cases := rustCases()
	for _, each := range cases {
		start := time.Now()
		recorder.record(each)
		t.Log(each.Name, "|", each.Error, each.NRequests, time.Since(start).Round(time.Millisecond))
	}
	writeRustJSON(t, "cases.json", cases)
}
