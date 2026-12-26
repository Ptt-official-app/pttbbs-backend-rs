package runner

import (
	"crypto/ed25519"
	"crypto/hmac"
	"crypto/sha256"
	"crypto/sha512"
	"encoding/base64"
	"encoding/json"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

func TestAMintedTokenHasTheSignatureOfItsKey(t *testing.T) {
	public, private, err := ed25519.GenerateKey(nil)
	if err != nil {
		t.Fatal(err)
	}
	now := time.Now()
	for _, test := range []struct {
		algorithm, key string
		verify         []byte
		valid          bool
	}{
		{"EdDSA", keyOIDC, public, true},
		{"EdDSA", keyStranger, public, false},
		{"HS256", keyCSRF, []byte(csrfSecret), true},
		{"HS512", keyCSRF, []byte(csrfSecret), true},
		{"HS256", keyStranger, []byte(csrfSecret), false},
		{"HS256", keyOIDC, public, true},
	} {
		v := values{"user": "u1"}
		token := Token{
			Name: "t", Key: test.key, Header: json.RawMessage(`{"alg":"` + test.algorithm + `"}`),
			Payload: json.RawMessage(`{"sub":"{{user}}","exp":"{{in_an_hour}}"}`),
		}
		if err := v.mint(token, private, now); err != nil {
			t.Fatal(err)
		}
		if got := signedWith(v["t"], test.algorithm, test.verify); got != test.valid {
			t.Errorf("%s with %s: %t", test.algorithm, test.key, got)
		}
		content, _ := payload(v["t"])
		var claims map[string]any
		if err := json.Unmarshal([]byte(content), &claims); err != nil {
			t.Fatal(err)
		}
		if claims["sub"] != "u1" || claims["exp"] != float64(now.Add(time.Hour).Unix()) {
			t.Errorf("claims: %v", claims)
		}
	}
	v := values{}
	if err := v.mint(Token{Name: "t", Header: json.RawMessage(`{"alg":"none"}`), Payload: json.RawMessage(`{}`)}, private, now); err != nil {
		t.Fatal(err)
	}
	if !strings.HasSuffix(v["t"], ".") {
		t.Errorf("%s has a signature", v["t"])
	}
	if err := v.mint(Token{Name: "t", Key: keyCSRF, Header: json.RawMessage(`{"alg":"EdDSA"}`), Payload: json.RawMessage(`{}`)}, private, now); err == nil {
		t.Error("a secret signed with EdDSA")
	}
}

func signedWith(token, algorithm string, key []byte) bool {
	end := strings.LastIndexByte(token, '.')
	signature, err := base64.RawURLEncoding.DecodeString(token[end+1:])
	if err != nil {
		return false
	}
	if algorithm == "EdDSA" {
		return ed25519.Verify(key, []byte(token[:end]), signature)
	}
	mac := hmac.New(sha256.New, key)
	if algorithm == "HS512" {
		mac = hmac.New(sha512.New, key)
	}
	mac.Write([]byte(token[:end]))
	return hmac.Equal(mac.Sum(nil), signature)
}

func TestSavedValuesAreFilledIntoChanges(t *testing.T) {
	step := &Step{Prepare: []protocol.Change{
		{Collection: "user", Filter: json.RawMessage(`{"username":"{{name}}"}`), Set: json.RawMessage(`{"perm":1}`)},
		{Key: "oprefresh:{{name}}", Pattern: "a", With: "{{name}}"},
	}}
	changes, err := values{"name": "x"}.changes(step)
	if err != nil {
		t.Fatal(err)
	}
	if string(changes[0].Filter) != `{"username":"x"}` || changes[1].Key != "oprefresh:x" || changes[1].With != "x" {
		t.Errorf("changes: %+v", changes)
	}
	if step.Prepare[1].Key != "oprefresh:{{name}}" {
		t.Error("the case itself has changed")
	}
	if _, err := (values{}).changes(step); err == nil {
		t.Error("an unknown value was accepted")
	}
}

func TestAHeaderCanBeRepeatedOrTakenAway(t *testing.T) {
	step := &Step{Method: "GET", Path: "/%zz", Headers: map[string]Strings{"Origin": {"a", "{{b}}"}, "X-Forwarded-For": {}}}
	request, err := values{"b": "b"}.request(step, "198.51.100.1")
	if err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(request.Header["Origin"], ","); got != "a,b" {
		t.Errorf("Origin: %s", got)
	}
	if _, ok := request.Header["X-Forwarded-For"]; ok || !strings.HasSuffix(request.URL, "/%zz") {
		t.Errorf("request: %+v", request)
	}
}
