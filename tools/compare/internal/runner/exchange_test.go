package runner

import (
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

func pairOf(write, read string) *Pair {
	return &Pair{What: "x", Case: "c", Write: write, Writes: []string{"mongo.user"}, Read: read, ReadCase: "c"}
}

func casesWith(names ...string) []*Case {
	c := &Case{Name: "c"}
	for _, name := range names {
		c.Steps = append(c.Steps, &Step{Name: name})
	}
	return []*Case{c}
}

func turnsOf(t *testing.T, cases []*Case, pairs ...*Pair) string {
	t.Helper()
	turn, err := turns(cases, pairs)
	if err != nil {
		t.Fatal(err)
	}
	var order strings.Builder
	for _, step := range cases[0].Steps {
		order.WriteByte("12"[turn[step]])
	}
	return order.String()
}

func TestTwoBackendsTakeTurns(t *testing.T) {
	if got := turnsOf(t, casesWith("a", "b", "c", "d", "e")); got != "12121" {
		t.Errorf("got %s", got)
	}
}

func TestTheOtherBackendReadsWhatOneWrote(t *testing.T) {
	cases := casesWith("write", "between", "read", "after")
	if got := turnsOf(t, cases, pairOf("write", "read")); got != "1221" {
		t.Errorf("got %s", got)
	}
	cases = append(cases, &Case{Name: "later", Steps: []*Step{{Name: "read"}}})
	later := pairOf("write", "read")
	later.ReadCase = "later"
	turn, err := turns(cases, []*Pair{later})
	if err != nil {
		t.Fatal(err)
	}
	if got := turn[cases[1].Steps[0]]; got != 1 || turn[cases[0].Steps[2]] != 0 {
		t.Errorf("a pair with another case: got %v", turn)
	}
}

func TestAStepCannotBeForBothBackends(t *testing.T) {
	pairs := []*Pair{pairOf("a", "c"), pairOf("b", "c")}
	if _, err := turns(casesWith("a", "b", "c"), pairs); err == nil {
		t.Error("the pairs were accepted")
	}
}

func TestLoadPairsRefusesMistakes(t *testing.T) {
	for name, text := range map[string]string{
		"no such case":      `{"what": "x", "case": "d", "write": "a", "writes": ["mongo.user"], "read": "b"}`,
		"no such step":      `{"what": "x", "case": "c", "write": "a", "writes": ["mongo.user"], "read": "z"}`,
		"read comes first":  `{"what": "x", "case": "c", "write": "b", "writes": ["mongo.user"], "read": "a"}`,
		"no such read case": `{"what": "x", "case": "c", "write": "a", "writes": [], "read": "b", "read_case": "d"}`,
		"nothing written":   `{"what": "x", "case": "c", "write": "a", "read": "b"}`,
	} {
		filename := filepath.Join(t.TempDir(), "exchange.json")
		if err := os.WriteFile(filename, []byte("["+text+"]"), 0o600); err != nil {
			t.Fatal(err)
		}
		if _, err := LoadPairs(filename, casesWith("a", "b")); err == nil {
			t.Errorf("%s: the file was accepted", name)
		}
	}
}

func databases(name, session string) *protocol.Snapshot {
	return &protocol.Snapshot{
		Collections: map[string]*protocol.Collection{
			"user": {Documents: raw(`{"name":"` + name + `"}`)}, "board": {Documents: raw(`{"a":1}`)},
		},
		Redis: map[string]*protocol.RedisValue{session: {Type: "string", Values: []string{"x"}}},
	}
}

func TestChangedNamesWhatAStepWrote(t *testing.T) {
	got := changed(databases("one", "access:1"), databases("two", "access:2"))
	if want := []string{"mongo.user", "redis.access"}; !slices.Equal(got, want) {
		t.Errorf("got %q", got)
	}
}

func TestAPairNeedsThatBothSidesWrote(t *testing.T) {
	for name, test := range map[string]struct {
		after [2]*protocol.Snapshot
		want  bool
	}{
		"both":   {[2]*protocol.Snapshot{databases("two", "a:1"), databases("two", "a:1")}, true},
		"side a": {[2]*protocol.Snapshot{databases("two", "a:1"), databases("one", "a:1")}, false},
		"other":  {[2]*protocol.Snapshot{databases("one", "a:2"), databases("one", "a:2")}, false},
	} {
		pair := pairOf("write", "read")
		r := &Runner{progress: io.Discard, Exchanges: []*Exchange{{Pair: pair}}, snapshots: test.after}
		c := casesWith("write", "read")[0]
		before := databases("one", "a:1")
		r.exchanged(c, c.Steps[0], [2]*protocol.Snapshot{before, before})
		r.turn = 1
		r.exchanged(c, c.Steps[1], test.after)
		if got := r.Exchanges[0]; got.WasRead != test.want || got.WasRead && (got.Writer != 0 || got.Reader != 1) {
			t.Errorf("%s: got %+v", name, got)
		}
	}
}
