package runner

import (
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

func TestAListIsNotEmptyUnlessTheCaseSaysSo(t *testing.T) {
	for name, test := range map[string]struct {
		status int
		body   string
		empty  bool
		found  string
	}{
		"a list":            {200, `{"list":[1]}`, false, ""},
		"an empty list":     {200, `{"list":[],"next_idx":""}`, false, "s response.body.list"},
		"null":              {200, `{"list":null}`, false, "s response.body.list"},
		"no content":        {200, `{"content":[]}`, false, "s response.body.content"},
		"empty as expected": {200, `{"list":[]}`, true, ""},
		"not empty":         {200, `{"list":[1]}`, true, "s response.body.list"},
		"another field":     {200, `{"moderators":[]}`, false, ""},
		"text":              {200, `{"content":"","list":{}}`, false, ""},
		"an error":          {404, `{"list":[]}`, false, ""},
		"no JSON":           {200, `<html>`, false, ""},
	} {
		r := testRunner(t, "")
		response := &protocol.Response{Status: test.status, Body: []byte(test.body)}
		r.checkLists("c", &Step{Name: "s", Empty: test.empty}, [2]*protocol.Response{response, response})
		if got := r.paths(); got != test.found {
			t.Errorf("%s: found %q, want %q", name, got, test.found)
		}
	}
}

func TestAnEmptyListDoesNotCoverAnEndpoint(t *testing.T) {
	routes := []env.Route{{Method: "GET", Path: "/a"}}
	step := &Step{Status: status(200), Method: "GET", Path: "/a", Empty: true}
	coverage := Cover(routes, []*Case{{Modes: []env.Mode{env.Core}, Steps: []*Step{step}}}, false)
	if len(coverage.WithoutSuccess) != 1 || len(coverage.WithoutFailure) != 1 {
		t.Errorf("got %+v", coverage)
	}
}
