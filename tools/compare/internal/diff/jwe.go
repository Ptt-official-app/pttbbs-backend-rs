package diff

import (
	"crypto/sha256"
	"crypto/sha512"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
)

// hashes are the ways in which a hash of a random value is written.
var hashes = map[string]func(string) string{
	"sha256_hex": func(text string) string {
		sum := sha256.Sum256([]byte(text))
		return hex.EncodeToString(sum[:])
	},
	// The at_hash and c_hash of a token that is signed with Ed25519.
	"half_sha512_base64": func(text string) string {
		sum := sha512.Sum512([]byte(text))
		return base64.RawURLEncoding.EncodeToString(sum[:sha512.Size/2])
	},
}

// jweFacts returns what can be seen of an encrypted token without its key.
func jweFacts(path, token string) ([]Fact, bool) {
	parts := strings.Split(token, ".")
	if len(parts) != 5 {
		return nil, false
	}
	raw, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return nil, false
	}
	var header map[string]any
	if err := json.Unmarshal(raw, &header); err != nil {
		return nil, false
	}
	for _, random := range []string{"iv", "tag"} {
		if text, ok := header[random].(string); ok {
			header[random] = fmt.Sprintf("%d characters", len(text))
		}
	}
	shown, err := json.Marshal(header)
	if err != nil {
		return nil, false
	}
	facts := []Fact{{path + ".jwe.header", string(shown)}}
	for i, name := range []string{"key", "iv", "content", "tag"} {
		part, err := base64.RawURLEncoding.DecodeString(parts[i+1])
		if err != nil {
			return nil, false
		}
		facts = append(facts, Fact{path + ".jwe." + name + ".length", strconv.Itoa(len(part))})
	}
	return facts, true
}
