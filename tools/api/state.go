package schema

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/db"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"go.mongodb.org/mongo-driver/bson"
)

// RustDocuments returns the documents of the collections that the account handlers use, as extended
// JSON with sorted keys and without their ids.
func RustDocuments() (documents map[string][]string, err error) {
	documents = map[string][]string{}
	collections := map[string]*db.Collection{"user": User_c, "user_email": UserEmail_c, "user_id_email": UserIDEmail_c, "client": Client_c, "user_visit": UserVisit_c}
	for name, collection := range collections {
		found := []bson.M{}
		if err := collection.Find(bson.M{}, 0, &found, nil, nil); err != nil {
			return nil, err
		}
		for _, each := range found {
			delete(each, "_id")
			raw, err := bson.MarshalExtJSON(each, true, false)
			if err != nil {
				return nil, err
			}
			var value any
			if err := json.Unmarshal(raw, &value); err != nil {
				return nil, err
			}
			text := &strings.Builder{}
			encoder := json.NewEncoder(text)
			encoder.SetEscapeHTML(false)
			if err := encoder.Encode(value); err != nil {
				return nil, err
			}
			documents[name] = append(documents[name], strings.TrimSpace(text.String()))
		}
	}
	return documents, nil
}

// RustRedis returns a line for each value: its key, the seconds until it expires, and the value.
func RustRedis() (lines []string, err error) {
	ctx := context.Background()
	keys, err := rdb.Keys(ctx, "*").Result()
	if err != nil {
		return nil, err
	}
	for _, key := range keys {
		var values []string
		if kind, err := rdb.Type(ctx, key).Result(); err != nil {
			return nil, err
		} else if kind == "set" {
			values, err = rdb.SMembers(ctx, key).Result()
			if err != nil {
				return nil, err
			}
		} else {
			value, err := rdb.Get(ctx, key).Result()
			if err != nil {
				return nil, err
			}
			values = []string{value}
		}
		ttl, err := rdb.TTL(ctx, key).Result()
		if err != nil {
			return nil, err
		}
		// The seconds since it was stored do not count.
		seconds := (int64(ttl/time.Second) + 15) / 20 * 20
		for _, value := range values {
			lines = append(lines, fmt.Sprintf("%v %vs %v", key, seconds, value))
		}
	}
	return lines, nil
}

// RustStoreAvatar gives a user what only the new version of the site has.
func RustStoreAvatar(username string, avatar []byte, updateNanoTS types.NanoTS) error {
	_, err := User_c.UpdateOneOnly(bson.M{USER_USERNAME_b: username}, bson.M{"avatar": avatar, "avatar_nano_ts": updateNanoTS})
	return err
}
