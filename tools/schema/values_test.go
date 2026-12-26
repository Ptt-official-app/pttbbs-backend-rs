package schema

import (
	"crypto/ed25519"
	"encoding/json"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
	"go.mongodb.org/mongo-driver/bson"
	"golang.org/x/text/language"
)

// The values here are the same as in src/schema/go_values_test.rs.

const rustText = "<測試> & \"\\\u2028"

// rustSecrets are the values that a writer chooses at random. A reader needs them.
type rustSecrets struct {
	EmailToken     string `json:"email_token" bson:"email_token"`
	LockToken      string `json:"lock_token" bson:"lock_token"`
	CallbackSecret string `json:"callback_secret" bson:"callback_secret"`
}

func setRustConfig() {
	types.EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION = 300 * time.Second
	types.ACCESS_TOKEN_EXPIRE_TS_DURATION = 1000 * time.Second
	types.REFRESH_TOKEN_EXPIRE_TS_DURATION = 2000 * time.Second
}

func rustTime() time.Time {
	return time.Date(2024, 2, 29, 12, 34, 56, 789012300, time.FixedZone("", 8*60*60))
}

func rustAccessToken() *AccessToken {
	return NewAccessToken("SYSOP", rustText, 1234567890123456789)
}

func rustClient() *Client {
	return &Client{
		ClientID: "full", ClientName: rustText,
		TheApplicationType: op.ApplicationTypeNative, TheAccessTokenType: op.AccessTokenTypeJWT,
		TheRedirectURIs: []string{"https://example.com/cb"}, ThePostLogoutRedirectURIs: []string{},
		TheResponseTypes: []oidc.ResponseType{oidc.ResponseTypeCode}, TheGrantTypes: []oidc.GrantType{oidc.GrantTypeCode},
		ClientType: types.CLIENT_TYPE_APP, RemoteAddr: "127.0.0.1", UpdateNanoTS: 1234567890123456789,
	}
}

func rustNewClient() *Client {
	client := NewClient("new", types.CLIENT_TYPE_WEB, nil, "")
	client.UpdateNanoTS = 1
	return client
}

func rustOIDCKey() *OIDCKey {
	key := make(ed25519.PublicKey, ed25519.PublicKeySize)
	for i := range key {
		key[i] = byte(i)
	}
	return &OIDCKey{ClientID: "full", KeyID: "key", Key: &key}
}

func rustAuthRequest() *OIDCAuthRequest {
	maxAge := uint(90)
	authReq := NewAuthRequest(&oidc.AuthRequest{
		ClientID: "client", RedirectURI: "https://example.com/cb?a=b&c=d", State: rustText, Nonce: "nonce",
		Prompt: oidc.SpaceDelimitedArray{oidc.PromptLogin, "unknown"}, UILocales: oidc.Locales{language.MustParse("zh-TW"), language.English},
		LoginHint: "hint", MaxAge: &maxAge, Scopes: oidc.SpaceDelimitedArray{oidc.ScopeOpenID},
		ResponseType: oidc.ResponseTypeCode, ResponseMode: oidc.ResponseModeQuery,
		CodeChallenge: "challenge", CodeChallengeMethod: oidc.CodeChallengeMethodS256,
	}, "")
	authReq.ID = "full"
	authReq.ACR = "acr"
	authReq.AMR = []string{"pwd"}
	authReq.CreationDate = rustTime()
	return authReq
}

func rustAuthRequestByUsername() *OIDCAuthRequest {
	authReq := NewAuthRequestByUsername("SYSOP", "client")
	authReq.ID = "username"
	authReq.CreationDate = rustTime()
	authReq.AuthTime = rustTime().UTC()
	return authReq
}

func rustEmptyAuthRequest() *OIDCAuthRequest {
	return &OIDCAuthRequest{ID: "empty"}
}

func rustOIDCAccessToken() *OIDCAccessToken {
	return &OIDCAccessToken{
		ID: "full", ApplicationID: "client", Subject: "SYSOP", RefreshTokenID: "refresh",
		Audience: []string{"client"}, Expiration: rustTime(), Scopes: []string{"openid", rustText},
	}
}

func rustEmptyOIDCAccessToken() *OIDCAccessToken {
	return &OIDCAccessToken{ID: "empty", ApplicationID: "client", Subject: "SYSOP", Audience: []string{}}
}

func rustOIDCRefreshToken() *OIDCRefreshToken {
	return &OIDCRefreshToken{
		ID: "full", Token: "token", AuthTime: rustTime(), AMR: []string{"pwd"}, Audience: []string{"client"},
		Subject: "SYSOP", ApplicationID: "client", Expiration: rustTime().Truncate(time.Second), Scopes: []string{"openid"}, AccessToken: "access",
	}
}

func rustEmptyOIDCRefreshToken() *OIDCRefreshToken {
	return &OIDCRefreshToken{ID: "empty"}
}

// writeRustState stores one value of every kind.
func writeRustState(t *testing.T) (secrets rustSecrets) {
	require.NoError(t, UpdateAccessToken(rustAccessToken()))
	require.NoError(t, CreateClient(rustClient()))
	require.NoError(t, UpdateClient(rustNewClient()))
	for _, key := range []*OIDCKey{rustOIDCKey(), {ClientID: "full", KeyID: "no key"}} {
		_, err := OIDCKey_c.CreateOnly(bson.M{OIDC_KEY_KEY_ID_b: key.KeyID}, key)
		require.NoError(t, err)
	}

	writeRustArticles(t)
	writeRustUsers(t)

	require.NoError(t, Set2FA("SYSOP", "test@example.com", rustText, 10*time.Second))
	for range 2 {
		_, err := Incr2FAAttempt("SYSOP", 20*time.Second)
		require.NoError(t, err)
	}
	_, err := IncrAuthRateLimit("127.0.0.1", 30*time.Second)
	require.NoError(t, err)
	secrets.EmailToken, err = SetEmailVerification("a+<b>@example.com", 40*time.Second)
	require.NoError(t, err)
	secrets.LockToken, err = TryLock("key", 50*time.Second)
	require.NoError(t, err)

	for _, authReq := range []*OIDCAuthRequest{rustAuthRequest(), rustAuthRequestByUsername(), rustEmptyAuthRequest()} {
		require.NoError(t, SaveAuthRequest(authReq))
	}
	secrets.CallbackSecret, err = SetAuthRequestIsAuth("full", "SYSOP")
	require.NoError(t, err)
	require.NoError(t, SaveOIDCCode("full", "code"))
	require.NoError(t, SetOIDCAccessToken(rustOIDCAccessToken()))
	require.NoError(t, SetOIDCAccessToken(rustEmptyOIDCAccessToken()))
	require.NoError(t, SetOIDCRefreshToken(rustOIDCRefreshToken()))
	require.NoError(t, SetOIDCRefreshToken(rustEmptyOIDCRefreshToken()))
	return secrets
}

// readRustState checks that every value of writeRustState can be read, and uses up the one-time
// values.
func readRustState(t *testing.T, secrets rustSecrets) {
	accessToken := &AccessToken{}
	require.NoError(t, AccessToken_c.FindOne(bson.M{ACCESS_TOKEN_USER_ID_b: bbs.UUserID("SYSOP")}, accessToken, nil))
	require.Equal(t, rustAccessToken(), accessToken)
	for _, expected := range []*Client{rustClient(), rustNewClient()} {
		client, err := GetClient(expected.ClientID)
		require.NoError(t, err)
		require.Equal(t, expected, client)
	}
	for _, expected := range []*OIDCKey{rustOIDCKey(), {ClientID: "full", KeyID: "no key"}} {
		key, err := GetOIDCKey(expected.ClientID, expected.KeyID)
		require.NoError(t, err)
		require.Equal(t, expected, key)
	}
	require.ErrorIs(t, UpdateClient(rustClient()), ErrNoMatch)

	readRustArticles(t)
	readRustUsers(t)

	twoFactor, err := Get2FA("SYSOP")
	require.NoError(t, err)
	require.Equal(t, rustText, twoFactor.Token)
	attempts, err := Incr2FAAttempt("SYSOP", 20*time.Second)
	require.NoError(t, err)
	require.EqualValues(t, 3, attempts)
	requests, err := IncrAuthRateLimit("127.0.0.1", 30*time.Second)
	require.NoError(t, err)
	require.EqualValues(t, 2, requests)
	emailVerification, err := GetEmailVerification(secrets.EmailToken)
	require.NoError(t, err)
	require.Equal(t, "a+<b>@example.com", emailVerification.Email)

	require.NoError(t, Unlock("key", "another token"))
	_, err = TryLock("key", time.Second)
	require.Error(t, err)
	require.NoError(t, Unlock("key", secrets.LockToken))
	_, err = TryLock("key", time.Second)
	require.NoError(t, err)

	for _, expected := range []*OIDCAuthRequest{rustAuthRequest(), rustAuthRequestByUsername(), rustEmptyAuthRequest()} {
		authReq, err := GetOIDCAuthRequestByRequestID(expected.ID)
		require.NoError(t, err)
		requireSameJSON(t, expected, authReq)
		require.Equal(t, expected.ID == "full", authReq.Done())
		if authReq.Done() {
			require.Equal(t, "SYSOP", authReq.GetSubject())
			require.Less(t, time.Since(authReq.GetAuthTime()).Abs(), time.Hour)
		}
	}
	require.Error(t, SaveAuthRequest(rustAuthRequest()))
	_, err = SetAuthRequestIsAuth("full", "another user")
	require.Error(t, err)
	for _, expected := range []bool{true, false} {
		isValid, err := ConsumeAuthRequestCallbackSecret("full", secrets.CallbackSecret)
		require.NoError(t, err)
		require.Equal(t, expected, isValid)
	}
	requestID, err := ConsumeOIDCCode("code")
	require.NoError(t, err)
	require.Equal(t, "full", requestID)
	_, err = ConsumeOIDCCode("code")
	require.ErrorIs(t, err, ErrNotFound)

	accessTokens, err := GetOIDCAccessTokensBySubjectAndClientID("SYSOP", "client")
	require.NoError(t, err)
	require.Len(t, accessTokens, 2)
	for _, expected := range []*OIDCAccessToken{rustOIDCAccessToken(), rustEmptyOIDCAccessToken()} {
		token, err := GetOIDCAccessToken(expected.ID)
		require.NoError(t, err)
		requireSameJSON(t, expected, token)
		require.NoError(t, DeleteOIDCAccessToken(expected.ID))
	}
	for _, expected := range []*OIDCRefreshToken{rustOIDCRefreshToken(), rustEmptyOIDCRefreshToken()} {
		token, err := ConsumeOIDCRefreshToken(expected.ID)
		require.NoError(t, err)
		requireSameJSON(t, expected, token)
		_, err = GetOIDCRefreshToken(expected.ID)
		require.ErrorIs(t, err, ErrNotFound)
	}
}

// requireSameJSON compares times by their text, since the pointers to their zones differ.
func requireSameJSON(t *testing.T, expected any, got any) {
	expectedText, err := json.Marshal(expected)
	require.NoError(t, err)
	gotText, err := json.Marshal(got)
	require.NoError(t, err)
	require.Equal(t, string(expectedText), string(gotText))
}
