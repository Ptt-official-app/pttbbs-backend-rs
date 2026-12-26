package agent

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
	"github.com/go-redis/redis/v8"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// databaseName is the one in etc/production.ini.
const databaseName = "compare"

// state reads the databases of the side. Nothing else but the backend writes to them.
type state struct {
	mongo *mongo.Database
	redis *redis.Client
}

func newState() *state { return &state{} }

func (s *state) connect(ctx context.Context) error {
	if s.mongo == nil {
		client, err := mongo.Connect(ctx, options.Client().ApplyURI("mongodb://mongo:27017"))
		if err != nil {
			return err
		}
		s.mongo = client.Database(databaseName)
		s.redis = redis.NewClient(&redis.Options{Addr: "redis:6379"})
	}
	return nil
}

func (s *state) snapshot() (*protocol.Snapshot, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	if err := s.connect(ctx); err != nil {
		return nil, err
	}
	collections, err := s.collections(ctx)
	if err != nil {
		return nil, err
	}
	values, err := s.values(ctx)
	if err != nil {
		return nil, err
	}
	return &protocol.Snapshot{Collections: collections, Redis: values}, nil
}

func (s *state) collections(ctx context.Context) (map[string]*protocol.Collection, error) {
	names, err := s.mongo.ListCollectionNames(ctx, bson.D{})
	if err != nil {
		return nil, err
	}
	collections := map[string]*protocol.Collection{}
	for _, name := range names {
		documents, err := s.mongo.Collection(name).Find(ctx, bson.D{}, options.Find().SetSort(bson.D{{Key: "$natural", Value: 1}}))
		if err != nil {
			return nil, err
		}
		indexes, err := s.mongo.Collection(name).Indexes().List(ctx)
		if err != nil {
			return nil, err
		}
		collection := &protocol.Collection{}
		if collection.Documents, err = extendedJSON(ctx, documents); err != nil {
			return nil, err
		}
		if collection.Indexes, err = extendedJSON(ctx, indexes); err != nil {
			return nil, err
		}
		collections[name] = collection
	}
	return collections, nil
}

func extendedJSON(ctx context.Context, cursor *mongo.Cursor) ([]json.RawMessage, error) {
	defer cursor.Close(ctx)
	var all []json.RawMessage
	for cursor.Next(ctx) {
		text, err := bson.MarshalExtJSON(cursor.Current, true, false)
		if err != nil {
			return nil, err
		}
		all = append(all, text)
	}
	return all, cursor.Err()
}

func (s *state) values(ctx context.Context) (map[string]*protocol.RedisValue, error) {
	values := map[string]*protocol.RedisValue{}
	keys := s.redis.Scan(ctx, 0, "*", 1000).Iterator()
	for keys.Next(ctx) {
		value, err := s.value(ctx, keys.Val())
		if errors.Is(err, redis.Nil) {
			// It expired since the scan.
			continue
		}
		if err != nil {
			return nil, err
		}
		values[keys.Val()] = value
	}
	return values, keys.Err()
}

func (s *state) value(ctx context.Context, key string) (*protocol.RedisValue, error) {
	kind, err := s.redis.Type(ctx, key).Result()
	if err != nil {
		return nil, err
	}
	value := &protocol.RedisValue{Type: kind}
	switch kind {
	case "none":
		return nil, redis.Nil
	case "string":
		text, err := s.redis.Get(ctx, key).Result()
		if err != nil {
			return nil, err
		}
		value.Values = []string{text}
	case "set":
		if value.Values, err = s.redis.SMembers(ctx, key).Result(); err != nil {
			return nil, err
		}
		slices.Sort(value.Values)
	default:
		// The backend uses no other type. One that turns up has to be read before it can be compared.
		return nil, fmt.Errorf("the Redis key %s has the type %s, which the tool cannot read", key, kind)
	}
	left, err := s.redis.PTTL(ctx, key).Result()
	if err != nil {
		return nil, err
	}
	value.TTL = -1
	if left == -2 {
		return nil, redis.Nil
	}
	if left >= 0 {
		value.TTL = left.Milliseconds()
	}
	return value, nil
}

// errNothingToChange is for databases that lack what a case wants to change.
var errNothingToChange = errors.New("nothing to change")

// prepare makes the changes in their order, or only checks that each of them finds what it changes.
func (s *state) prepare(changes []protocol.Change, check bool) error {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	if err := s.connect(ctx); err != nil {
		return err
	}
	for _, change := range changes {
		var err error
		if change.Collection != "" {
			err = s.changeDocument(ctx, change, check)
		} else {
			err = s.changeKey(ctx, change, check)
		}
		if err != nil {
			return fmt.Errorf("%s%s: %w", change.Collection, change.Key, err)
		}
	}
	return nil
}

func (s *state) changeDocument(ctx context.Context, change protocol.Change, check bool) error {
	collection := s.mongo.Collection(change.Collection)
	if change.Insert != nil {
		var document bson.D
		if err := bson.UnmarshalExtJSON(change.Insert, true, &document); err != nil {
			return err
		}
		if check {
			return nil
		}
		_, err := collection.InsertOne(ctx, document)
		return err
	}
	var filter, set bson.D
	if err := bson.UnmarshalExtJSON(change.Filter, true, &filter); err != nil {
		return err
	}
	if count, err := collection.CountDocuments(ctx, filter); err != nil {
		return err
	} else if count != 1 {
		return fmt.Errorf("%w: %d documents are like %s, not 1", errNothingToChange, count, change.Filter)
	}
	if check {
		return nil
	}
	if change.Delete {
		_, err := collection.DeleteOne(ctx, filter)
		return err
	}
	if err := bson.UnmarshalExtJSON(change.Set, true, &set); err != nil {
		return err
	}
	_, err := collection.UpdateOne(ctx, filter, bson.D{{Key: "$set", Value: set}})
	return err
}

func (s *state) changeKey(ctx context.Context, change protocol.Change, check bool) error {
	if change.Delete {
		there, err := s.redis.Exists(ctx, change.Key).Result()
		if err == nil && there != 1 {
			return fmt.Errorf("%w: there is no such key", errNothingToChange)
		}
		if err != nil || check {
			return err
		}
		return s.redis.Del(ctx, change.Key).Err()
	}
	pattern, err := regexp.Compile(change.Pattern)
	if err != nil {
		return err
	}
	text, err := s.redis.Get(ctx, change.Key).Result()
	if errors.Is(err, redis.Nil) {
		return fmt.Errorf("%w: there is no such key", errNothingToChange)
	}
	if err != nil {
		return err
	}
	if len(pattern.FindAllString(text, -1)) != 1 {
		return fmt.Errorf("%w: the value does not have %s exactly once", errNothingToChange, change.Pattern)
	}
	if check {
		return nil
	}
	return s.redis.Set(ctx, change.Key, pattern.ReplaceAllLiteralString(text, change.With), redis.KeepTTL).Err()
}

func (s *state) tamper(tamper *protocol.Tamper) error {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	if err := s.connect(ctx); err != nil {
		return err
	}
	switch tamper.Kind {
	case protocol.TamperMongo:
		old := tamper.Old
		if old == "" {
			old = `{"$exists": true}`
		}
		var values struct{ Old, New bson.RawValue }
		text := fmt.Sprintf(`{"old": %s, "new": %s}`, old, tamper.New)
		if err := bson.UnmarshalExtJSON([]byte(text), true, &values); err != nil {
			return err
		}
		result, err := s.mongo.Collection(tamper.Target).UpdateOne(ctx,
			bson.D{{Key: tamper.Field, Value: values.Old}},
			bson.D{{Key: "$set", Value: bson.D{{Key: tamper.Field, Value: values.New}}}})
		if err == nil && result.ModifiedCount != 1 {
			return fmt.Errorf("no document of %s has the %s %s", tamper.Target, tamper.Field, tamper.Old)
		}
		return err
	case protocol.TamperMongoDocument:
		var document bson.D
		if err := bson.UnmarshalExtJSON([]byte(tamper.New), true, &document); err != nil {
			return err
		}
		_, err := s.mongo.Collection(tamper.Target).InsertOne(ctx, document)
		return err
	case protocol.TamperRedisKey:
		return s.redis.Set(ctx, tamper.Target, tamper.New, 0).Err()
	case protocol.TamperMongoIndex:
		_, err := s.mongo.Collection(tamper.Target).Indexes().DropOne(ctx, tamper.Field)
		return err
	}

	keys, err := s.redis.Keys(ctx, tamper.Target).Result()
	if err != nil {
		return err
	}
	if len(keys) != 1 {
		return fmt.Errorf("%d Redis keys match %s, not 1", len(keys), tamper.Target)
	}
	if tamper.Kind == protocol.TamperRedisTTL {
		return s.redis.PExpire(ctx, keys[0], time.Duration(tamper.Milliseconds)*time.Millisecond).Err()
	}
	text, err := s.redis.Get(ctx, keys[0]).Result()
	if err != nil {
		return err
	}
	if !strings.Contains(text, tamper.Old) {
		return fmt.Errorf("the Redis key %s does not contain %s", keys[0], tamper.Old)
	}
	return s.redis.Set(ctx, keys[0], strings.Replace(text, tamper.Old, tamper.New, 1), redis.KeepTTL).Err()
}
