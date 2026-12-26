package diff

import "testing"

func TestAnAllowedDifferenceIsAboutOneValue(t *testing.T) {
	entry := &Allowed{Case: "index", Path: "response.header.Server[*]", A: "x", B: "y", Reason: "a test"}
	if err := entry.compile(); err != nil {
		t.Fatal(err)
	}
	difference := Difference{Path: "response.header.Server[0]", A: "x", B: "y"}
	if !entry.Covers("index", "s", difference) {
		t.Error("the difference is not covered")
	}
	other := difference
	other.B = "z"
	if entry.Covers("index", "s", other) || entry.Covers("index v1", "s", difference) {
		t.Error("another difference is covered")
	}
}

func TestAnAllowedDifferenceCanBeAboutOneStep(t *testing.T) {
	entry := &Allowed{Case: "mail", Step: "greeting", Path: "response.status", A: "200", B: "500", Reason: "a test"}
	if err := entry.compile(); err != nil {
		t.Fatal(err)
	}
	difference := Difference{Path: "response.status", A: "200", B: "500"}
	if !entry.Covers("mail", "greeting", difference) {
		t.Error("the difference is not covered")
	}
	if entry.Covers("mail", "login", difference) {
		t.Error("another step is covered")
	}
}

func TestAnAllowedPatternIsAboutOneKindOfDifference(t *testing.T) {
	entry := &Allowed{
		Case: "log*", Path: "redis.*.value.exp", PatternA: `".*\+08:00"`, PatternB: `".*Z"`, Note: noteZone, Reason: "a test",
	}
	if err := entry.compile(); err != nil {
		t.Fatal(err)
	}
	const a, b = `"2026-12-26T12:00:00.1+08:00"`, `"2026-12-26T04:00:00.1Z"`
	const path = "redis.opaccess.value.exp"
	for name, test := range map[string]struct {
		caseName   string
		difference Difference
		want       bool
	}{
		"covered":       {"login", Difference{Path: path, A: a, B: b, Note: noteZone}, true},
		"another case":  {"index", Difference{Path: path, A: a, B: b, Note: noteZone}, false},
		"another path":  {"login", Difference{Path: "redis.opaccess.value.iat", A: a, B: b, Note: noteZone}, false},
		"an hour off":   {"login", Difference{Path: path, A: a, B: b, Note: "more than 5 apart"}, false},
		"whole seconds": {"login", Difference{Path: path, A: a, B: b, Note: noteFraction}, false},
		"other way":     {"login", Difference{Path: path, A: b, B: a, Note: noteZone}, false},
	} {
		if entry.Covers(test.caseName, "s", test.difference) != test.want {
			t.Errorf("%s: want %t", name, test.want)
		}
	}
}

func TestAnAllowedDifferenceHasToBeNarrow(t *testing.T) {
	for name, entry := range map[string]Allowed{
		"no reason":           {Case: "a", Path: "b", A: "1", B: "2"},
		"no case":             {Path: "b", A: "1", B: "2", Reason: "x"},
		"no values":           {Case: "a", Path: "b", Reason: "x"},
		"one pattern":         {Case: "a", Path: "b", PatternA: ".*", Reason: "x"},
		"step of a database":  {Case: "a", Step: "s", Path: "mongo.user", A: "1", B: "2", Reason: "x"},
		"values and patterns": {Case: "a", Path: "b", A: "1", B: "2", PatternA: "1", PatternB: "2", Reason: "x"},
	} {
		if err := entry.compile(); err == nil {
			t.Errorf("%s: the entry was accepted", name)
		}
	}
}
