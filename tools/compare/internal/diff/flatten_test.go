package diff

import (
	"slices"
	"testing"
)

func TestFlattenJSONKeepsTheTextOfEachValue(t *testing.T) {
	facts, ok := flattenJSON(".body", []byte(`{"a": 1.0, "b": ["\u003c", null], "c": {}, "d": {"$numberLong": "7"}}`))
	want := []Fact{
		{".body.a", "1.0"},
		{".body.b[0]", `"\u003c"`},
		{".body.b[1]", "null"},
		{".body.c", "{}"},
		{".body.d", `{"$numberLong": "7"}`},
		{".body#layout", `{a: _, b: [_, _], c: {}, d: _}`},
	}
	if !ok || !slices.Equal(facts, want) {
		t.Fatalf("got %q, want %q", facts, want)
	}
}

func TestFlattenJSONRefusesOtherText(t *testing.T) {
	for _, text := range []string{"", "<html>", `{"a": 1`, `{} {}`} {
		if facts, ok := flattenJSON("", []byte(text)); ok {
			t.Errorf("%q became %q", text, facts)
		}
	}
}

func TestFlattenJSONReadsScalars(t *testing.T) {
	for _, text := range []string{"12", "true", `"a \" b"`, "null"} {
		facts, ok := flattenJSON("", []byte(text))
		if !ok || facts[0].Value != text {
			t.Errorf("%s became %q", text, facts)
		}
	}
}
