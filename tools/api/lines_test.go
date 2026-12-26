package api

import (
	"encoding/json"
	"fmt"
	"testing"

	pttbbsapi "github.com/Ptt-official-app/go-pttbbs/api"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
)

// rustLinesCase is an article without a prefix. `Body` is what go-pttbbs gets of it.
type rustLinesCase struct {
	Content   [][]*types.Rune `json:"content"`
	Signature []byte          `json:"signature"`
	Comments  [][]byte        `json:"comments"`
	Body      string          `json:"body"`
}

// TestRustLines writes the articles that editArticleCompileContent sends to go-pttbbs. A line that
// is nil is null in JSON, and an empty one is not.
func TestRustLines(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	texts := [][]byte{nil, {}, []byte("a"), []byte("a\nb"), []byte("a\n"), []byte("\n"), []byte("a\n\nb"), []byte("\na")}
	cases := []*rustLinesCase{{}, {Content: [][]*types.Rune{nil, {}, {{Utf8: "x", Color0: types.DefaultColor, Color1: types.DefaultColor}}}}}
	for _, text := range texts {
		cases = append(cases, &rustLinesCase{Signature: text}, &rustLinesCase{Signature: []byte("--"), Comments: [][]byte{text}})
	}
	cases = append(cases, &rustLinesCase{Comments: texts}, &rustLinesCase{Signature: []byte{}, Comments: [][]byte{nil, nil}})

	for idx, each := range cases {
		require.NoError(t, schema.RustEmptyDatabases())
		comments := []*schema.Comment{}
		for idx, dbcs := range each.Comments {
			comments = append(comments, &schema.Comment{BBoardID: "10_board", ArticleID: "article", CommentID: types.CommentID(fmt.Sprintf("comment%d", idx)), DBCS: dbcs})
		}
		require.NoError(t, schema.UpdateComments(comments, 1))

		content, err := editArticleCompileContent("10_board", "article", each.Content, nil, each.Signature)
		require.NoError(t, err, idx)
		body, err := json.Marshal(&pttbbsapi.EditArticleParams{Content: content})
		require.NoError(t, err)
		each.Body = string(body)
		// It has been given a DBCS.
		for _, line := range each.Content {
			for _, each := range line {
				each.DBCS = nil
			}
		}
	}
	writeRustJSON(t, "lines.json", cases)
}
