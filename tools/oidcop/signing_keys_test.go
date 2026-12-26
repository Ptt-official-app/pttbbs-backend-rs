package oidcop

import (
	"bytes"
	"crypto/ecdh"
	"crypto/ecdsa"
	"crypto/ed25519"
	"crypto/elliptic"
	"crypto/x509"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/stretchr/testify/require"
)

type rustSigningKey struct {
	Name string `json:"name"`
	// Base64
	File      string `json:"file"`
	Error     string `json:"error"`
	PublicKey string `json:"public_key"`
}

// TestRustSigningKeys records what LoadSigningKey makes of files.
func TestRustSigningKeys(t *testing.T) {
	seed := bytes.Repeat([]byte{42}, ed25519.SeedSize)
	der, err := x509.MarshalPKCS8PrivateKey(ed25519.NewKeyFromSeed(seed))
	require.NoError(t, err)
	valid := string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: der}))
	other, err := x509.MarshalPKCS8PrivateKey(ed25519.NewKeyFromSeed(bytes.Repeat([]byte{7}, ed25519.SeedSize)))
	require.NoError(t, err)
	otherPEM := string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: other}))
	body := base64.StdEncoding.EncodeToString(der)
	block := func(body string) string {
		return "-----BEGIN PRIVATE KEY-----\n" + body + "\n-----END PRIVATE KEY-----\n"
	}
	fromDER := func(der []byte) string { return block(base64.StdEncoding.EncodeToString(der)) }

	publicKey := ed25519.NewKeyFromSeed(seed).Public()
	publicDER, err := x509.MarshalPKIXPublicKey(publicKey)
	require.NoError(t, err)
	p256, err := ecdsa.ParseRawPrivateKey(elliptic.P256(), seed)
	require.NoError(t, err)
	p256DER, err := x509.MarshalPKCS8PrivateKey(p256)
	require.NoError(t, err)
	sec1DER, err := x509.MarshalECPrivateKey(p256)
	require.NoError(t, err)
	x25519, err := ecdh.X25519().NewPrivateKey(seed)
	require.NoError(t, err)
	x25519DER, err := x509.MarshalPKCS8PrivateKey(x25519)
	require.NoError(t, err)

	// sequence{integer version, sequence{oid, parameters}, octet string{key}, rest}
	tlv := func(tag byte, parts ...[]byte) []byte {
		content := bytes.Join(parts, nil)
		require.Less(t, len(content), 128)
		return append([]byte{tag, byte(len(content))}, content...)
	}
	version := []byte{2, 1, 0}
	oid := []byte{6, 3, 0x2b, 0x65, 0x70}
	octets := func(content []byte) []byte { return tlv(4, content) }
	info := func(version []byte, algorithm []byte, key []byte, rest ...[]byte) string {
		return fromDER(tlv(0x30, append([][]byte{version, algorithm, key}, rest...)...))
	}
	algorithm := tlv(0x30, oid)
	key := octets(octets(seed))
	attribute := tlv(0x81, []byte{0}, publicKey.(ed25519.PublicKey))

	files := []struct{ name, file string }{
		{"valid", valid},
		{"built by hand", info(version, algorithm, key)},
		{"CRLF", strings.ReplaceAll(valid, "\n", "\r\n")},
		{"no line break at the end", strings.TrimSuffix(valid, "\n")},
		{"text before and after", "Key of the test\n\n" + valid + "The end"},
		{"text on the line of BEGIN", "x" + valid},
		{"spaces before BEGIN", "  " + valid},
		{"byte order mark", "\ufeff" + valid},
		{"spaces after BEGIN and END", strings.ReplaceAll(valid, "KEY-----\n", "KEY----- \t\n")},
		{"text after END", strings.TrimSuffix(valid, "\n") + "x\n"},
		{"another type", strings.ReplaceAll(valid, "PRIVATE", "SECRET")},
		{"types that differ", strings.Replace(valid, "BEGIN PRIVATE", "BEGIN SECRET", 1)},
		{"no type", "-----BEGIN -----\n" + body + "\n-----END -----\n"},
		{"headers", strings.Replace(valid, "KEY-----\n", "KEY-----\nName: value\nOther:\n\n", 1)},
		{"headers without an empty line", strings.Replace(valid, "KEY-----\n", "KEY-----\nName: value\n", 1)},
		{"only headers", "-----BEGIN PRIVATE KEY-----\na: b\n-----END PRIVATE KEY-----\n"},
		{"headers beyond END", "-----BEGIN PRIVATE KEY-----\na: b\n-----END PRIVATE KEY-----:\nc: d\ne\n" + valid},
		{"headers to the end", "-----BEGIN PRIVATE KEY-----\na: b\n-----END PRIVATE KEY-----:"},
		{"short lines", block(body[:10] + "\n" + body[10:20] + "\n\n" + body[20:])},
		{"one long line with spaces", block(body[:9] + " \t" + body[9:])},
		{"no padding", block(strings.TrimRight(base64.StdEncoding.EncodeToString(append(bytes.Clone(der), 1)), "="))},
		{"base64 for URLs", block("-_" + body[2:])},
		{"another block first", string(pem.EncodeToMemory(&pem.Block{Type: "PUBLIC KEY", Bytes: publicDER})) + valid},
		{"two keys", valid + otherPEM},
		{"broken base64 first", block("*") + valid},
		{"BEGIN without END first", "-----BEGIN PRIVATE KEY-----\nabc\n" + valid},
		{"END without BEGIN first", "\n-----END PRIVATE KEY-----\n" + valid},
		{"END without a line of its own first", "x-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\n" + valid},
		{"no END", strings.Split(valid, "\n-----END")[0]},
		{"cut END", strings.TrimSuffix(valid, "Y-----\n")},
		{"BEGIN without dashes", strings.Replace(valid, "KEY-----\n", "KEY---\n", 1)},
		{"empty block", "-----BEGIN PRIVATE KEY-----\n-----END PRIVATE KEY-----\n"},
		{"empty block with a line", block("")},
		{"empty file", ""},
		{"no PEM", "not a pem"},
		{"DER", string(der)},
		{"public key", string(pem.EncodeToMemory(&pem.Block{Type: "PUBLIC KEY", Bytes: publicDER}))},
		{"P-256 key", fromDER(p256DER)},
		{"P-256 key in SEC 1", fromDER(sec1DER)},
		{"X25519 key", fromDER(x25519DER)},
		{"unknown algorithm", info(version, tlv(0x30, []byte{6, 3, 0x2b, 0x65, 0x72}), key)},
		{"version 2 with the public key", info([]byte{2, 1, 1}, algorithm, key, attribute)},
		{"another public key", info([]byte{2, 1, 1}, algorithm, key, tlv(0x81, make([]byte, 33)))},
		{"public key in version 1", info(version, algorithm, key, attribute)},
		{"large version", info([]byte{2, 4, 1, 2, 3, 4}, algorithm, key)},
		{"version of 8 bytes", info([]byte{2, 8, 1, 2, 3, 4, 5, 6, 7, 8}, algorithm, key)},
		{"version of 9 bytes", info([]byte{2, 9, 1, 2, 3, 4, 5, 6, 7, 8, 9}, algorithm, key)},
		{"version of 9 bytes with a zero", info([]byte{2, 9, 0, 0xff, 3, 4, 5, 6, 7, 8, 9}, algorithm, key)},
		{"negative version of 9 bytes", info([]byte{2, 9, 0xff, 1, 2, 3, 4, 5, 6, 7, 8}, algorithm, key)},
		{"version with a needless zero", info([]byte{2, 2, 0, 1}, algorithm, key)},
		{"version with needless ones", info([]byte{2, 2, 0xff, 0x80}, algorithm, key)},
		{"empty version", info([]byte{2, 0}, algorithm, key)},
		{"negative version", info([]byte{2, 1, 0xff}, algorithm, key)},
		{"version that is no integer", info([]byte{1, 1, 0xff}, algorithm, key)},
		{"null as parameters", info(version, tlv(0x30, oid, []byte{5, 0}), key)},
		{"bytes behind the key", fromDER(append(bytes.Clone(der), 1, 2, 3))},
		{"bytes behind the seed", info(version, algorithm, octets(append(octets(seed), 1, 2)))},
		{"seed that is not wrapped", info(version, algorithm, octets(seed))},
		{"short seed", info(version, algorithm, octets(octets(seed[1:])))},
		{"long seed", info(version, algorithm, octets(octets(append(bytes.Clone(seed), 1))))},
		{"cut key", fromDER(der[:len(der)-1])},
		{"no private key", fromDER(tlv(0x30, version, algorithm))},
	}

	records := make([]rustSigningKey, 0, len(files))
	path := filepath.Join(t.TempDir(), "key.pem")
	for _, file := range files {
		require.NoError(t, os.WriteFile(path, []byte(file.file), 0o600))
		record := rustSigningKey{Name: file.name, File: base64.StdEncoding.EncodeToString([]byte(file.file))}
		key, err := LoadSigningKey("key_id", path)
		if err != nil {
			record.Error = err.Error()
		} else {
			record.PublicKey = hex.EncodeToString(key.pubkey)
		}
		records = append(records, record)
	}
	text, err := json.MarshalIndent(records, "", " ")
	require.NoError(t, err)
	require.NoError(t, os.WriteFile(filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), "signing_keys.json"), append(text, '\n'), 0o644))
}
