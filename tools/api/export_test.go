package api

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// TestRustVars writes the package variables of the tests as the fields of one BSON document, the
// only encoding that keeps bytes that are not UTF-8 and the difference between nil and empty.
func TestRustVars(t *testing.T) {
	types.SetIsTest("api")
	defer types.UnsetIsTest("api")
	initTest()

	names := []string{}
	for name := range rustVars {
		names = append(names, name)
	}
	slices.Sort(names)
	document := bson.D{}
	for _, name := range names {
		value := reflect.ValueOf(rustVars[name]).Elem()
		document = append(document, bson.E{Key: name, Value: value.Interface()})
	}
	raw, err := bson.Marshal(document)
	require.NoError(t, err)
	writeRustFile(t, "testcases.bson", raw)
}

func writeRustFile(t *testing.T, name string, content []byte) {
	filename := filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name)
	require.NoError(t, os.WriteFile(filename, content, 0o644))
}

// writeRustJSON writes one case on each line, so that a change is easy to read.
func writeRustJSON[T any](t *testing.T, name string, cases []T) {
	content := []byte("[\n")
	for idx, each := range cases {
		line, err := json.Marshal(each)
		require.NoError(t, err)
		if idx > 0 {
			content = append(content, ",\n"...)
		}
		content = append(content, line...)
	}
	writeRustFile(t, name, append(content, "\n]\n"...))
}
