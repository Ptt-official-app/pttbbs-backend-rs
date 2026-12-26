package oidc

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"testing"
	"testing/synctest"
	"time"

	jose "github.com/go-jose/go-jose/v4"
	"github.com/zitadel/oidc/v3/pkg/client/rp"
	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
)

type rustTokens struct {
	Access  string `json:"access_token"`
	Refresh string `json:"refresh_token"`
	ID      string `json:"id_token"`
}

// rustLogin is what src/oidcop/op/flow_test.rs writes. It has the clients and keys of this package.
type rustLogin struct {
	AuthRequestID string             `json:"auth_request_id"`
	Code          string             `json:"code"`
	Web           rustTokens         `json:"web"`
	Server        rustTokens         `json:"server"`
	ServerCode    string             `json:"server_code"`
	Keys          jose.JSONWebKeySet `json:"keys"`
}

type keySet struct{ jose.JSONWebKeySet }

func (k keySet) VerifySignature(_ context.Context, jws *jose.JSONWebSignature) ([]byte, error) {
	for _, key := range k.Key(jws.Signatures[0].Header.KeyID) {
		return jws.Verify(key)
	}
	return nil, errors.New("unknown key")
}

func check(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func expect(t *testing.T, what string, got, want any) {
	t.Helper()
	if got != want {
		t.Errorf("%s: got %v, want %v", what, got, want)
	}
}

// verify runs a test with a storage that knows the login, as if both versions shared the databases.
func verify(t *testing.T, run func(t *testing.T, s *scenario, login *rustLogin)) {
	now := time.Now()
	synctest.Test(t, func(t *testing.T) {
		time.Sleep(time.Until(now))
		s, login := newRustSession(t)
		run(t, s, login)
	})
}

func newRustSession(t *testing.T) (*scenario, *rustLogin) {
	content, err := os.ReadFile(os.Getenv("RUST_LOGIN_FILE"))
	check(t, err)
	login := &rustLogin{}
	check(t, json.Unmarshal(content, login))

	storage := newStorage()
	provider, err := newProvider(defaultConfig, storage)
	check(t, err)

	now := time.Now()
	scopes := []string{"openid", "profile", "offline_access"}
	storage.codes[login.Code] = login.AuthRequestID
	storage.requests[login.AuthRequestID] = &authRequest{
		AuthRequest: &oidc.AuthRequest{
			ClientID: "web", RedirectURI: "https://web.test/cb", ResponseType: oidc.ResponseTypeCode, Scopes: scopes,
			CodeChallenge: challenge, CodeChallengeMethod: oidc.CodeChallengeMethodS256,
		},
		id: login.AuthRequestID, subject: user, authTime: now, done: true,
	}
	for id, tokens := range map[string]rustTokens{"web": login.Web, "server": login.Server} {
		storage.refreshTokens[tokens.Refresh] = &refreshToken{
			id: tokens.Refresh, clientID: id, subject: user, authTime: now, expiration: now.Add(time.Hour), scopes: scopes,
		}
	}
	return &scenario{t: t, storage: storage, provider: provider}, login
}

func TestVerifyCode(t *testing.T) {
	verify(t, func(t *testing.T, s *scenario, login *rustLogin) {
		id, err := op.NewAES256GCMCrypto(cryptoKey, "test-only-op-key-id").Decrypt(login.Code)
		check(t, err)
		expect(t, "auth request of the code", id, login.AuthRequestID)

		answer := s.post("exchange", tokenURL, form(codeParams(login.Code)...))
		expect(t, "status of the exchange", answer.Status, 200)
		answer = s.get("userinfo", "/api/oidc/user", bearer(answer.field(t, "access_token")))
		expect(t, "user of the new token", answer.field(t, "sub"), user)
	})
}

func TestVerifyAccessTokens(t *testing.T) {
	verify(t, func(t *testing.T, s *scenario, login *rustLogin) {
		for id, token := range map[string]string{"web": login.Web.Access, "server": login.Server.Access} {
			// The storage knows no token yet, so the answer has to come from it and not from the OP.
			unknown := s.get("unknown", "/api/oidc/user", bearer(token))
			expect(t, "status of an unknown token", unknown.Status, 403)
			calls := s.storage.calls
			expect(t, "calls", len(calls), 1)
			tokenID, subject := calls[0][1].(string), calls[0][2].(string)
			expect(t, "subject", subject, user)

			s.storage.accessTokens[tokenID] = &accessToken{
				id: tokenID, clientID: id, subject: user, expiration: time.Now().Add(time.Hour), scopes: []string{"openid"},
			}
			answer := s.get("userinfo", "/api/oidc/user", bearer(token))
			expect(t, "status", answer.Status, 200)
			expect(t, "user", answer.field(t, "sub"), user)

			revoked := s.post("revoke", "/api/oidc/revoke", form("token", token, "client_id", id, "token_type_hint", "access_token"))
			expect(t, "status of the revocation", revoked.Status, 200)
			again := s.get("userinfo", "/api/oidc/user", bearer(token))
			expect(t, "status after the revocation", again.Status, 403)
		}
	})
}

func TestVerifyIDTokens(t *testing.T) {
	verify(t, func(t *testing.T, s *scenario, login *rustLogin) {
		for id, tokens := range map[string]rustTokens{"web": login.Web, "server": login.Server} {
			// These are the steps of rp.VerifyIDToken without the check of the subject, which the ID
			// tokens of the Go version do not have either.
			claims := &oidc.IDTokenClaims{}
			payload, err := oidc.ParseToken(tokens.ID, claims)
			check(t, err)
			check(t, oidc.CheckIssuer(claims, issuer))
			check(t, oidc.CheckAudience(claims, id))
			check(t, oidc.CheckAuthorizedParty(claims, id))
			check(t, oidc.CheckSignature(t.Context(), tokens.ID, payload, claims, []string{string(jose.EdDSA)}, keySet{login.Keys}))
			check(t, oidc.CheckExpiration(claims, 0))
			check(t, oidc.CheckIssuedAt(claims, time.Minute, time.Second))
			check(t, oidc.CheckNonce(claims, "n0nce"))
			check(t, rp.VerifyAccessToken(tokens.Access, claims.AccessTokenHash, claims.SignatureAlg))
			if id == "server" {
				hash, err := oidc.ClaimHash(login.ServerCode, claims.SignatureAlg)
				check(t, err)
				expect(t, "c_hash", claims.CodeHash, hash)
			}
		}
	})
}

func TestVerifyRefreshTokens(t *testing.T) {
	verify(t, func(t *testing.T, s *scenario, login *rustLogin) {
		for id, tokens := range map[string]rustTokens{"web": login.Web, "server": login.Server} {
			answer := s.post("refresh", tokenURL, form("grant_type", "refresh_token", "refresh_token", tokens.Refresh, "client_id", id))
			expect(t, "status of "+id, answer.Status, 200)
		}
	})
}

// TestVerifyForeignKey makes sure that the check of the code can fail.
func TestVerifyForeignKey(t *testing.T) {
	verify(t, func(t *testing.T, s *scenario, login *rustLogin) {
		other := cryptoKey
		other[0] ^= 1
		if id, err := op.NewAES256GCMCrypto(other, "test-only-op-key-id").Decrypt(login.Code); err == nil {
			t.Errorf("a code was decrypted with another key: %q", id)
		}
	})
}
