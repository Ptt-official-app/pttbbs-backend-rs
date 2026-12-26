package schema

import (
	"context"

	"github.com/Ptt-official-app/pttbbs-backend/db"
	"go.mongodb.org/mongo-driver/bson"
)

// Collection.Remove refuses an empty query.
var rustEverything = bson.M{"_id": bson.M{"$exists": true}}

// RustEmptyDatabases empties what ConnectRustSlot has opened.
func RustEmptyDatabases() error {
	for _, collection := range []*db.Collection{User_c, UserVisit_c, UserBoard_c, Board_c, Article_c, Comment_c, Client_c, UserArticle_c, ContentBlock_c, ManArticle_c, ManContentBlock_c, UserFavorites_c, UserFavoritesMeta_c, UserEmail_c, UserIDEmail_c} {
		if err := collection.Remove(rustEverything); err != nil {
			return err
		}
	}
	return rdb.FlushDB(context.Background()).Err()
}

// RustEmptyReads removes when the users have read the boards and the articles.
func RustEmptyReads() error {
	if err := UserBoard_c.Remove(rustEverything); err != nil {
		return err
	}
	return UserArticle_c.Remove(rustEverything)
}

func RustTitleRegex(title string) []string {
	return articleTitleToTitleRegex(title)
}

// RustTakeUserVisits returns the actions of the visits, and removes them.
func RustTakeUserVisits() (actions []string, err error) {
	visits := []*UserVisit{}
	if err := UserVisit_c.Find(bson.M{}, 0, &visits, nil, nil); err != nil {
		return nil, err
	}
	actions = []string{}
	for _, each := range visits {
		actions = append(actions, string(each.UserID)+" "+each.Action)
	}
	return actions, UserVisit_c.Remove(rustEverything)
}

// RustChangeAccessTokens gives the first token to somebody else, and stores null for the second one.
func RustChangeAccessTokens(otherSubject string, null string) error {
	ctx := context.Background()
	token, err := GetOIDCAccessToken(otherSubject)
	if err != nil {
		return err
	}
	if err := rdb.Set(ctx, RDB_PREFIX_OIDC_OP_ACCESS_TOKEN+null, "null", 0).Err(); err != nil {
		return err
	}
	if err := DeleteOIDCAccessToken(otherSubject); err != nil {
		return err
	}
	token.Subject = "somebody"
	return SetOIDCAccessToken(token)
}
