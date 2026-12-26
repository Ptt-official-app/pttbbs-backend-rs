package dbcs

import (
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"testing"
	"unsafe"

	"go.mongodb.org/mongo-driver/bson"
)

// TestRustFixtures writes one BSON document for each test*_test.go, with its variables as fields,
// and others for the tables of the tests and the inputs that the tests take from random numbers.
// BSON is the only encoding that keeps all fields of a Rune and a Comment, the difference between
// nil and empty, and bytes that are not UTF-8.
func TestRustFixtures(t *testing.T) {
	setupTest()
	defer teardownTest()

	for file, vars := range rustFixtures {
		document := bson.D{}
		for _, name := range sortedKeys(vars) {
			document = append(document, bson.E{Key: name, Value: reflect.ValueOf(vars[name]).Elem().Interface()})
		}
		writeRustDocument(t, file, document)
	}

	// An entry is `<test>/<index of the row>/<field>`.
	tables := bson.D{}
	for _, name := range sortedKeys(rustTables) {
		rows := reflect.ValueOf(rustTables[name]())
		tables = append(tables, bson.E{Key: name, Value: rows.Len()})
		for idx := range rows.Len() {
			tables = appendFields(tables, fmt.Sprintf("%s/%d/", name, idx), rows.Index(idx), !testsOfVariables[name])
		}
	}
	writeRustDocument(t, "tables", tables)

	writeRustDocument(t, "alignments", rustAlignments())
	writeRustFile(t, "cases", rustSavedCases())
}

func sortedKeys[V any](m map[string]V) []string {
	keys := []string{}
	for key := range m {
		keys = append(keys, key)
	}
	slices.Sort(keys)
	return keys
}

// The slices in the tables of these tests are variables, which are exported already.
var testsOfVariables = map[string]bool{"TestParseComments": true}

// appendFields also reads the unexported fields of the row of a table, and joins the names of
// nested ones, such as `args.idx`.
func appendFields(document bson.D, prefix string, row reflect.Value, hasSlices bool) bson.D {
	for idx := range row.NumField() {
		field := row.Field(idx)
		field = reflect.NewAt(field.Type(), unsafe.Pointer(field.UnsafeAddr())).Elem()
		name := prefix + row.Type().Field(idx).Name
		if field.Kind() == reflect.Struct && field.Type().Name() == "args" {
			document = appendFields(document, name+".", field, hasSlices)
			continue
		}
		if field.Kind() != reflect.Slice || hasSlices {
			document = append(document, bson.E{Key: name, Value: field.Interface()})
		}
	}
	return document
}

func writeRustDocument(t *testing.T, file string, document bson.D) {
	raw, err := bson.Marshal(document)
	if err != nil {
		t.Fatalf("%s: %v", file, err)
	}

	for _, each := range document {
		decoded := reflect.New(reflect.TypeOf(each.Value))
		if err := bson.Raw(raw).Lookup(each.Key).Unmarshal(decoded.Interface()); err != nil {
			t.Errorf("%s: unable to read it back: %v", each.Key, err)
		} else if !reflect.DeepEqual(decoded.Elem().Interface(), each.Value) {
			t.Errorf("%s: another value is read back", each.Key)
		}
	}

	writeRustFile(t, file, raw)
}

func writeRustFile(t *testing.T, file string, raw []byte) {
	filename := filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), file+".bson")
	if err := os.WriteFile(filename, raw, 0o644); err != nil {
		t.Fatal(err)
	}
}
