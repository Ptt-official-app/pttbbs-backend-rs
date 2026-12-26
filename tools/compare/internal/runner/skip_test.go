package runner

import (
	"bytes"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

func skipped(r *Runner) string {
	var names []string
	for _, step := range r.Skipped {
		names = append(names, step.Step)
	}
	return strings.Join(names, ", ")
}

func TestAStepIsSkippedWhenSideBLacksWhatItNeeds(t *testing.T) {
	c := &Case{Name: "c", Modes: []env.Mode{env.Core}, Steps: []*Step{
		{Name: "log in", Status: status(200), Method: "GET", Path: "/", Save: []Save{{Name: "token", From: "body", Pattern: `token=(\w+)`}}},
		{Name: "uses it", Status: status(200), Method: "GET", Path: "/", Headers: map[string]Strings{"Cookie": {"token={{token}}"}},
			Save: []Save{{Name: "id", From: "body", Pattern: `(.*)`}}},
		{Name: "uses what that saved", Status: status(200), Method: "GET", Path: "/{{id}}"},
		{Name: "looks into it", Status: status(200), Method: "GET", Path: "/", Save: []Save{{Name: "jti", From: "token", Key: "token", Pattern: `(.*)`}}},
		{Name: "makes one of its own", Status: status(200), Method: "GET", Path: "/{{id}}", Mint: []Token{{Name: "id", Header: []byte(`{}`), Payload: []byte(`{}`)}}},
		{Name: "needs nothing", Status: status(200), Method: "GET", Path: "/"},
	}}
	if err := c.check(); err != nil {
		t.Fatal(err)
	}
	r := testRunner(t, "")
	r.values = [2]values{{"token": "old"}, {"token": "old"}}
	responses := [2]*protocol.Response{{Body: []byte("token=a")}, {Body: []byte("error")}}
	if err := r.save(c, c.Steps[0], responses, [2][]protocol.Record{}); err != nil {
		t.Fatal(err)
	}
	for _, step := range c.Steps[1:] {
		if _, err := r.skipWithoutValues(c, step); err != nil {
			t.Fatal(err)
		}
	}
	if got := skipped(r); got != "uses it, uses what that saved, looks into it" {
		t.Errorf("skipped %q", got)
	}
	if got := r.paths(); got != "log in save.token" {
		t.Errorf("found %q", got)
	}

	responses[1].Body = []byte("token=b")
	if err := r.save(c, c.Steps[0], responses, [2][]protocol.Record{}); err != nil {
		t.Fatal(err)
	}
	if again, err := r.skipWithoutValues(c, c.Steps[1]); err != nil || again {
		t.Errorf("the step is skipped although both sides have a value again: %v", err)
	}
}

func TestACaseIsWrongWhenSideALacksAValue(t *testing.T) {
	c, step := &Case{Name: "c"}, &Step{Name: "s"}
	r := testRunner(t, "")
	if err := r.keep(c, step, "token", [2]string{"", "b"}, [2]bool{false, true}); err == nil {
		t.Error("the value of side a may be missing")
	}
	// Side a may lack it because it did not do what a step before would have done.
	r.skip(c, step, "test")
	if err := r.keep(c, step, "token", [2]string{}, [2]bool{}); err != nil || r.paths() != "s save.token" || !r.lost["token"] {
		t.Errorf("after a skipped step: %v, found %q", err, r.paths())
	}
}

func TestAStepIsSkippedWhenSideBHasNothingToChange(t *testing.T) {
	nothing := fmt.Errorf("%w: no such key", env.ErrNothingToChange)
	broken := errors.New("the agent is gone")
	for name, test := range map[string]struct {
		failed [2]error
		runs   bool
		fails  bool
	}{
		"both have it":    {[2]error{}, true, false},
		"side b lacks it": {[2]error{nil, nothing}, false, false},
		"side a lacks it": {[2]error{nothing, nil}, false, true},
		"both lack it":    {[2]error{nothing, nothing}, false, true},
		"another error":   {[2]error{nil, broken}, false, true},
	} {
		r := testRunner(t, "")
		runs, err := r.prepared(&Case{Name: "c"}, &Step{Name: "s"}, test.failed)
		if runs != test.runs || (err != nil) != test.fails {
			t.Errorf("%s: got %t, %v", name, runs, err)
		}
		if isSkipped := !test.runs && !test.fails; (skipped(r) == "s") != isSkipped || (r.paths() == "s prepare") != isSkipped {
			t.Errorf("%s: skipped %q, found %q", name, skipped(r), r.paths())
		}
	}
}

func TestATamperMaySkipALaterStep(t *testing.T) {
	tampers := []*Tamper{{Case: "c", Step: "s", Expect: []string{"save.x"}, Later: []Consequence{{Step: "t", Skipped: true}}}}
	findings := []Finding{{Case: "c", Step: "s"}}
	findings[0].Path = "save.x"
	if problems := CheckTampers(tampers, findings, []Skipped{{Case: "c", Step: "t"}}); len(problems) != 0 {
		t.Errorf("got %q", problems)
	}
	if problems := CheckTampers(tampers, findings, []Skipped{{Case: "c", Step: "u"}}); len(problems) != 2 {
		t.Errorf("got %q", problems)
	}
}

func TestDifferencesAndSkippedStepsAreWrittenAtOnce(t *testing.T) {
	r := testRunner(t, "")
	var written bytes.Buffer
	r.differences = &written

	r.report("case", "step", []diff.Difference{{Path: "response.status", A: "200", B: "500"}})
	r.skip(&Case{Name: "case"}, &Step{Name: "next"}, "needs token")

	for _, text := range []string{"case/step: response.status", "skipped: case/next: needs token"} {
		if !strings.Contains(written.String(), text) {
			t.Errorf("%q is not in %q", text, written.String())
		}
	}
}
