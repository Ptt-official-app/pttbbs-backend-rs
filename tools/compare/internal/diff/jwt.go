package diff

import (
	"crypto/ed25519"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"strings"
)

// Keys are the ones that the backends sign with, by a name to show.
type Keys struct {
	HMAC    map[string][]byte
	Ed25519 map[string]ed25519.PublicKey
}

// jwtFacts returns the content of a token, and which key signed it.
func (k Keys) jwtFacts(path, token string) ([]Fact, bool) {
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return nil, false
	}
	header, errHeader := base64.RawURLEncoding.DecodeString(parts[0])
	payload, errPayload := base64.RawURLEncoding.DecodeString(parts[1])
	signature, errSignature := base64.RawURLEncoding.DecodeString(parts[2])
	if errHeader != nil || errPayload != nil || errSignature != nil {
		return nil, false
	}
	facts, ok := flattenJSON(path+".jwt.header", header)
	if !ok {
		return nil, false
	}
	content, ok := flattenJSON(path+".jwt.payload", payload)
	if !ok {
		return nil, false
	}
	facts = append(facts, content...)
	signer := k.signer(header, []byte(parts[0]+"."+parts[1]), signature)
	return append(facts, Fact{path + ".jwt.signed_with", signer}), true
}

func (k Keys) signer(header, signed, signature []byte) string {
	var fields struct {
		Algorithm string `json:"alg"`
	}
	_ = json.Unmarshal(header, &fields)
	switch fields.Algorithm {
	case "HS256":
		for name, key := range k.HMAC {
			mac := hmac.New(sha256.New, key)
			mac.Write(signed)
			if hmac.Equal(mac.Sum(nil), signature) {
				return name
			}
		}
	case "EdDSA":
		for name, key := range k.Ed25519 {
			if ed25519.Verify(key, signed, signature) {
				return name
			}
		}
	}
	// Two signatures that nobody can check are not the same thing.
	return "no known key: " + base64.RawURLEncoding.EncodeToString(signature)
}
