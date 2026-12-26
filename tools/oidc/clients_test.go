package oidc

import (
	"crypto/ed25519"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"testing"

	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
)

const verifier = "test-only-code-verifier-0123456789-abcdefghijk"

var (
	challenge = oidc.NewSHACodeChallenge(verifier)

	allResponses = []oidc.ResponseType{oidc.ResponseTypeCode, oidc.ResponseTypeIDToken, oidc.ResponseTypeIDTokenOnly}
	allGrants    = []oidc.GrantType{oidc.GrantTypeBearer, oidc.GrantTypeCode, oidc.GrantTypeRefreshToken}
)

// The first two are what schema.NewClient makes; the others only exist when MongoDB was edited.
var clients = []*client{
	{
		ID: "web", AppType: op.ApplicationTypeUserAgent, TokenType: op.AccessTokenTypeJWT,
		Redirects:       []string{"https://web.test/cb"},
		LogoutRedirects: []string{"https://web.test/bye", "https://web.test/bye?from=op", "relative/bye"},
		Responses:       allResponses, Grants: allGrants,
	},
	{
		ID: "app", AppType: op.ApplicationTypeNative, TokenType: op.AccessTokenTypeJWT,
		Redirects: []string{"pttapp://cb", "http://localhost/cb", "http://127.0.0.1/cb?a=1", "https://app.test/cb", "http://app.test/cb"},
		Responses: allResponses, Grants: allGrants,
	},
	{
		ID: "server", AppType: op.ApplicationTypeWeb, TokenType: op.AccessTokenTypeBearer,
		Redirects: []string{"https://server.test/cb", "http://server.test/cb", "server://cb"},
		Responses: allResponses, Grants: append([]oidc.GrantType{oidc.GrantTypeClientCredentials}, allGrants...),
	},
	{
		ID: "machine", AppType: op.ApplicationTypeWeb, TokenType: op.AccessTokenTypeJWT,
		Grants: []oidc.GrantType{oidc.GrantTypeClientCredentials},
	},
	{
		ID: "bare", AppType: op.ApplicationTypeUserAgent, TokenType: op.AccessTokenTypeJWT,
		Redirects: []string{"https://bare.test/cb"},
		Responses: []oidc.ResponseType{oidc.ResponseTypeCode},
	},
	{
		ID: "no-refresh", AppType: op.ApplicationTypeUserAgent, TokenType: op.AccessTokenTypeJWT,
		Redirects: []string{"https://web.test/cb"},
		Responses: allResponses, Grants: []oidc.GrantType{oidc.GrantTypeCode},
	},
	{
		ID: "odd", AppType: op.ApplicationTypeUserAgent, TokenType: op.AccessTokenTypeJWT,
		Redirects: []string{
			"https://web.test/cb?b=2&a=1&bad=%zz&c;d", "https://web.test/cb#part", "https://web.test/%E4%B8%AD?x=%2F",
			"https://web.test/中文", "HTTPS://user:pass@web.test:8443/a b", "https://web.test/%zz", "/relative", "https:opaque",
			"javascript:alert(1)", "https://web.test/cb?q=<\"'&>", "https://web.test/../a//b/./c", "https://[::1]:443/cb",
		},
		Responses: allResponses, Grants: allGrants,
	},
	mixedClient("mixed-web", op.ApplicationTypeWeb),
	mixedClient("mixed-agent", op.ApplicationTypeUserAgent),
	mixedClient("mixed-native", op.ApplicationTypeNative),
}

// The type of the application decides which of these URIs may be used.
func mixedClient(id string, appType op.ApplicationType) *client {
	return &client{
		ID: id, AppType: appType, TokenType: op.AccessTokenTypeJWT,
		Redirects:       []string{"https://mixed.test/cb", "http://mixed.test/cb", "http://localhost/cb", "mixed://cb"},
		LogoutRedirects: []string{"https://mixed.test/bye", "http://localhost/bye"},
		Responses:       allResponses, Grants: allGrants,
	}
}

// TestRecordClients writes what the storage of the Rust tests starts with.
func TestRecordClients(t *testing.T) {
	write(t, "clients.json", map[string]any{
		"note":             "The keys were made for these tests and protect nothing.",
		"signing_key_seed": hex.EncodeToString(signingKey.Seed()),
		"signing_key_id":   signingKeyID,
		"client_key_seed":  hex.EncodeToString(clientKey.Seed()),
		"client_key_id":    clientKeyID,
		"op_key":           opKey,
		"clients":          clients,
	})
}

func webParams(changes ...string) []string {
	return with([]string{
		"client_id", "web",
		"redirect_uri", "https://web.test/cb",
		"response_type", "code",
		"scope", "openid offline_access",
		"state", "st&te",
		"nonce", "n0nce",
		"code_challenge", challenge,
		"code_challenge_method", "S256",
	}, changes...)
}

func authorizeURL(params ...string) string { return "/api/oidc/auth?" + encode(params...) }

func callbackURL(id string) string { return "/api/oidc/auth/callback?" + encode("id", id) }

func codeParams(code string, changes ...string) []string {
	return with([]string{
		"grant_type", "authorization_code",
		"code", code,
		"redirect_uri", "https://web.test/cb",
		"client_id", "web",
		"code_verifier", verifier,
	}, changes...)
}

// getCode goes through /auth, the login and the callback.
func (s *scenario) getCode(changes ...string) string {
	id := s.get("authorize", authorizeURL(webParams(changes...)...)).location(s.t).Query().Get("authRequestID")
	return s.get("callback", callbackURL(id), login(id)).location(s.t).Query().Get("code")
}

type tokens struct{ access, refresh, id string }

func (s *scenario) getTokens(changes ...string) tokens {
	code := s.getCode(changes...)
	params := codeParams(code)
	for i := 0; i < len(changes); i += 2 {
		if changes[i] == "client_id" || changes[i] == "redirect_uri" {
			params = with(params, changes[i], changes[i+1])
		}
	}
	answer := s.post("exchange the code", "/api/oidc/token", form(params...))
	decoded := answer.json(s.t)
	refresh, _ := decoded["refresh_token"].(string)
	return tokens{answer.field(s.t, "access_token"), refresh, answer.field(s.t, "id_token")}
}

func segment(content string) string { return base64.RawURLEncoding.EncodeToString([]byte(content)) }

// jwt signs claims with a header that the caller chooses.
func jwt(key ed25519.PrivateKey, header, claims string) string {
	input := segment(header) + "." + segment(claims)
	return input + "." + base64.RawURLEncoding.EncodeToString(ed25519.Sign(key, []byte(input)))
}

func claims(t *testing.T, values map[string]any, changes ...any) string {
	changed := map[string]any{}
	for name, value := range values {
		changed[name] = value
	}
	for i := 0; i < len(changes); i += 2 {
		if changes[i+1] == nil {
			delete(changed, changes[i].(string))
		} else {
			changed[changes[i].(string)] = changes[i+1]
		}
	}
	encoded, err := json.Marshal(changed)
	if err != nil {
		t.Fatal(err)
	}
	return string(encoded)
}
