package runner

import (
	"encoding/json"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

const tool = "../.."

func status(code int) *int { return &code }

func TestTheDataFilesAreValid(t *testing.T) {
	cases, err := LoadCases(filepath.Join(tool, "cases"))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := diff.LoadRules(filepath.Join(tool, "rules.json")); err != nil {
		t.Error(err)
	}
	if _, err := diff.LoadAllowed(filepath.Join(tool, "allowed.json")); err != nil {
		t.Error(err)
	}
	if _, err := LoadMinimum(filepath.Join(tool, "minimum.json")); err != nil {
		t.Error(err)
	}
	pairs, err := LoadPairs(filepath.Join(tool, "exchange.json"), cases)
	if err != nil {
		t.Error(err)
	}
	if _, err := turns(cases, pairs); err != nil {
		t.Error(err)
	}
	if _, err := LoadTampers(filepath.Join(tool, "selftest.json"), cases); err != nil {
		t.Error(err)
	}
}

func TestLoadCasesRefusesMistakes(t *testing.T) {
	for name, text := range map[string]string{
		"unknown field": `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "metod": "GET", "path": "/"}]}]`,
		"no path":       `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "method": "GET"}]}]`,
		"unknown mode":  `[{"name": "a", "modes": ["cor"], "steps": [{"name": "s", "status": 200, "metrics": true}]}]`,
		"same step":     `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "metrics": true}, {"name": "s", "status": 200, "metrics": true}]}]`,
		"no status":     `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "metrics": true}]}]`,
		"no case":       `[]`,
		"no such failure": `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "method": "GET", "path": "/",
			"upstream": [{"server": "mail", "kind": "hang"}]}]}]`,
		"two changes":           `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "method": "GET", "path": "/", "prepare": [{"collection": "user", "filter": {}, "set": {}, "delete": true}]}]}]`,
		"insert with filter":    `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "method": "GET", "path": "/", "prepare": [{"collection": "user", "filter": {}, "insert": {}}]}]}]`,
		"delete without filter": `[{"name": "a", "modes": ["core"], "steps": [{"name": "s", "status": 200, "method": "GET", "path": "/", "prepare": [{"collection": "user", "delete": true}]}]}]`,
	} {
		directory := t.TempDir()
		if err := os.WriteFile(filepath.Join(directory, "a.json"), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		if _, err := LoadCases(directory); err == nil {
			t.Errorf("%s: the file was accepted", name)
		}
	}
}

func TestSavedValuesAreFilledIn(t *testing.T) {
	step := &Step{Method: "POST", Path: "/a/{{one}}", Headers: map[string]Strings{"Cookie": {"x={{two}}"}}, JSON: []byte(`{"v":"{{two}}"}`)}
	saved := values{"one": "1", "two": "2"}
	request, err := saved.request(step, "198.51.100.1")
	if err != nil {
		t.Fatal(err)
	}
	if request.URL != env.BackendURL+"/a/1" || request.Header.Get("Cookie") != "x=2" ||
		string(request.Body) != `{"v":"2"}` || request.Header.Get("X-Forwarded-For") != "198.51.100.1" {
		t.Errorf("got %+v with the body %s", request, request.Body)
	}
	if _, err := (values{"one": "1"}).request(step, ""); err == nil || !strings.Contains(err.Error(), "two") {
		t.Errorf("a value that was never saved gave the error %v", err)
	}
}

func TestSaveFindsValuesWhereTheyAre(t *testing.T) {
	response := &protocol.Response{Body: []byte(`{"id":"7"}`), Header: http.Header{
		"Location": {"/next?code=abc"}, "Set-Cookie": {"a=1; Path=/", "b=2; Path=/"}}}
	mails := []*protocol.Mail{{Data: []byte("Content-Transfer-Encoding: base64\r\n\r\nY29kZSAxMjM0NTY=\r\n")}}
	for want, save := range map[string]Save{
		"7":      {From: "body", Pattern: `"id":"(\d)"`},
		"abc":    {From: "header", Key: "Location", Pattern: `code=(\w+)`},
		"2":      {From: "cookie", Key: "b"},
		"123456": {From: "mail", Pattern: `code (\d{6})`},
		"j1":     {From: "token", Key: "token", Pattern: `"jti":"(\w+)"`},
	} {
		c := &Case{Name: "c", Modes: []env.Mode{env.Core}, Steps: []*Step{{Name: "s", Status: status(200), Metrics: true, Save: []Save{save}}}}
		if err := c.check(); err != nil {
			t.Fatal(err)
		}
		if got, ok := c.Steps[0].Save[0].find(response, mails, values{"token": "e30.eyJqdGkiOiJqMSJ9.x"}); !ok || got != want {
			t.Errorf("%s: got %q", save.From, got)
		}
	}
}

func TestCoverFollowsTheRouter(t *testing.T) {
	routes := []env.Route{
		{Method: "GET", Path: "/api/user/me"},
		{Method: "GET", Path: "/api/user/:name"},
		{Method: "POST", Path: "/api/user/me"},
		{Method: "GET", Path: "/api/user/:name/mails"},
		{Method: "GET", Path: "/api/oidc/*path"},
		{Method: "POST", Path: "/api/oidc/*path"},
	}
	cases := []*Case{{Modes: []env.Mode{env.Core}, Steps: []*Step{
		{Status: status(200), Method: "GET", Path: "/api/user/me?a=1"},
		{Status: status(403), Method: "GET", Path: "/api/user/me"},
		{Status: status(403), Method: "GET", Path: "/api/user/{{name}}"},
		{Status: status(200), Method: "GET", Path: "/api/user/{{name}}/mails/"},
		{Status: status(302), Method: "GET", Path: "/api/oidc/auth?client_id=x"},
		{Status: status(400), Method: "POST", Path: "/api/oidc/token", Body: "code=x"},
		{Status: status(200), Method: "POST", Path: "/api/oidc/token", Body: "grant_type=refresh_token&refresh_token=x"},
		{Status: status(404), Method: "GET", Path: "/api/oidc/nothing"},
	}}}
	names := func(endpoints []Endpoint) string {
		var all []string
		for _, endpoint := range endpoints {
			all = append(all, endpoint.Method+" "+endpoint.String())
		}
		return strings.Join(all, ", ")
	}
	got := Cover(routes, cases, false)
	for what, texts := range map[string][2]string{
		"without success": {names(got.WithoutSuccess), "GET /api/user/:name, POST /api/user/me, GET /api/user/:name/mails, " +
			"ANY /api/oidc/auth/callback, ANY /api/oidc/token, ANY /api/oidc/user, " +
			"ANY /api/oidc/revoke, ANY /api/oidc/end_session, ANY /api/oidc/keys, ANY /oauth/introspect, ANY /device_authorization"},
		"without failure": {names(got.WithoutFailure), "POST /api/user/me, GET /api/user/:name/mails, " +
			"ANY /api/oidc/auth, ANY /api/oidc/auth/callback, ANY /api/oidc/token with grant_type=refresh_token, ANY /api/oidc/user, " +
			"ANY /api/oidc/revoke, ANY /api/oidc/end_session, ANY /api/oidc/keys, ANY /oauth/introspect, ANY /device_authorization"},
	} {
		if texts[0] != texts[1] {
			t.Errorf("%s:\ngot  %s\nwant %s", what, texts[0], texts[1])
		}
	}
	if other := Cover(routes, cases, true); len(other.WithoutSuccess) != len(other.All) || len(other.WithoutFailure) != len(other.All) {
		t.Errorf("a case of another mode covers a route: %+v", other)
	}
}

func TestAnEndpointWithoutACaseNeedsAReason(t *testing.T) {
	coverage := Cover([]env.Route{{Method: "GET", Path: "/a"}, {Method: "GET", Path: "/b"}}, nil, false)
	directory := t.TempDir()
	filename := filepath.Join(directory, "uncovered.json")
	content := `[{"missing":"failure","endpoints":["GET /a","GET /gone"],"reason":"meant"}]`
	if err := os.WriteFile(filename, []byte(content), 0o600); err != nil {
		t.Fatal(err)
	}
	entries, err := LoadUncovered(filename)
	if err != nil {
		t.Fatal(err)
	}
	withoutSuccess, withoutFailure := coverage.Unexplained(entries)
	if len(withoutSuccess) != 2 || len(withoutFailure) != 1 || withoutFailure[0].Path != "/b" {
		t.Errorf("unexplained: %v and %v", withoutSuccess, withoutFailure)
	}
	if outdated := entries[0].Outdated(); len(outdated) != 1 || outdated[0] != "GET /gone" {
		t.Errorf("outdated: %v", outdated)
	}
}

func TestCheckTampersWantsExactlyWhatWasChanged(t *testing.T) {
	tampers := []*Tamper{{Case: "c", Step: "s", Expect: []string{"redis.lock.ttl"}}, {Case: "c", Step: "t", Expect: []string{"response.status"}}}
	at := func(step, path string) Finding { return Finding{"c", step, diff.Difference{Path: path}} }
	for name, test := range map[string]struct {
		findings []Finding
		problems int
	}{
		"both":         {[]Finding{at("s", "redis.lock[3].ttl"), at("t", "response.status")}, 0},
		"one missed":   {[]Finding{at("s", "redis.lock[3].ttl")}, 1},
		"other place":  {[]Finding{at("s", "redis.lock[3].value"), at("t", "response.status")}, 2},
		"another step": {[]Finding{at("t", "redis.lock[3].ttl"), at("t", "response.status")}, 2},
		"one too many": {[]Finding{at("s", "redis.lock[0].ttl"), at("s", "redis.lock[1].ttl"), at("t", "response.status")}, 1},
	} {
		if problems := CheckTampers(tampers, test.findings, nil); len(problems) != test.problems {
			t.Errorf("%s: got %q", name, problems)
		}
	}
}

func TestAChangeMayLeadToMoreInALaterStep(t *testing.T) {
	tampers := []*Tamper{{Case: "c", Step: "s", Expect: []string{"response.a"}, Later: []Consequence{{Step: "t", Expect: []string{"response.b"}}}}}
	at := func(step, path string) Finding { return Finding{"c", step, diff.Difference{Path: path}} }
	if problems := CheckTampers(tampers, []Finding{at("s", "response.a"), at("t", "response.b")}, nil); len(problems) != 0 {
		t.Errorf("got %q", problems)
	}
	if problems := CheckTampers(tampers, []Finding{at("s", "response.a")}, nil); len(problems) != 1 {
		t.Errorf("got %q", problems)
	}
}

func TestOnlyTheTimesToLiveMayChangeInAStateThatSettled(t *testing.T) {
	state := func(document, value string, ttl int64) *protocol.Snapshot {
		return &protocol.Snapshot{
			Collections: map[string]*protocol.Collection{"user": {Documents: raw(document)}},
			Redis:       map[string]*protocol.RedisValue{"key": {Type: "string", Values: []string{value}, TTL: ttl}},
		}
	}
	first := state(`{"a":1}`, "x", 1000)
	for name, test := range map[string]struct {
		next *protocol.Snapshot
		want bool
	}{
		"time to live": {state(`{"a":1}`, "x", 900), true},
		"document":     {state(`{"a":2}`, "x", 1000), false},
		"value":        {state(`{"a":1}`, "y", 1000), false},
	} {
		if got := unchanged(first, test.next); got != test.want {
			t.Errorf("%s: got %t", name, got)
		}
	}
}

func raw(text string) []json.RawMessage { return []json.RawMessage{json.RawMessage(text)} }

func TestADifferenceInTheDatabasesIsReportedOnce(t *testing.T) {
	r := testRunner(t, "")
	r.report("c", "one", []diff.Difference{{Path: "mongo.user[3].name", Item: "id"}, {Path: "response.status"}})
	r.report("c", "two", []diff.Difference{{Path: "mongo.user[2].name", Item: "id"}, {Path: "mongo.user[2].name", Item: "other"}, {Path: "response.status"}})
	if len(r.findings) != 4 {
		t.Errorf("got %+v", r.findings)
	}
}

// testRunner has the rules of the tool and the given entries of allowed.json.
func testRunner(t *testing.T, allowed string) *Runner {
	t.Helper()
	filename := filepath.Join(t.TempDir(), "allowed.json")
	if err := os.WriteFile(filename, []byte("["+allowed+"]"), 0o644); err != nil {
		t.Fatal(err)
	}
	entries, err := diff.LoadAllowed(filename)
	if err != nil {
		t.Fatal(err)
	}
	rules, err := diff.LoadRules(filepath.Join(tool, "rules.json"))
	if err != nil {
		t.Fatal(err)
	}
	return &Runner{reported: map[string]bool{}, lost: map[string]bool{}, values: [2]values{{}, {}}, progress: io.Discard, differences: io.Discard, allowed: entries, comparer: diff.NewComparer(rules, diff.Keys{})}
}

func (r *Runner) paths() string {
	var paths []string
	for _, finding := range r.findings {
		paths = append(paths, finding.Step+" "+finding.Path)
	}
	return strings.Join(paths, ", ")
}

func TestAnAllowedDifferenceDoesNotHideAnotherOneInTheSameField(t *testing.T) {
	r := testRunner(t, `{"case":"*","path":"mongo.user[*].name","a":"\"x\"","b":"\"y\"","reason":"meant"}`)
	state := func(name string) *protocol.Snapshot {
		return &protocol.Snapshot{Collections: map[string]*protocol.Collection{
			"user": {Documents: []json.RawMessage{json.RawMessage(`{"_id":"u1","name":"` + name + `"}`)}},
		}}
	}
	compare := func(step, b string) { r.report("c", step, r.comparer.StateDifferences(state("x"), state(b))) }
	compare("allowed", "y")
	compare("not allowed", "wrong")
	compare("still there", "wrong")
	if got := r.paths(); got != "not allowed mongo.user[0].name" {
		t.Errorf("found %q", got)
	}
	if !r.allowed[0].Used {
		t.Error("the entry counts as not needed")
	}
}

func TestAnAllowedMissingFieldDoesNotHideTheOrderOfTheOthers(t *testing.T) {
	const missing = `{"case":"c","path":"response.body.extra","a":"1","b":"(missing)","reason":"meant"}`
	const layout = `{"case":"c","path":"response.body#layout","a":"{extra:_,a:_,b:_}","b":"{a:_,b:_}","reason":"meant"}`
	compare := func(allowed, b string) string {
		r := testRunner(t, allowed)
		item := func(text string) diff.Item {
			return diff.ResponseItem(&protocol.Response{Status: 200, Body: []byte(text)})
		}
		r.report("c", "s", r.comparer.Items(item(`{"extra":1,"a":2,"b":3}`), item(b)))
		return r.paths()
	}
	for name, test := range map[string][3]string{
		"nothing allowed":  {"", `{"a":2,"b":3}`, "s response.body.extra"},
		"layout as well":   {missing + "," + layout, `{"a":2,"b":3}`, ""},
		"another order":    {missing + "," + layout, `{"b":3,"a":2}`, "s response.body#layout"},
		"only the missing": {missing, `{"b":3,"a":2}`, "s response.body#layout"},
	} {
		if got := compare(test[0], test[1]); got != test[2] {
			t.Errorf("%s: found %q, want %q", name, got, test[2])
		}
	}
}

func TestAnAllowedDifferenceDoesNotKeepTheRunWaiting(t *testing.T) {
	r := testRunner(t, `{"case":"log*","path":"redis.lock.value","a":"1","b":"2","reason":"meant"}`)
	found := []diff.Difference{{Path: "redis.lock.value", A: "1", B: "2"}}
	if open := r.open("login", "s", found); len(open) != 0 {
		t.Errorf("open: %+v", open)
	}
	if open := r.open("index", "s", found); len(open) != 1 {
		t.Errorf("open in another case: %+v", open)
	}
}

func TestBothSidesHaveToGiveTheStatusOfTheCase(t *testing.T) {
	for name, test := range map[string]struct {
		statuses [2]int
		findings int
	}{
		"expected":           {[2]int{200, 200}, 0},
		"both wrong":         {[2]int{500, 500}, 1},
		"found as different": {[2]int{200, 500}, 0},
		"only side b":        {[2]int{500, 200}, 1},
	} {
		r := testRunner(t, `{"case":"*","path":"**","pattern_a":".*","pattern_b":".*","note":"the case expects 200","reason":"meant"}`)
		r.checkStatus("c", &Step{Name: "s", Status: status(200)}, "response.status", test.statuses)
		if len(r.findings) != test.findings {
			t.Errorf("%s: found %+v", name, r.findings)
		}
	}
}

func TestARunNeedsThatTheJobsDidSomething(t *testing.T) {
	minimum := Minimum{Documents: map[string]int{"article": 1, "comment": 2}, Requests: map[string]int{"go-pttbbs": 2, "mand": 1}}
	documents := func(count int) *protocol.Collection {
		return &protocol.Collection{Documents: make([]json.RawMessage, count)}
	}
	answer := func(status int) protocol.Record {
		return protocol.Record{HTTP: &protocol.HTTPRecord{Server: "go-pttbbs", Status: status}}
	}
	call := func(code string) protocol.Record {
		return protocol.Record{GRPC: &protocol.GRPCRecord{Server: "mand", Code: code}}
	}
	enough := &protocol.Snapshot{Collections: map[string]*protocol.Collection{"article": documents(1), "comment": documents(3)}}
	for name, test := range map[string]struct {
		snapshot *protocol.Snapshot
		records  []protocol.Record
		problems int
	}{
		"enough":        {enough, []protocol.Record{answer(200), answer(200), call("OK")}, 0},
		"only errors":   {enough, []protocol.Record{answer(500), answer(200), call("Unavailable")}, 2},
		"nothing":       {&protocol.Snapshot{}, nil, 4},
		"few documents": {&protocol.Snapshot{Collections: map[string]*protocol.Collection{"article": documents(1), "comment": documents(1)}}, []protocol.Record{answer(200), answer(200), call("OK")}, 1},
	} {
		if problems := minimum.problems(test.snapshot, test.records); len(problems) != test.problems {
			t.Errorf("%s: got %q", name, problems)
		}
	}
}

func TestAJobThatDoesEverythingTwiceIsFound(t *testing.T) {
	r := testRunner(t, "")
	for i, times := range []int{1, 2} {
		for _, board := range []string{"A", "B", "C"} {
			for range times {
				r.jobs[i] = append(r.jobs[i],
					protocol.Record{GRPC: &protocol.GRPCRecord{Server: "mand", Method: "/man/List", Message: json.RawMessage(`{"board":"` + board + `"}`)}})
			}
			r.jobs[i] = append(r.jobs[i], protocol.Record{HTTP: &protocol.HTTPRecord{Server: "go-pttbbs", Method: "GET", Path: "/v1/board/" + board + "/articles?max=1"}})
		}
	}
	r.compareJobs("jobs", jobTolerance)
	r.compareTotals("jobs")
	if got := r.paths(); got != "jobs upstream.mand.total" {
		t.Errorf("found %q", got)
	}
}

func TestAnAnswerInChunksMayOnlyBecomeOneWithTheLengthOfItsBody(t *testing.T) {
	allowed, err := diff.LoadAllowed(filepath.Join(tool, "allowed.json"))
	if err != nil {
		t.Fatal(err)
	}
	const encoding, length, both = "s response.header.Transfer-Encoding[0]", "s response.header.Content-Length[0]", "s response#framing"
	chunked, none := []string{"Transfer-Encoding", "chunked"}, []string(nil)
	withLength := func(length string) []string { return []string{"Content-Length", length} }
	large := strings.Repeat("x", 3000)
	for name, test := range map[string]struct {
		a, b   []string
		status int
		body   string
		want   string
	}{
		"the length of the body": {chunked, withLength("3000"), 200, large, ""},
		"no length":              {chunked, none, 200, large, encoding},
		"another length":         {chunked, withLength("3001"), 200, large, length + ", " + encoding},
		"a small body":           {chunked, withLength("2048"), 200, large[:2048], both},
		"other way":              {withLength("3000"), chunked, 200, large, length + ", " + encoding},
		"HEAD":                   {none, withLength("3000"), 200, "", length},
		"HEAD in chunks":         {chunked, withLength("3000"), 200, "", length + ", " + encoding},
		"204":                    {none, withLength("3000"), 204, "", length},
		"304":                    {none, withLength("3000"), 304, "", length},
		"length without chunks":  {none, withLength("3000"), 200, large, length},
	} {
		answer := func(header []string) *protocol.Response {
			response := &protocol.Response{Status: test.status, Header: http.Header{}, Body: []byte(test.body)}
			if header != nil {
				response.Header.Set(header[0], header[1])
			}
			return response
		}
		r := testRunner(t, "")
		r.allowed = allowed
		r.report("c", "s", r.comparer.Answers(answer(test.a), answer(test.b), diff.ResponseItem))
		found := strings.Split(r.paths(), ", ")
		slices.Sort(found)
		if got := strings.Join(found, ", "); got != test.want {
			t.Errorf("%s: found %q, want %q", name, got, test.want)
		}
	}
}

func TestAStepCanLeaveOutAHeaderThatTheAgentWouldAdd(t *testing.T) {
	step := &Step{Method: "CONNECT", Path: "/", Headers: map[string]Strings{"Host": {}}}
	request, err := values{}.request(step, "198.51.100.1")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(request)
	if err != nil {
		t.Fatal(err)
	}
	var received protocol.Request
	if err := json.Unmarshal(encoded, &received); err != nil {
		t.Fatal(err)
	}
	if host, ok := received.Header["Host"]; !ok || len(host) != 0 {
		t.Errorf("the agent gets %+v", received.Header)
	}
}
