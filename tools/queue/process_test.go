package queue

import (
	"context"
	"math/rand/v2"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend/dbcs"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// rustStep is a call of ProcessCommentQueue. The database keeps what the steps before it have left.
type rustStep struct {
	// Setup has commands of MongoDB.
	Setup        []bson.D     `bson:"setup"`
	Comments     []byte       `bson:"comments"`
	MTime        types.NanoTS `bson:"mtime"`
	UpdateNanoTS types.NanoTS `bson:"update_nano_ts"`

	Error string `bson:"error"`
	// Executed has the operations of MongoDB in their order.
	Executed       []string   `bson:"executed"`
	StoredComments []bson.Raw `bson:"stored_comments"`
	StoredArticles []bson.Raw `bson:"stored_articles"`
}

type rustScenario struct {
	Name  string      `bson:"name"`
	Steps []*rustStep `bson:"steps"`
}

// rustValidationDetails are not in the errors of the Rust version, see docs/differences.md. They have
// the random id of the document.
var rustValidationDetails = regexp.MustCompile(`: \{"failingDocumentId".*\}`)

const rustCreateTime = types.NanoTS(1608551120000000000)

func rustLine(prefix []byte, owner string, content string, date string) string {
	return string(prefix) + owner + "\x1b[m\x1b[33m: " + content + "\x1b[m " + date + "\r\n"
}

func rustRecommend(owner string, content string, date string) string {
	return rustLine(dbcs.MATCH_COMMENT_RECOMMEND_BYTES, owner, content, date)
}

func rustNewArticle(fields ...bson.E) bson.D {
	article := append(bson.D{{Key: "bid", Value: "1_board"}, {Key: "aid", Value: "19bWBI4Z"}, {Key: "title", Value: "a title"}}, fields...)
	return bson.D{{Key: "insert", Value: "article"}, {Key: "documents", Value: bson.A{article}}}
}

// rustRefuse makes MongoDB refuse the comments that do not match.
func rustRefuse(validator bson.D) bson.D {
	return bson.D{{Key: "collMod", Value: "comment"}, {Key: "validator", Value: validator}}
}

func rustEdgeScenarios() []rustScenario {
	a := rustRecommend("SYSOP", "\xb4\xfa\xb8\xd5", "12/21 20:01")
	b := rustLine(dbcs.MATCH_COMMENT_BOO_BYTES, "teemo", "b", "12/21 20:02")
	c := rustLine(dbcs.MATCH_COMMENT_ARROW_BYTES, "SYSOP", "c", "12/21 20:02")
	d := rustRecommend("abcd", "d <&> \xff", "12/22 00:01")
	e := rustRecommend("a\xa4", "e", "12/22 00:03")
	reply := "a reply\r\nof two lines\r\n" + string(dbcs.MATCH_COMMENT_EDIT_BYTES) + "testOwner (127.0.0.1 \xbbO\xc6W), 12/22/2020 00:02:03\r\n"
	refused := rustRecommend("refused", "x", "12/22 00:04")

	step := func(updateNanoTS types.NanoTS, comments string, setup ...bson.D) *rustStep {
		return &rustStep{Setup: setup, Comments: []byte(comments), MTime: rustCreateTime + 86400e9, UpdateNanoTS: updateNanoTS}
	}
	newArticle := rustNewArticle()
	many := func(refusedAt int) (comments string) {
		for idx := range 45 {
			owner := "user" + strconv.Itoa(idx)
			if idx == refusedAt {
				owner = "refused"
			}
			comments += rustRecommend(owner, strconv.Itoa(idx), "12/22 01:"+strconv.Itoa(10+idx))
		}
		return comments
	}
	refuseDeleted := rustRefuse(bson.D{{Key: "deleted", Value: bson.D{{Key: "$exists", Value: false}}}})
	refuseOwner := rustRefuse(bson.D{{Key: "owner", Value: bson.D{{Key: "$ne", Value: "refused"}}}})
	refuseNothing := rustRefuse(bson.D{})
	changeType := bson.D{{Key: "update", Value: "comment"}, {Key: "updates", Value: bson.A{bson.D{
		{Key: "q", Value: bson.D{{Key: "owner", Value: "teemo"}}},
		{Key: "u", Value: bson.D{{Key: "$set", Value: bson.D{{Key: "md5", Value: 5}}}}},
	}}}}

	return []rustScenario{
		{"additions, no change, deletions and the return of a deleted comment", []*rustStep{
			step(10, a+b+c, newArticle), step(20, a+b+c), step(30, a+c+reply+d), step(40, a+b+c+reply+d+e), step(50, ""), step(60, e),
		}},
		{"an older update", []*rustStep{step(10, a+b, newArticle), step(5, a+c), step(10, c+d), step(11, c+d)}},
		{"no comments", []*rustStep{step(10, "", newArticle), step(20, "\r\n"), step(30, "a\r\n"), step(40, "\xa1")}},
		{"no article", []*rustStep{step(10, a+b), step(20, a)}},
		{"a deleted article", []*rustStep{step(10, a+b, rustNewArticle(bson.E{Key: "deleted", Value: true}))}},
		{"a deletion is refused", []*rustStep{step(10, a+b, newArticle), step(20, a+c, refuseDeleted), step(30, a+c, refuseNothing)}},
		{"an addition is refused", []*rustStep{step(10, a+b, newArticle), step(20, a+refused, refuseOwner), step(30, a+refused, refuseNothing)}},
		{"a stored comment cannot be read", []*rustStep{step(10, a+b, newArticle), step(20, a+c, changeType)}},
		{"more comments than MongoDB gets at once", []*rustStep{step(10, a+many(-1), newArticle), step(20, a), step(30, a+many(-1))}},
		{"an addition is refused after many", []*rustStep{step(10, a+many(25), newArticle, refuseOwner)}},
	}
}

func rustPick[T any](r *rand.Rand, items ...T) T {
	return items[r.IntN(len(items))]
}

func rustRandomLine(r *rand.Rand) string {
	owner := rustPick(r, "SYSOP", "teemo", "testOwner", "abcd  ", "a\xa4", "")
	content := rustPick(r, "\xb4\xfa\xb8\xd5", "+1", "+1", " ", "<&>", "\xff\xff", "\x1b[31mred\x1b[m", "http://a.b/c", "\xa4")
	date := rustPick(r, "12/21 20:01", "12/21 20:01", "12/22 23:59", "01/01 00:00", "02/29 12:00", "13/41 99:99", "12/23", "1.2.3.4 12/24 10:00", "")
	switch r.IntN(10) {
	case 0:
		return string(dbcs.MATCH_COMMENT_EDIT_BYTES) + owner + rustPick(r, " (127.0.0.1 \xbbO\xc6W), ", " (127.0.0.1), ") + rustPick(r, "12/22/2020 00:02:03", "x") + "\r\n"
	case 1:
		return rustPick(r, "a reply\r\n", "\r\n", "\xb4\xfa\xb8\xd5\n", "\xa1\xff \x1b[1;31mx\x1b[m\r\n")
	case 2:
		return string(dbcs.MATCH_COMMENT_DELETED_PREFIX) + owner + string(dbcs.MATCH_COMMENT_DELETED_INFIX0) + "teemo" + string(dbcs.MATCH_COMMENT_DELETED_INFIX1) + content + string(dbcs.MATCH_COMMENT_DELETED_POSTFIX) + "\r\n"
	case 3:
		return string(dbcs.MATCH_COMMENT_FORWARD_PREFIX) + owner + string(dbcs.MATCH_COMMENT_FORWARD_BYTES) + "\xac\xdd\xaaO Test\x1b[m   " + date + "\r\n"
	default:
		return rustLine(rustPick(r, dbcs.MATCH_COMMENT_RECOMMEND_BYTES, dbcs.MATCH_COMMENT_BOO_BYTES, dbcs.MATCH_COMMENT_ARROW_BYTES), owner, content, date)
	}
}

// rustRandomScenario adds, removes and changes lines at random places from one step to the next.
func rustRandomScenario(r *rand.Rand, name string) rustScenario {
	steps := []*rustStep{}
	lines := []string{}
	updateNanoTS := types.NanoTS(1608600000000000000)
	mtime := rustCreateTime
	for range 4 {
		for idx := range lines {
			if r.IntN(6) == 0 {
				lines[idx] = rustPick(r, "", rustRandomLine(r))
			}
		}
		for range r.IntN(8) {
			lines = append(lines, rustRandomLine(r))
		}
		comments := ""
		for _, line := range lines {
			comments += line
		}
		updateNanoTS += types.NanoTS(rustPick(r, 1, 1000000000, -1, 0))
		mtime += types.NanoTS(r.Int64N(5 * 86400e9))
		steps = append(steps, &rustStep{Comments: []byte(comments), MTime: mtime, UpdateNanoTS: updateNanoTS})
	}
	if r.IntN(8) != 0 {
		steps[0].Setup = []bson.D{rustNewArticle()}
	}
	return rustScenario{name, steps}
}

type rustDatabase struct {
	*testing.T
	*mongo.Database
}

func (d rustDatabase) run(command bson.D) {
	require.NoError(d, d.RunCommand(context.Background(), command).Err())
}

func (d rustDatabase) stored(collection string) (documents []bson.Raw) {
	opts := options.Find().SetProjection(bson.M{"_id": 0}).SetSort(bson.D{{Key: "cid", Value: 1}})
	cursor, err := d.Collection(collection).Find(context.Background(), bson.D{}, opts)
	require.NoError(d, err)
	require.NoError(d, cursor.All(context.Background(), &documents))
	for idx := range documents {
		documents[idx] = rustSortedFields(d.T, documents[idx])
	}
	return documents
}

// rustSortedFields removes the only random part of a document: MongoDB does not always store the
// fields that an upsert takes from its filter in the same order.
func rustSortedFields(t *testing.T, document bson.Raw) bson.Raw {
	elements, err := document.Elements()
	require.NoError(t, err)
	slices.SortFunc(elements, func(a, b bson.RawElement) int { return strings.Compare(a.Key(), b.Key()) })
	fields := bson.D{}
	for _, each := range elements {
		fields = append(fields, bson.E{Key: each.Key(), Value: each.Value()})
	}
	sorted, err := bson.Marshal(fields)
	require.NoError(t, err)
	return sorted
}

func (d rustDatabase) executed() (operations []string) {
	profile := d.Collection("system.profile")
	cursor, err := profile.Find(context.Background(), bson.M{"op": bson.M{"$in": bson.A{"insert", "query", "update", "remove", "command"}}, "command.profile": bson.M{"$exists": false}})
	require.NoError(d, err)
	entries := []struct {
		Op string `bson:"op"`
		NS string `bson:"ns"`
	}{}
	require.NoError(d, cursor.All(context.Background(), &entries))
	require.NoError(d, profile.Drop(context.Background()))
	for _, entry := range entries {
		operations = append(operations, entry.Op+" "+entry.NS[len(d.Name())+1:])
	}
	return operations
}

func (d rustDatabase) process(step *rustStep) {
	for _, command := range step.Setup {
		d.run(command)
	}
	d.run(bson.D{{Key: "profile", Value: 2}})
	err := ProcessCommentQueue(&CommentQueue{
		BBoardID: "1_board", ArticleID: "19bWBI4Z", OwnerID: "testOwner", CommentDBCS: step.Comments,
		ArticleCreateTime: rustCreateTime, ArticleMTime: step.MTime, UpdateNanoTS: step.UpdateNanoTS,
	})
	d.run(bson.D{{Key: "profile", Value: 0}})
	if err != nil {
		step.Error = rustValidationDetails.ReplaceAllString(err.Error(), "")
	}
	step.Executed = d.executed()
	step.StoredComments = d.stored("comment")
	step.StoredArticles = d.stored("article")
}

// TestRustFixtures writes what ProcessCommentQueue does to the database, for the scenarios above and
// RUST_CASES random ones.
func TestRustFixtures(t *testing.T) {
	types.SetIsTest("queue")
	defer types.UnsetIsTest("queue")
	require.Equal(t, "中", types.Big5ToUtf8([]byte("\xa4\xa4")), "the Big5 tables are not loaded")

	schema.MONGO_HOST = "127.0.0.1"
	schema.MONGO_DBNAME = os.Getenv("PTTBBS_TEST_MONGO_DBNAME")
	require.Regexp(t, "^devptt_test_", schema.MONGO_DBNAME)
	client, err := mongo.Connect(context.Background(), options.Client().ApplyURI("mongodb://127.0.0.1:27017"))
	require.NoError(t, err)
	database := rustDatabase{t, client.Database(schema.MONGO_DBNAME)}
	require.NoError(t, database.Drop(context.Background()))
	defer database.Drop(context.Background())
	require.NoError(t, schema.Init())

	scenarios := rustEdgeScenarios()
	n, err := strconv.Atoi(os.Getenv("RUST_CASES"))
	require.NoError(t, err)
	seed, err := strconv.ParseUint(os.Getenv("RUST_CASES_SEED"), 10, 64)
	require.NoError(t, err)
	r := rand.New(rand.NewPCG(seed, 0))
	for idx := range n {
		scenarios = append(scenarios, rustRandomScenario(r, "random "+strconv.Itoa(idx)))
	}

	file, err := os.Create(os.Getenv("RUST_CASES_FILE"))
	require.NoError(t, err)
	defer file.Close()
	for _, scenario := range scenarios {
		for _, step := range scenario.Steps {
			database.process(step)
		}
		document, err := bson.Marshal(scenario)
		require.NoError(t, err)
		_, err = file.Write(document)
		require.NoError(t, err)

		database.run(rustRefuse(bson.D{}))
		for _, collection := range []string{"comment", "article"} {
			_, err := database.Collection(collection).DeleteMany(context.Background(), bson.D{})
			require.NoError(t, err)
		}
	}
}
