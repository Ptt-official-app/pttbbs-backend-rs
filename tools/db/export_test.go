package db

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/event"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
	"go.mongodb.org/mongo-driver/mongo/writeconcern"
)

type rustDocument struct {
	Name    string   `bson:"name"`
	Count   int      `bson:"count"`
	Omitted string   `bson:"omitted,omitempty"`
	Nil     []string `bson:"nil"`
	Empty   []string `bson:"empty"`
}

// TestRustFixtures writes the commands that each operation of a Collection sends to MongoDB, and
// the hashes of the Lua scripts.
func TestRustFixtures(t *testing.T) {
	sent := []bson.D{}
	monitor := &event.CommandMonitor{Started: func(_ context.Context, e *event.CommandStartedEvent) {
		command := bson.D{}
		require.NoError(t, bson.Unmarshal(e.Command, &command))
		sent = append(sent, withoutSession(command))
	}}
	ctx := context.Background()
	mongoClient, err := mongo.Connect(ctx, options.Client().ApplyURI("mongodb://127.0.0.1:27017"), options.Client().SetWriteConcern(writeconcern.Majority()), options.Client().SetMonitor(monitor))
	require.NoError(t, err)
	dbname := os.Getenv("PTTBBS_TEST_MONGO_DBNAME")
	require.Regexp(t, "^devptt_test_", dbname)
	database := mongoClient.Database(dbname)
	require.NoError(t, database.Drop(ctx))
	defer func() { require.NoError(t, database.Drop(ctx)) }()

	client := &Client{ctx: ctx, c: mongoClient, db: database, coll: map[string]*Collection{}}
	c := client.Collection("documents")

	filter := bson.M{"name": "a"}
	update := &rustDocument{Name: "a", Count: 1, Empty: []string{}}
	operators := bson.M{"$unset": bson.M{"count": true}}
	pairs := []*UpdatePair{{Filter: filter, Update: update}, {Filter: bson.M{"name": "b"}, Update: &rustDocument{Name: "b"}}}
	operatorPairs := []*UpdatePair{{Filter: filter, Update: operators}}
	project := map[string]bool{"name": true}
	found := []*rustDocument{}

	cases := []struct {
		name string
		run  func() error
	}{
		{"CreateOnly", func() error { _, err := c.CreateOnly(filter, update); return err }},
		{"UpdateOneOnly", func() error { _, err := c.UpdateOneOnly(filter, update); return err }},
		{"UpdateOneOnlyNoSet", func() error { _, err := c.UpdateOneOnlyNoSet(filter, operators); return err }},
		{"FindOneAndUpdate old", func() error { _, err := c.FindOneAndUpdate(filter, update, false); return err }},
		{"FindOneAndUpdate new", func() error { _, err := c.FindOneAndUpdate(filter, update, true); return err }},
		{"FindOneAndUpdateNoSet old", func() error { _, err := c.FindOneAndUpdateNoSet(filter, operators, false); return err }},
		{"FindOneAndUpdateNoSet new", func() error { _, err := c.FindOneAndUpdateNoSet(filter, operators, true); return err }},
		{"UpdateManyOnly", func() error { _, err := c.UpdateManyOnly(filter, update); return err }},
		{"UpdateManyOnlyNoSet", func() error { _, err := c.UpdateManyOnlyNoSet(filter, operators); return err }},
		{"Update", func() error { _, err := c.Update(filter, update); return err }},
		{"BulkCreateOnly", func() error { _, err := c.BulkCreateOnly(pairs); return err }},
		{"BulkUpdateOneOnly", func() error { _, err := c.BulkUpdateOneOnly(pairs); return err }},
		{"BulkUpdateOneOnlyNoSet", func() error { _, err := c.BulkUpdateOneOnlyNoSet(operatorPairs); return err }},
		{"BulkUpdate", func() error { _, err := c.BulkUpdate(pairs); return err }},
		{"Find", func() error { return c.Find(filter, 0, &found, nil, nil) }},
		{"Find with options", func() error {
			return c.Find(filter, 3, &found, project, bson.D{{Key: "name", Value: 1}, {Key: "count", Value: -1}})
		}},
		{"Count", func() error { _, err := c.Count(filter, 0); return err }},
		{"Count with limit", func() error { _, err := c.Count(filter, 5); return err }},
		{"FindOne", func() error { return c.FindOne(filter, &rustDocument{}, nil) }},
		{"FindOne with projection", func() error { return c.FindOne(filter, &rustDocument{}, project) }},
		{"Aggregate", func() error {
			_, err := c.Aggregate(filter, bson.D{{Key: "_id", Value: "$name"}, {Key: "total", Value: bson.M{"$sum": "$count"}}})
			return err
		}},
		{"Remove", func() error { return c.Remove(filter) }},
		{"CreateIndex", func() error { return c.CreateIndex(&bson.D{{Key: "name", Value: 1}, {Key: "count", Value: 1}}, nil) }},
		{"CreateUniqueIndex", func() error { return c.CreateUniqueIndex(&bson.D{{Key: "name", Value: 1}}) }},
	}
	commands := bson.D{}
	for _, each := range cases {
		sent = []bson.D{}
		require.NoError(t, each.run(), each.name)
		commands = append(commands, bson.E{Key: each.name, Value: sent})
	}

	text, err := bson.MarshalExtJSONIndent(commands, true, false, "", " ")
	require.NoError(t, err)
	writeRustFixture(t, "commands.json", text)

	text, err = json.MarshalIndent(map[string]string{
		"RDB_DEL_IF_EQUAL_SCRIPT":     rdbDelIfEqualScript.Hash(),
		"RDB_INCR_WITH_EXPIRE_SCRIPT": rdbIncrWithExpireScript.Hash(),
	}, "", " ")
	require.NoError(t, err)
	writeRustFixture(t, "scripts.json", text)
}

// withoutSession removes what differs between two runs. Only the presence of the number that makes
// a write retryable is kept.
func withoutSession(command bson.D) bson.D {
	kept := bson.D{}
	for _, each := range command {
		switch each.Key {
		case "lsid", "$clusterTime", "$db":
		case "txnNumber":
			kept = append(kept, bson.E{Key: each.Key, Value: true})
		default:
			kept = append(kept, each)
		}
	}
	return kept
}

func writeRustFixture(t *testing.T, name string, text []byte) {
	path := filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name)
	require.NoError(t, os.WriteFile(path, append(text, '\n'), 0o644))
}
