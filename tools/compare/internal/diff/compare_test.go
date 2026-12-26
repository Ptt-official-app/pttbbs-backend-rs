package diff

import (
	"crypto/ed25519"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"slices"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

func comparer(t *testing.T, rules ...*Rule) *Comparer {
	t.Helper()
	for _, rule := range rules {
		rule.Reason = "a test"
	}
	if err := compileRules(rules); err != nil {
		t.Fatal(err)
	}
	return NewComparer(rules, Keys{HMAC: map[string][]byte{"secret": []byte("secret")}})
}

func body(t *testing.T, text string) Item {
	t.Helper()
	return ResponseItem(&protocol.Response{Status: 200, Body: []byte(text)})
}

func paths(found []Difference) []string {
	var paths []string
	for _, difference := range found {
		paths = append(paths, difference.Path)
	}
	slices.Sort(paths)
	return paths
}

func expect(t *testing.T, found []Difference, want ...string) {
	t.Helper()
	slices.Sort(want)
	if got := paths(WithoutLayoutEcho(found)); !slices.Equal(got, want) {
		t.Errorf("found differences at %q, want %q: %+v", got, want, found)
	}
}

func random(path, pattern string) *Rule {
	return &Rule{Path: path, Pattern: pattern, Groups: []Group{{Kind: KindRandom}}}
}

func TestValuesWithoutRuleHaveToBeEqual(t *testing.T) {
	for name, test := range map[string]struct {
		a, b string
		want []string
	}{
		"equal":               {`{"a":1}`, `{"a":1}`, nil},
		"value":               {`{"a":1}`, `{"a":2}`, []string{"response.body.a"}},
		"type":                {`{"a":1}`, `{"a":"1"}`, []string{"response.body.a"}},
		"escape":              {`{"a":"<"}`, `{"a":"\u003c"}`, []string{"response.body.a"}},
		"missing":             {`{"a":1,"b":2}`, `{"a":1}`, []string{"response.body.b"}},
		"additional":          {`{"a":1}`, `{"a":1,"b":2}`, []string{"response.body.b"}},
		"order of keys":       {`{"a":1,"b":2}`, `{"b":2,"a":1}`, []string{"response.body#layout"}},
		"order of a list":     {`[1,2]`, `[2,1]`, []string{"response.body[0]", "response.body[1]"}},
		"null for a list":     {`{"a":[]}`, `{"a":null}`, []string{"response.body#layout", "response.body.a"}},
		"whitespace":          {`{"a":1}`, `{"a": 1}`, []string{"response.body#layout"}},
		"end of line":         {"{}\n", "{}", []string{"response.body#layout"}},
		"text":                {"404 page", "404 Page", []string{"response.body"}},
		"timestamp-like":      {`{"a":1767225600}`, `{"a":1767225601}`, []string{"response.body.a"}},
		"uuid-like":           {`"0b0f7d1c-1111-4111-8111-111111111111"`, `"0b0f7d1c-2222-4222-8222-222222222222"`, []string{"response.body"}},
		"one key given twice": {`{"a":1,"a":2}`, `{"a":1,"a":3}`, []string{"response.body.a(2)"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t).Items(body(t, test.a), body(t, test.b)), test.want...)
		})
	}
}

func TestStatusAndHeadersAreCompared(t *testing.T) {
	a := ResponseItem(&protocol.Response{Status: 200, Header: map[string][]string{
		"Set-Cookie": {"a=1", "b=2"}, "X-Same": {"x"}, "X-Only": {"1"}}})
	b := ResponseItem(&protocol.Response{Status: 201, Header: map[string][]string{
		"Set-Cookie": {"b=2", "a=1"}, "X-Same": {"x"}}})
	expect(t, comparer(t).Items(a, b), "response.status",
		"response.header.Set-Cookie[0]", "response.header.Set-Cookie[1]", "response.header.X-Only[0]")
}

func TestTimesMayOnlyBeAsFarApartAsTheRuleSays(t *testing.T) {
	seconds := []Group{{Kind: KindTime, Format: formatUnix, Within: 5}}
	for name, test := range map[string]struct {
		rule *Rule
		a, b string
		want []string
	}{
		"close":              {&Rule{Path: "response.body.a", Groups: seconds}, `{"a":100}`, `{"a":105}`, nil},
		"far":                {&Rule{Path: "response.body.a", Groups: seconds}, `{"a":100}`, `{"a":106}`, []string{"response.body.a"}},
		"zero":               {&Rule{Path: "response.body.a", Groups: seconds}, `{"a":0}`, `{"a":1767225600}`, []string{"response.body.a"}},
		"other field":        {&Rule{Path: "response.body.b", Groups: seconds}, `{"a":100}`, `{"a":101}`, []string{"response.body.a"}},
		"string of a number": {&Rule{Path: "response.body.a", Groups: seconds}, `{"a":100}`, `{"a":"100"}`, []string{"response.body.a"}},
		"not a time":         {&Rule{Path: "response.body.a", Groups: seconds}, `{"a":"x"}`, `{"a":"y"}`, []string{"response.body.a"}},
		"text around": {&Rule{Path: "response.body.a", Pattern: `"\w+@(\d+)"`, Groups: seconds},
			`{"a":"x@100"}`, `{"a":"y@100"}`, []string{"response.body.a"}},
		"cut to seconds": {&Rule{Path: "response.body.a", Groups: []Group{{Kind: KindTime, Format: formatUnixNano, Within: 5}}},
			`{"a":1767225600123456789}`, `{"a":1767225600000000000}`, []string{"response.body.a"}},
		"cut to milliseconds": {&Rule{Path: "response.body.a", Groups: []Group{{Kind: KindTime, Format: formatUnixNano, Within: 5}}},
			`{"a":1767225600123000000}`, `{"a":1767225600123456789}`, []string{"response.body.a"}},
		"rfc3339": {&Rule{Path: "response.body.a", Groups: []Group{{Kind: KindTime, Format: formatRFC3339, Within: 2}}},
			`{"a":"2026-01-01T00:00:00.500000001Z"}`, `{"a":"2026-01-01T00:00:02.000000003Z"}`, nil},
		"nanoseconds": {&Rule{Path: "response.body.a", Groups: []Group{{Kind: KindTime, Format: formatUnixNano, Within: 1}}},
			`{"a":1767225600000000000}`, `{"a":1767225601000000001}`, []string{"response.body.a"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t, test.rule).Items(body(t, test.a), body(t, test.b)), test.want...)
		})
	}
}

func TestATimeOfAJobMayBeFromAnyStart(t *testing.T) {
	group := Group{Kind: KindTime, Format: formatUnix, Within: 5, Jobs: true}
	c := comparer(t, &Rule{Path: "response.body.at", Pattern: `(\d+)`, Groups: []Group{group}})
	expect(t, c.Items(body(t, `{"at":1000}`), body(t, `{"at":1060}`)), "response.body.at")
	c.JobsRan(time.Unix(990, 0), time.Unix(1100, 0))
	expect(t, c.Items(body(t, `{"at":1000}`), body(t, `{"at":1060}`)))
	expect(t, c.Items(body(t, `{"at":1000}`), body(t, `{"at":1200}`)), "response.body.at")
	expect(t, c.Items(body(t, `{"at":1200}`), body(t, `{"at":1260}`)), "response.body.at")
	expect(t, c.Items(body(t, `{"at":1200}`), body(t, `{"at":1203}`)))
}

func TestARandomValueKeepsItsPartner(t *testing.T) {
	c := comparer(t, random("response.body.token", `"([a-z]{8})"`))
	expect(t, c.Items(body(t, `{"token":"aaaaaaaa"}`), body(t, `{"token":"bbbbbbbb"}`)))
	expect(t, c.Items(body(t, `{"token":"aaaaaaaa"}`), body(t, `{"token":"bbbbbbbb"}`)))
	t.Run("another one on side b", func(t *testing.T) {
		expect(t, c.Items(body(t, `{"token":"aaaaaaaa"}`), body(t, `{"token":"cccccccc"}`)), "response.body.token")
	})
	t.Run("another one on side a", func(t *testing.T) {
		expect(t, c.Items(body(t, `{"token":"cccccccc"}`), body(t, `{"token":"bbbbbbbb"}`)), "response.body.token")
	})
	t.Run("another format", func(t *testing.T) {
		expect(t, c.Items(body(t, `{"token":"dddddddd"}`), body(t, `{"token":"DDDDDDDD"}`)), "response.body.token")
	})
	t.Run("empty on one side", func(t *testing.T) {
		expect(t, c.Items(body(t, `{"token":"dddddddd"}`), body(t, `{"token":""}`)), "response.body.token")
	})
}

func TestARandomValueIsFollowedToPlacesWithoutARule(t *testing.T) {
	c := comparer(t, random("response.body.token", ""))
	expect(t, c.Items(body(t, `{"token":"aaaaaaaa"}`), body(t, `{"token":"bbbbbbbb"}`)))
	for name, test := range map[string]struct {
		a, b string
		want []string
	}{
		"partners":               {"/user/aaaaaaaa?x=1", "/user/bbbbbbbb?x=1", nil},
		"the same value on both": {"/user/aaaaaaaa", "/user/aaaaaaaa", []string{"response.body"}},
		"a new value":            {"/user/aaaaaaaa", "/user/cccccccc", []string{"response.body"}},
		"other text around":      {"/user/aaaaaaaa", "/users/bbbbbbbb", []string{"response.body"}},
		"part of a longer word":  {"/user/xaaaaaaaa", "/user/xbbbbbbbb", []string{"response.body"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, c.Items(body(t, test.a), body(t, test.b)), test.want...)
		})
	}
}

func token(header, payload, secret string) string {
	signed := base64.RawURLEncoding.EncodeToString([]byte(header)) + "." + base64.RawURLEncoding.EncodeToString([]byte(payload))
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(signed))
	return signed + "." + base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
}

func TestTheContentOfATokenIsCompared(t *testing.T) {
	const header = `{"alg":"HS256","typ":"JWT"}`
	c := func(t *testing.T) *Comparer {
		return comparer(t,
			&Rule{Path: "response.body", Groups: []Group{{Kind: KindJWT}}},
			&Rule{Path: "response.body.jwt.payload.exp", Groups: []Group{{Kind: KindTime, Format: formatUnix, Within: 5}}},
			random("response.body.jwt.payload.jti", ""))
	}
	const payload = `{"exp":100,"jti":"one","sub":"x"}`
	for name, test := range map[string]struct {
		b    string
		want []string
	}{
		"allowed to differ": {token(header, `{"exp":101,"jti":"two","sub":"x"}`, "secret"), nil},
		"subject":           {token(header, `{"exp":101,"jti":"two","sub":"y"}`, "secret"), []string{"response.body.jwt.payload.sub"}},
		"lifetime":          {token(header, `{"exp":900,"jti":"two","sub":"x"}`, "secret"), []string{"response.body.jwt.payload.exp"}},
		"key":               {token(header, `{"exp":101,"jti":"two","sub":"x"}`, "other"), []string{"response.body.jwt.signed_with"}},
		"no type":           {token(`{"alg":"HS256"}`, payload, "secret"), []string{"response.body.jwt.header.typ"}},
		"not a token":       {"something", []string{"response.body"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, c(t).Items(body(t, token(header, payload, "secret")), body(t, test.b)), test.want...)
		})
	}
}

func TestEd25519SignaturesAreChecked(t *testing.T) {
	public, private, err := ed25519.GenerateKey(nil)
	if err != nil {
		t.Fatal(err)
	}
	signed := base64.RawURLEncoding.EncodeToString([]byte(`{"alg":"EdDSA"}`)) + ".e30"
	signature := ed25519.Sign(private, []byte(signed))
	keys := Keys{Ed25519: map[string]ed25519.PublicKey{"the key": public}}
	for want, signature := range map[string][]byte{"the key": signature, "no known key: AAAA": make([]byte, 3), "no known key: AQID": {1, 2, 3}} {
		facts, ok := keys.jwtFacts("", signed+"."+base64.RawURLEncoding.EncodeToString(signature))
		if !ok || facts[len(facts)-1].Value != want {
			t.Errorf("got %v, want it signed with %s", facts, want)
		}
	}
}

func TestUnorderedPairsByWhatMayNotDiffer(t *testing.T) {
	c := comparer(t, random("x[*].id", ""))
	item := func(id, name string) Item {
		return Item{Path: "x[0]", Name: name, Facts: []Fact{{".id", id}, {".name", name}, {".kind", "k"}}}
	}
	expect(t, c.Unordered(
		[]Item{item("a1", "first"), item("a2", "second")},
		[]Item{item("b2", "second"), item("b1", "first")}))
	t.Run("the pairs are remembered", func(t *testing.T) {
		expect(t, c.Unordered([]Item{item("a1", "third")}, []Item{item("b2", "third")}), "x[0].id")
	})
	t.Run("a changed value is reported in its item", func(t *testing.T) {
		expect(t, c.Unordered(
			[]Item{item("a1", "first"), item("a2", "second")},
			[]Item{item("b1", "first"), item("b2", "changed")}), "x[0].name")
	})
	t.Run("one more", func(t *testing.T) {
		found := c.Unordered([]Item{item("a1", "first")}, []Item{item("b1", "first"), item("b1", "first")})
		expect(t, found, "x[0]")
		if found[0].A != Missing {
			t.Errorf("side a is %q", found[0].A)
		}
	})
}

func TestUnorderedUsesOnePairToTellTheOthersApart(t *testing.T) {
	c := comparer(t, random("x[*].id", ""), random("x[*].parent", ""))
	item := func(id, parent string) Item {
		return Item{Path: "x[0]", Facts: []Fact{{".id", id}, {".parent", parent}}}
	}
	expect(t, c.Items(item("a1", "a0"), item("b1", "b0")))
	expect(t, c.Unordered(
		[]Item{item("a1", "a0"), item("a2", "a1"), item("a3", "a2")},
		[]Item{item("b3", "b2"), item("b2", "b1"), item("b1", "b0")}))
}

func TestStateIsComparedByItsPlace(t *testing.T) {
	snapshot := func(document, index, key, value string, ttl int64) *protocol.Snapshot {
		return &protocol.Snapshot{
			Collections: map[string]*protocol.Collection{"user": {
				Documents: raw(document), Indexes: raw(index),
			}},
			Redis: map[string]*protocol.RedisValue{key: {Type: "string", Values: []string{value}, TTL: ttl}},
		}
	}
	const document, index = `{"_id":"1","name":"x","age":3}`, `{"name":"name_1","key":{"name":1}}`
	a := snapshot(document, index, "lock:1", `{"n":1}`, 60000)
	rule := &Rule{Path: "redis.lock.ttl", Groups: []Group{{Kind: KindNumber, Within: 5000}}}
	for name, test := range map[string]struct {
		b    *protocol.Snapshot
		want []string
	}{
		"equal":           {snapshot(document, index, "lock:1", `{"n":1}`, 56000), nil},
		"order of fields": {snapshot(`{"age":3,"name":"x","_id":"1"}`, index, "lock:1", `{"n":1}`, 60000), []string{"mongo.user[0]#layout"}},
		"field":           {snapshot(`{"_id":"1","name":"y","age":3}`, index, "lock:1", `{"n":1}`, 60000), []string{"mongo.user[0].name"}},
		"type of a field": {snapshot(`{"_id":"1","name":"x","age":{"$numberLong":"3"}}`, index, "lock:1", `{"n":1}`, 60000), []string{"mongo.user[0].age"}},
		"index":           {snapshot(document, `{"name":"name_1","key":{"name":-1}}`, "lock:1", `{"n":1}`, 60000), []string{"mongo.user.index.name_1.key.name"}},
		"value":           {snapshot(document, index, "lock:1", `{"n":2}`, 60000), []string{"redis.lock.value.n"}},
		"ttl":             {snapshot(document, index, "lock:1", `{"n":1}`, 50000), []string{"redis.lock.ttl"}},
		"no expiry":       {snapshot(document, index, "lock:1", `{"n":1}`, -1), []string{"redis.lock.ttl"}},
		"key":             {snapshot(document, index, "lock:2", `{"n":1}`, 60000), []string{"redis.lock.key"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t, rule).StateDifferences(a, test.b), test.want...)
		})
	}
}

func TestTheMembersOfASetHaveNoOrder(t *testing.T) {
	set := func(members ...string) *protocol.Snapshot {
		return &protocol.Snapshot{Redis: map[string]*protocol.RedisValue{"set:x": {Type: "set", Values: members, TTL: -1}}}
	}
	c := comparer(t, random("redis.set.member.value", ""))
	expect(t, c.StateDifferences(set("a1"), set("b2")))
	expect(t, c.StateDifferences(set("a1", "a2"), set("b1", "b2")))
	expect(t, c.StateDifferences(set("a1", "a2"), set("b1")), "redis.set.member")
}

func TestATimeInAnIdentifierKeepsItsPartner(t *testing.T) {
	c := comparer(t, &Rule{Path: "response.body.id", Pattern: `"([\w-]{11}):x"`,
		Groups: []Group{{Kind: KindTime, Format: formatUnixNanoBase64, Within: 5, Bind: true}}})
	id := func(nanoseconds uint64) Item {
		encoded := base64.RawURLEncoding.EncodeToString(binary.BigEndian.AppendUint64(nil, nanoseconds))
		return body(t, `{"id":"`+encoded+`:x"}`)
	}
	const now = 1767225600123456789
	expect(t, c.Items(id(now), id(now+1000)))
	expect(t, c.Items(id(now), id(now+1000)))
	expect(t, c.Items(id(now), id(now+2000)), "response.body.id")
	expect(t, c.Items(id(now+1), id(now+6000000001)), "response.body.id")
}

func TestMailHeadersMayComeInAnyOrder(t *testing.T) {
	encode := base64.StdEncoding.EncodeToString
	mail := func(head, text string) []Item {
		return RecordItems([]protocol.Record{{Mail: &protocol.Mail{
			Hello: "EHLO localhost", To: []string{"TO:<a@example.test>"},
			Data: []byte(head + "\r\n\r\n" + encode([]byte(text)) + "\r\n"),
		}}})
	}
	const encoding = "Content-Transfer-Encoding: base64"
	a := mail("Subject: x\r\n"+encoding, "hello")
	for name, test := range map[string]struct {
		b    []Item
		want []string
	}{
		"order":   {mail(encoding+"\r\nSubject: x", "hello"), nil},
		"subject": {mail("Subject: y\r\n"+encoding, "hello"), []string{"mail.header.Subject"}},
		"text":    {mail("Subject: x\r\n"+encoding, "Hello"), []string{"mail.body"}},
		"header":  {mail("Subject: x\r\n"+encoding+"\r\nX: 1", "hello"), []string{"mail.header.X"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t).Unordered(a, test.b), test.want...)
		})
	}
}

func TestMetricsCompareNamesAndLabelsOnly(t *testing.T) {
	metrics := func(text string) Item { return MetricsItem(&protocol.Response{Status: 200, Body: []byte(text)}) }
	a := metrics("# HELP n Help text.\n# TYPE n counter\nn{path=\"/a b\"} 1\n")
	expect(t, comparer(t).Items(a, metrics("# HELP n Help text.\n# TYPE n counter\nn{path=\"/a b\"} 25\n")))
	expect(t, comparer(t).Items(a, metrics("# HELP n Other text.\n# TYPE n gauge\nn{path=\"/b\"} 1\n")),
		"metrics.n#help", "metrics.n#type", `metrics.n{path="/a b"}`, `metrics.n{path="/b"}`)
}

func TestRestoreForgetsPairs(t *testing.T) {
	c := comparer(t, random("response.body", ""))
	before := c.Bindings()
	expect(t, c.Items(body(t, "aaaaaaaa"), body(t, "bbbbbbbb")))
	c.Restore(before)
	expect(t, c.Items(body(t, "aaaaaaaa"), body(t, "cccccccc")))
}

func TestRulesNeedAReasonAndAKindForEachGroup(t *testing.T) {
	for name, rule := range map[string]*Rule{
		"no reason":    {Path: "a", Groups: []Group{{Kind: KindRandom}}},
		"no kind":      {Path: "a", Reason: "x"},
		"unknown kind": {Path: "a", Reason: "x", Groups: []Group{{Kind: "anything"}}},
		"no limit":     {Path: "a", Reason: "x", Groups: []Group{{Kind: KindTime, Format: formatUnix}}},
	} {
		if err := compileRules([]*Rule{rule}); err == nil {
			t.Errorf("%s: the rule was accepted", name)
		}
	}
}

func raw(text string) []json.RawMessage { return []json.RawMessage{json.RawMessage(text)} }

func TestRequestsToOtherServersAreCompared(t *testing.T) {
	http := func(path, authorization, body string) []Item {
		return RecordItems([]protocol.Record{{HTTP: &protocol.HTTPRecord{
			Server: "go-pttbbs", Method: "GET", Path: path, Body: []byte(body), Status: 200,
			Header: map[string][]string{"Authorization": {authorization}},
		}}})
	}
	call := func(timeout int, message string) []Item {
		return RecordItems([]protocol.Record{{GRPC: &protocol.GRPCRecord{
			Server: "mand", Method: "/man/List", TimeoutSeconds: timeout, Message: json.RawMessage(message), Code: "OK",
		}}})
	}
	for name, test := range map[string]struct {
		a, b []Item
		want []string
	}{
		"path":    {http("/a?b=1", "x", ""), http("/c?b=1", "x", ""), []string{"upstream.go-pttbbs.path"}},
		"query":   {http("/a?b=1", "x", ""), http("/a?b=2", "x", ""), []string{"upstream.go-pttbbs.query"}},
		"header":  {http("/a", "x", ""), http("/a", "y", ""), []string{"upstream.go-pttbbs.header.Authorization[0]"}},
		"body":    {http("/a", "x", `{"n":1}`), http("/a", "x", `{"n":2}`), []string{"upstream.go-pttbbs.body.n"}},
		"missing": {http("/a", "x", ""), nil, []string{"upstream.go-pttbbs"}},
		"twice":   {http("/a", "x", ""), append(http("/a", "x", ""), http("/a", "x", "")...), []string{"upstream.go-pttbbs"}},
		"message": {call(10, `{"name":"a"}`), call(10, `{"name":"b"}`), []string{"upstream.mand.body.name"}},
		"timeout": {call(10, `{}`), call(0, `{}`), []string{"upstream.mand.timeout_seconds"}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t).Unordered(test.a, test.b), test.want...)
		})
	}
}

func TestTheTimesInRedisAreComparedAsGoWritesThem(t *testing.T) {
	rules, err := LoadRules("../../rules.json")
	if err != nil {
		t.Fatal(err)
	}
	snapshot := func(time string) *protocol.Snapshot {
		return &protocol.Snapshot{Redis: map[string]*protocol.RedisValue{
			"oprefresh:0b0f7d1c-1111-4111-8111-111111111111": {Type: "string", Values: []string{`{"exp":"` + time + `"}`}, TTL: 1000},
		}}
	}
	const a = "2026-12-26T12:00:00.123456789+08:00"
	for name, test := range map[string]struct{ b, note string }{
		"equal":              {a, "none"},
		"close":              {"2026-12-26T12:00:01.223456780+08:00", ""},
		"close, as Go would": {"2026-12-26T12:00:01.22345678+08:00", "none"},
		"UTC":                {"2026-12-26T04:00:00.123456789Z", noteZone},
		"whole seconds":      {"2026-12-26T12:00:00+08:00", noteFraction},
		"both":               {"2026-12-26T04:00:00Z", noteFraction},
		"UTC, but an hour":   {"2026-12-26T05:00:00.123456789Z", "more than 5 apart"},
		"zeros":              {"2026-12-26T12:00:00.123456000+08:00", ""},
		"offset without Z":   {"2026-12-26T04:00:00.123456789+00:00", ""},
	} {
		found := NewComparer(rules, Keys{}).StateDifferences(snapshot(a), snapshot(test.b))
		if test.note == "none" {
			expect(t, found)
		} else if len(found) != 1 || found[0].Path != "redis.oprefresh.value.exp" || found[0].Note != test.note {
			t.Errorf("%s: found %+v", name, found)
		}
	}
}

func TestOnlyTimesOfTheAnswerMayDiffer(t *testing.T) {
	rules, err := LoadRules("../../rules.json")
	if err != nil {
		t.Fatal(err)
	}
	c := NewComparer(rules, Keys{})
	expect(t, c.Items(
		body(t, `{"update_ts":1798173136,"email_ts":1798173136,"last_login":1798173136,"modified":1798173136}`),
		body(t, `{"update_ts":1798173137,"email_ts":1798173137,"last_login":1798173137,"modified":1798173137}`)),
		"response.body.last_login", "response.body.modified")
	expect(t, c.Items(body(t, `{"update_ts":1798173136}`), body(t, `{"update_ts":1798173136000}`)), "response.body.update_ts")
	expect(t, c.Items(body(t, `{"email_ts":0}`), body(t, `{"email_ts":1798173136}`)), "response.body.email_ts")
}

func TestTheSpacesBetweenProtobufFieldsMayDiffer(t *testing.T) {
	rules, err := LoadRules("../../rules.json")
	if err != nil {
		t.Fatal(err)
	}
	const a = `(0/1) board_name:"WhoAmI" ref:{bid:1 name:"a  b: \"  c:"} title:"x  path:1"`
	for name, test := range map[string]struct {
		b    string
		same bool
	}{
		"two spaces":            {`(0/1) board_name:"WhoAmI"  ref:{bid:1  name:"a  b: \"  c:"}  title:"x  path:1"`, true},
		"three spaces":          {`(0/1) board_name:"WhoAmI"   ref:{bid:1 name:"a  b: \"  c:"} title:"x  path:1"`, false},
		"no space":              {`(0/1) board_name:"WhoAmI"ref:{bid:1 name:"a  b: \"  c:"} title:"x  path:1"`, false},
		"a space in a string":   {`(0/1) board_name:"WhoAmI" ref:{bid:1 name:"a  b: \"  c:"} title:"x path:1"`, false},
		"after an escape":       {`(0/1) board_name:"WhoAmI" ref:{bid:1 name:"a  b: \" c:"} title:"x  path:1"`, false},
		"a space before a text": {`(0/1)  board_name:"WhoAmI" ref:{bid:1 name:"a  b: \"  c:"} title: "x  path:1"`, false},
	} {
		found := comparer(t, rules...).Items(OutputItem("mandloadmanarticles", []byte(a), 0), OutputItem("mandloadmanarticles", []byte(test.b), 0))
		if (len(found) == 0) != test.same {
			t.Errorf("%s: found %+v", name, found)
		}
	}
	expect(t, comparer(t, rules...).Items(OutputItem("boarddreadcontent", []byte("a: b"), 0), OutputItem("boarddreadcontent", []byte("a:  b"), 1)),
		"output.boarddreadcontent.exit_status", "output.boarddreadcontent.stdout")
}

func TestARequestMayBeRepeatedButNotManyTimes(t *testing.T) {
	calls := func(times int) []Item {
		var records []protocol.Record
		for range times {
			records = append(records, protocol.Record{GRPC: &protocol.GRPCRecord{Server: "mand", Method: "/man/List", Message: json.RawMessage(`{}`)}})
		}
		return RecordItems(records)
	}
	for _, test := range []struct {
		a, b int
		want []string
	}{
		{1, 1, nil}, {1, 2, nil}, {3, 4, nil}, {4, 6, nil},
		{1, 3, []string{"upstream.mand.times"}}, {6, 3, []string{"upstream.mand.times"}}, {1, 0, []string{"upstream.mand"}},
	} {
		if got := paths(comparer(t).Repeated(calls(test.a), calls(test.b), 1)); !slices.Equal(got, test.want) {
			t.Errorf("%d and %d times gave %q", test.a, test.b, got)
		}
	}
}

func TestWhatACallCouldNotBeDecodedToIsCompared(t *testing.T) {
	call := func(unknown []string, undecoded []byte) []Item {
		return RecordItems([]protocol.Record{{GRPC: &protocol.GRPCRecord{Server: "mand", Method: "/man/List", Unknown: unknown, Undecoded: undecoded}}})
	}
	expect(t, comparer(t).Unordered(call(nil, nil), call([]string{"=980601"}, nil)), "upstream.mand.unknown[0]")
	expect(t, comparer(t).Unordered(call(nil, []byte{1}), call(nil, []byte{2})), "upstream.mand.undecoded")
}

func TestTwoSignaturesOfUnknownKeysAreDifferent(t *testing.T) {
	c := comparer(t, &Rule{Path: "response.body", Groups: []Group{{Kind: KindJWT}}})
	const signed = "eyJhbGciOiJIUzI1NiJ9.eyJhIjoxfQ."
	expect(t, c.Items(body(t, signed+"AAAA"), body(t, signed+"BBBB")), "response.body.jwt.signed_with")
	expect(t, c.Items(body(t, signed+"AAAA"), body(t, signed+"AAAA")))
}

func TestTheOrderOfFieldsInADocumentIsCompared(t *testing.T) {
	document := func(text string) *protocol.Snapshot {
		return &protocol.Snapshot{Collections: map[string]*protocol.Collection{"user": {Documents: raw(text)}}}
	}
	c := comparer(t)
	a := document(`{"_id":"1","q":{"x":1,"y":2}}`)
	expect(t, c.StateDifferences(a, a))
	expect(t, c.StateDifferences(a, document(`{"_id":"1","q":{"y":2,"x":1}}`)), "mongo.user[0]#layout")
	expect(t, c.StateDifferences(a, document(`{"_id":"1","q":{"x":1}}`)), "mongo.user[0].q.y")
}

func TestACollectionIsComparedAgainWhenItChanges(t *testing.T) {
	c := comparer(t, random("mongo.user[*].name", ""))
	state := func(documents ...string) *protocol.Snapshot {
		collection := &protocol.Collection{}
		for _, document := range documents {
			collection.Documents = append(collection.Documents, json.RawMessage(document))
		}
		return &protocol.Snapshot{Collections: map[string]*protocol.Collection{"user": collection}}
	}
	first := func() []Difference {
		return c.StateDifferences(state(`{"name":"one","n":1}`), state(`{"name":"two","n":2}`))
	}
	expect(t, first(), "mongo.user[0].n")
	expect(t, first(), "mongo.user[0].n")
	expect(t, c.StateDifferences(state(`{"name":"one","n":1}`), state(`{"name":"two","n":1}`)))
	expect(t, c.StateDifferences(state(`{"name":"one","n":1}`), state(`{"name":"three","n":1}`)), "mongo.user[0].name")
}

func TestARepeatedComparisonFindsThePairsAgain(t *testing.T) {
	c := comparer(t, random("mongo.user[*].name", ""))
	users := func(name string) *protocol.Snapshot {
		return &protocol.Snapshot{Collections: map[string]*protocol.Collection{"user": {Documents: raw(`{"name":"` + name + `"}`)}}}
	}
	before := c.Bindings()
	expect(t, c.StateDifferences(users("the one"), users("the two")))
	c.Restore(before)
	expect(t, c.StateDifferences(users("the one"), users("the two")))
	expect(t, c.Items(body(t, `{"a":"the one"}`), body(t, `{"a":"the two"}`)))
}

func TestTwoTimeoutsAreToldApartOnABusyMachine(t *testing.T) {
	rules, err := LoadRules("../../rules.json")
	if err != nil {
		t.Fatal(err)
	}
	waited := func(milliseconds int64) []Item {
		return RecordItems([]protocol.Record{{HTTP: &protocol.HTTPRecord{Server: "go-pttbbs", WaitedMilliseconds: milliseconds}}})
	}
	const path = "upstream.go-pttbbs.waited_ms"
	for name, test := range map[string]struct {
		a, b int64
		want []string
	}{
		"same":           {10004, 9998, nil},
		"busy machine":   {10900, 9990, nil},
		"8 and not 10":   {9990, 8300, []string{path}},
		"5 and not 3":    {3010, 5010, []string{path}},
		"no time at all": {10000, 0, []string{path}},
	} {
		t.Run(name, func(t *testing.T) {
			expect(t, comparer(t, rules...).Unordered(waited(test.a), waited(test.b)), test.want...)
		})
	}
}
