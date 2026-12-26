package schema

import (
	"context"
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// rustOwnerComment has an owner that is not valid UTF-8: Big5, a lone byte and the start of a character.
// It is apart from rustComments, because extended JSON cannot hold such a text.
func rustOwnerComment() *Comment {
	return &Comment{
		BBoardID: "1_board", ArticleID: "owner", CommentID: "owner", Owner: "a\xa4\xa4 \xff中\xe4\xb8",
		CreateTime: rustNow, SortTime: rustNow, UpdateNanoTS: rustNow,
	}
}

func readRustCommentOwner(t *testing.T) {
	expected := rustOwnerComment()
	comments, err := GetComments("1_board", "owner", 0, "", false, 10)
	require.NoError(t, err)
	require.Equal(t, []*Comment{expected}, comments)
	summaries, err := GetCommentSummaries("1_board", "owner", rustNow, rustNow+1)
	require.NoError(t, err)
	require.Len(t, summaries, 1)
	require.Equal(t, expected.Owner, summaries[0].Owner)
}

// writeRustCommentOwner writes the document that MongoDB has, and the comment as JSON. The fields of
// the document are sorted, because the first ones come from a filter that is a map.
func writeRustCommentOwner(t *testing.T, database *mongo.Database) {
	require.NoError(t, UpdateComments([]*Comment{rustOwnerComment()}, rustNow))
	readRustCommentOwner(t)
	opts := options.FindOne().SetProjection(bson.M{"_id": 0})
	stored, err := database.Collection("comment").FindOne(context.Background(), bson.M{"cid": "owner"}, opts).Raw()
	require.NoError(t, err)
	elements, err := stored.Elements()
	require.NoError(t, err)
	slices.SortFunc(elements, func(a, b bson.RawElement) int { return strings.Compare(a.Key(), b.Key()) })
	sorted := bson.D{}
	for _, each := range elements {
		sorted = append(sorted, bson.E{Key: each.Key(), Value: each.Value()})
	}
	text, err := json.Marshal(rustOwnerComment())
	require.NoError(t, err)
	raw, err := bson.Marshal(bson.D{{Key: "stored", Value: sorted}, {Key: "json", Value: string(text)}})
	require.NoError(t, err)
	writeRustBSON(t, "comment_owner.bson", raw)
	emptyRustDatabases(t, database)
}

// TestRustWriteCommentOwner leaves the comment for the Rust version.
func TestRustWriteCommentOwner(t *testing.T) {
	connectRust(t)
	require.NoError(t, UpdateComments([]*Comment{rustOwnerComment()}, rustNow))
}

// TestRustReadCommentOwner reads the comment of the Rust version.
func TestRustReadCommentOwner(t *testing.T) {
	connectRust(t)
	readRustCommentOwner(t)
}
