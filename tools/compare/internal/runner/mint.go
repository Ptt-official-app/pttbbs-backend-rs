package runner

import (
	"crypto/ed25519"
	"crypto/hmac"
	"crypto/sha256"
	"crypto/sha512"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"hash"
	"strconv"
	"strings"
	"time"
)

// Token is a JWT that the step makes before its request, for the ones that the backend itself does
// not issue. Later steps can use it as well, as {{name}}.
type Token struct {
	Name string `json:"name"`
	// Key is oidc or csrf, one of the keys of the backends, or stranger, one that they do not have.
	// Without a key there is no signature.
	Key     string          `json:"key"`
	Header  json.RawMessage `json:"header"`
	Payload json.RawMessage `json:"payload"`
}

const (
	keyOIDC     = "oidc"
	keyCSRF     = "csrf"
	keyStranger = "stranger"
)

var strangersKey = ed25519.NewKeyFromSeed(make([]byte, ed25519.SeedSize))

// clock has the times that a token can hold, relative to the one of the step. They are numbers,
// although the file has them in quotes.
var clock = map[string]time.Duration{
	`"{{an_hour_ago}}"`: -time.Hour,
	`"{{in_an_hour}}"`:  time.Hour,
}

func (v values) mint(token Token, oidcKey ed25519.PrivateKey, now time.Time) error {
	var parts [2]string
	for i, part := range []json.RawMessage{token.Header, token.Payload} {
		text := string(part)
		for name, distance := range clock {
			text = strings.ReplaceAll(text, name, strconv.FormatInt(now.Add(distance).Unix(), 10))
		}
		filled, err := v.fill(text)
		if err != nil {
			return err
		}
		parts[i] = base64.RawURLEncoding.EncodeToString([]byte(filled))
	}
	signed := parts[0] + "." + parts[1]
	signature, err := token.sign([]byte(signed), oidcKey)
	if err != nil {
		return fmt.Errorf("the token %s: %w", token.Name, err)
	}
	v[token.Name] = signed + "." + base64.RawURLEncoding.EncodeToString(signature)
	return nil
}

func (t Token) sign(content []byte, oidcKey ed25519.PrivateKey) ([]byte, error) {
	var header struct {
		Algorithm string `json:"alg"`
	}
	if err := json.Unmarshal(t.Header, &header); err != nil {
		return nil, err
	}
	var private ed25519.PrivateKey
	var secret []byte
	switch t.Key {
	case "":
		return nil, nil
	case keyOIDC:
		private = oidcKey
		// Whoever takes the public key for a secret accepts what anybody can sign.
		secret = oidcKey.Public().(ed25519.PublicKey)
	case keyCSRF:
		secret = []byte(csrfSecret)
	case keyStranger:
		private, secret = strangersKey, []byte("the secret of a stranger")
	default:
		return nil, fmt.Errorf("unknown key %q", t.Key)
	}
	hashes := map[string]func() hash.Hash{"HS256": sha256.New, "HS384": sha512.New384, "HS512": sha512.New}
	switch newHash := hashes[header.Algorithm]; {
	case newHash != nil:
		mac := hmac.New(newHash, secret)
		mac.Write(content)
		return mac.Sum(nil), nil
	case header.Algorithm == "EdDSA" && private != nil:
		return ed25519.Sign(private, content), nil
	}
	return nil, fmt.Errorf("cannot sign %s with %s", header.Algorithm, t.Key)
}

// payload returns the content of a token.
func payload(token string) (string, bool) {
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return "", false
	}
	content, err := base64.RawURLEncoding.DecodeString(parts[1])
	return string(content), err == nil
}
