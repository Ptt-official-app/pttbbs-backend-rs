package diff

import (
	"encoding/base64"
	"strings"
	"testing"
)

func code(header, content string) string {
	parts := []string{header, "key", "iv", content, "tag"}
	for i := range parts {
		parts[i] = base64.RawURLEncoding.EncodeToString([]byte(parts[i]))
	}
	return strings.Join(parts, ".")
}

func TestAnEncryptedTokenIsComparedByWhatCanBeSeenOfIt(t *testing.T) {
	const header = `{"alg":"A","iv":"one","tag":"1"}`
	for name, test := range map[string]struct {
		b    string
		want []string
	}{
		"another key":       {code(`{"alg":"A","iv":"two","tag":"2"}`, "other"), nil},
		"algorithm":         {code(`{"alg":"B","iv":"two","tag":"2"}`, "other"), []string{"response.body.code.jwe.header"}},
		"length of the tag": {code(`{"alg":"A","iv":"two","tag":"22"}`, "other"), []string{"response.body.code.jwe.header"}},
		"length":            {code(`{"alg":"A","iv":"two","tag":"2"}`, "longer"), []string{"response.body.code.jwe.content.length"}},
		"no token":          {"a.b.c", []string{"response.body.code"}},
	} {
		t.Run(name, func(t *testing.T) {
			c := comparer(t, &Rule{Path: "response.body.code", Groups: []Group{{Kind: KindJWE}}})
			a := body(t, `{"code":"`+code(header, "first")+`"}`)
			expect(t, c.Items(a, body(t, `{"code":"`+test.b+`"}`)), test.want...)
		})
	}
}

func TestAnEncryptedTokenKeepsItsPartner(t *testing.T) {
	c := comparer(t, &Rule{Path: "response.body.code", Groups: []Group{{Kind: KindJWE}}})
	first, second, third := code("{}", "first"), code("{}", "other"), code("{}", "third")
	expect(t, c.Items(body(t, `{"code":"`+first+`"}`), body(t, `{"code":"`+second+`"}`)))
	expect(t, c.Items(body(t, `{"link":"x?code=`+first+`"}`), body(t, `{"link":"x?code=`+second+`"}`)))
	expect(t, c.Items(body(t, `{"code":"`+first+`"}`), body(t, `{"code":"`+third+`"}`)), "response.body.code")
}

func TestAHashHasToBeTheOneOfAValueOnTheSamePlace(t *testing.T) {
	hash := hashes["sha256_hex"]
	rules := []*Rule{
		random("response.body.secret", ""),
		{Path: "response.body.hash", Groups: []Group{{Kind: KindHash, Of: "sha256_hex"}}},
	}
	for name, test := range map[string]struct {
		a, b string
		want []string
	}{
		"of the partners":  {hash("one"), hash("two"), nil},
		"of another value": {hash("one"), hash("three"), []string{"response.body.hash"}},
		"of none":          {"x", "y", []string{"response.body.hash"}},
		"equal, of none":   {"x", "x", []string{"response.body.hash"}},
	} {
		t.Run(name, func(t *testing.T) {
			c := comparer(t, rules...)
			expect(t, c.Items(body(t, `{"secret":"one"}`), body(t, `{"secret":"two"}`)))
			expect(t, c.Items(body(t, `{"secret":"four"}`), body(t, `{"secret":"three"}`)))
			expect(t, c.Items(body(t, `{"hash":"`+test.a+`"}`), body(t, `{"hash":"`+test.b+`"}`)), test.want...)
		})
	}
}

func TestTheHashInATokenIsTheFirstHalfOfSHA512(t *testing.T) {
	// The first 32 bytes of the published SHA-512 of "abc".
	const want = "3a81oZNherrMQXNJriBBMRLm-k6JqX6iCp7u5ktV05o"
	if got := hashes["half_sha512_base64"]("abc"); got != want {
		t.Errorf("the hash is %q", got)
	}
}
