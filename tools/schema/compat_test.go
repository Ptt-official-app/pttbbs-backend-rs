package schema

import (
	"context"
	"encoding/json"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/db"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	redis "github.com/go-redis/redis/v8"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

const secretsEnv = "RUST_SECRETS_FILE"

type rustRedisEntry struct {
	Value      []string `bson:"value"`
	TTLSeconds int64    `bson:"ttl_seconds"`
}

// connectRust runs Init on the databases of the slot of scripts/test-env.
func connectRust(t *testing.T) *mongo.Database {
	setRustConfig()
	db.REDIS_TIMEOUT_MILLI_TS = db.TEST_REDIS_TIMEOUT_MILLI_TS
	REDIS_TIMEOUT_MILLI_TS = db.TEST_REDIS_TIMEOUT_MILLI_TS
	MONGO_HOST = "127.0.0.1"
	MONGO_DBNAME = os.Getenv("PTTBBS_TEST_MONGO_DBNAME")
	require.Regexp(t, "^devptt_test_", MONGO_DBNAME)
	redisDB, err := strconv.Atoi(os.Getenv("PTTBBS_TEST_REDIS_DB"))
	require.NoError(t, err)
	require.NotZero(t, redisDB)

	require.NoError(t, Init())
	rdb = redis.NewClient(&redis.Options{Addr: "127.0.0.1:6379", DB: redisDB})

	mongoClient, err := mongo.Connect(context.Background(), options.Client().ApplyURI("mongodb://127.0.0.1:27017"))
	require.NoError(t, err)
	return mongoClient.Database(MONGO_DBNAME)
}

func emptyRustDatabases(t *testing.T, database *mongo.Database) {
	require.NoError(t, database.Drop(context.Background()))
	require.NoError(t, rdb.FlushDB(context.Background()).Err())
}

// TestRustInit only runs Init.
func TestRustInit(t *testing.T) {
	connectRust(t)
}

// TestRustWrite leaves its values for the Rust version.
func TestRustWrite(t *testing.T) {
	connectRust(t)
	text, err := json.Marshal(writeRustState(t))
	require.NoError(t, err)
	require.NoError(t, os.WriteFile(os.Getenv(secretsEnv), text, 0o600))
}

// TestRustRead reads the values of the Rust version.
func TestRustRead(t *testing.T) {
	connectRust(t)
	text, err := os.ReadFile(os.Getenv(secretsEnv))
	require.NoError(t, err)
	secrets := rustSecrets{}
	require.NoError(t, json.Unmarshal(text, &secrets))
	readRustState(t, secrets)
}

// TestRustFixtures writes the names, the indexes, one value of every kind, the commands that MongoDB
// executes, the results of the other functions and the variables of the tests to files.
func TestRustFixtures(t *testing.T) {
	database := connectRust(t)
	emptyRustDatabases(t, database)
	client = nil
	database = connectRust(t)
	defer emptyRustDatabases(t, database)

	names, err := json.Marshal(rustNames)
	require.NoError(t, err)
	writeRustFixture(t, "names.json", bson.Raw(rustDocument(t, names)))
	writeRustFixture(t, "indexes.json", rustIndexes(t, database))
	secrets := writeRustState(t)
	writeRustFixture(t, "state.json", bson.D{
		{Key: "secrets", Value: secrets},
		{Key: "mongo", Value: rustDocuments(t, database)},
		{Key: "redis", Value: rustRedisEntries(t)},
	})
	readRustState(t, secrets)

	emptyRustDatabases(t, database)
	writeRustCommentOwner(t, database)
	writeRustCommands(t, database)
	types.SetIsTest("schema")
	defer types.UnsetIsTest("schema")
	require.Equal(t, "中", types.Big5ToUtf8([]byte("\xa4\xa4")), "the Big5 tables are not loaded")
	writeRustSearches(t, database)
	emptyRustDatabases(t, database)
	writeRustUserCalls(t, database)
	writeRustCases(t)
	writeRustTestcases(t)
}

// rustDocument keeps the order of the keys.
func rustDocument(t *testing.T, text []byte) []byte {
	document := bson.D{}
	require.NoError(t, bson.UnmarshalExtJSON(text, true, &document))
	raw, err := bson.Marshal(document)
	require.NoError(t, err)
	return raw
}

func rustIndexes(t *testing.T, database *mongo.Database) bson.D {
	ctx := context.Background()
	names, err := database.ListCollectionNames(ctx, bson.D{})
	require.NoError(t, err)
	sort.Strings(names)
	indexes := bson.D{}
	for _, name := range names {
		cursor, err := database.Collection(name).Indexes().List(ctx)
		require.NoError(t, err)
		found := []bson.D{}
		require.NoError(t, cursor.All(ctx, &found))
		indexes = append(indexes, bson.E{Key: name, Value: found})
	}
	return indexes
}

// rustDocuments leaves out `_id`, and the client that Init creates with the time of the call.
func rustDocuments(t *testing.T, database *mongo.Database) bson.D {
	ctx := context.Background()
	documents := bson.D{}
	names := []string{
		"access_token", "article", "board", "board_banuser", "board_friend", "client", "comment", "content_block", "man_article", "man_content_block",
		"oidc_key", "rank", "user", "user_aloha", "user_email", "user_favorites", "user_favorites_meta", "user_friend", "user_id_email",
		"user_read_article", "user_read_board", "user_reject", "user_visit",
	}
	sort := bson.D{}
	for _, key := range []string{"client_id", "key_id", "aid", "cid", "idx", "bid", "user_id", "fav_idx"} {
		sort = append(sort, bson.E{Key: key, Value: 1})
	}
	for _, name := range names {
		opts := options.Find().SetProjection(bson.M{"_id": 0}).SetSort(sort)
		cursor, err := database.Collection(name).Find(ctx, bson.M{"client_id": bson.M{"$ne": "web"}}, opts)
		require.NoError(t, err)
		found := []bson.D{}
		require.NoError(t, cursor.All(ctx, &found))
		documents = append(documents, bson.E{Key: name, Value: found})
	}
	return documents
}

func rustRedisEntries(t *testing.T) bson.D {
	ctx := context.Background()
	keys, err := rdb.Keys(ctx, "*").Result()
	require.NoError(t, err)
	sort.Strings(keys)
	entries := bson.D{}
	for _, key := range keys {
		value := []string{}
		if rdb.Type(ctx, key).Val() == "set" {
			value = rdb.SMembers(ctx, key).Val()
			sort.Strings(value)
		} else {
			value = append(value, rdb.Get(ctx, key).Val())
		}
		ttl := rdb.PTTL(ctx, key).Val()
		seconds := int64(math.Round(ttl.Seconds()))
		require.Greater(t, seconds, int64(0), key)
		require.Less(t, (ttl - time.Duration(seconds)*time.Second).Abs(), 400*time.Millisecond, key)
		entries = append(entries, bson.E{Key: key, Value: rustRedisEntry{Value: value, TTLSeconds: seconds}})
	}
	return entries
}

func writeRustFixture(t *testing.T, name string, value any) {
	text, err := bson.MarshalExtJSONIndent(value, true, false, "", " ")
	require.NoError(t, err)
	writeRustFile(t, name, text)
}

func writeRustBSON(t *testing.T, name string, raw []byte) {
	require.NoError(t, os.WriteFile(filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name), raw, 0o644))
}

func writeRustFile(t *testing.T, name string, text []byte) {
	path := filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name)
	require.NoError(t, os.WriteFile(path, append(text, '\n'), 0o644))
}
