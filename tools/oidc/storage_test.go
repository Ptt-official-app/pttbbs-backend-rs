package oidc

import (
	"context"
	"crypto/ed25519"
	"errors"
	"fmt"
	"sort"
	"time"

	jose "github.com/go-jose/go-jose/v4"
	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
)

const (
	accessTokenLifetime  = 24 * time.Hour
	refreshTokenLifetime = 240 * time.Hour
)

var (
	errNotFound     = errors.New("not found")
	errInvalidToken = errors.New("invalid token")
)

// client answers like schema.Client: everything that is not a field is the same for all clients.
type client struct {
	ID              string              `json:"id"`
	AppType         op.ApplicationType  `json:"application_type"`
	TokenType       op.AccessTokenType  `json:"access_token_type"`
	Redirects       []string            `json:"redirect_uris"`
	LogoutRedirects []string            `json:"post_logout_redirect_uris"`
	Responses       []oidc.ResponseType `json:"response_types"`
	Grants          []oidc.GrantType    `json:"grant_types"`
}

func (c *client) GetID() string                        { return c.ID }
func (c *client) RedirectURIs() []string               { return c.Redirects }
func (c *client) PostLogoutRedirectURIs() []string     { return c.LogoutRedirects }
func (c *client) ApplicationType() op.ApplicationType  { return c.AppType }
func (c *client) AuthMethod() oidc.AuthMethod          { return oidc.AuthMethodNone }
func (c *client) ResponseTypes() []oidc.ResponseType   { return c.Responses }
func (c *client) GrantTypes() []oidc.GrantType         { return c.Grants }
func (c *client) AccessTokenType() op.AccessTokenType  { return c.TokenType }
func (c *client) IDTokenLifetime() time.Duration       { return accessTokenLifetime }
func (c *client) DevMode() bool                        { return false }
func (c *client) IsScopeAllowed(string) bool           { return true }
func (c *client) IDTokenUserinfoClaimsAssertion() bool { return true }
func (c *client) ClockSkew() time.Duration             { return 0 }

func (c *client) LoginURL(id string) string {
	return "http://localhost:5173/login?authRequestID=" + id
}

func (c *client) RestrictAdditionalIdTokenScopes() func([]string) []string {
	return func(scopes []string) []string { return scopes }
}

func (c *client) RestrictAdditionalAccessTokenScopes() func([]string) []string {
	return func(scopes []string) []string { return scopes }
}

type authRequest struct {
	*oidc.AuthRequest
	id       string
	subject  string
	authTime time.Time
	done     bool
}

func (a *authRequest) GetID() string                      { return a.id }
func (a *authRequest) GetACR() string                     { return "" }
func (a *authRequest) GetAMR() []string                   { return nil }
func (a *authRequest) GetAudience() []string              { return []string{a.ClientID} }
func (a *authRequest) GetAuthTime() time.Time             { return a.authTime }
func (a *authRequest) GetClientID() string                { return a.ClientID }
func (a *authRequest) GetNonce() string                   { return a.Nonce }
func (a *authRequest) GetRedirectURI() string             { return a.RedirectURI }
func (a *authRequest) GetResponseType() oidc.ResponseType { return a.ResponseType }
func (a *authRequest) GetResponseMode() oidc.ResponseMode { return a.ResponseMode }
func (a *authRequest) GetScopes() []string                { return a.Scopes }
func (a *authRequest) GetState() string                   { return a.State }
func (a *authRequest) GetSubject() string                 { return a.subject }
func (a *authRequest) Done() bool                         { return a.done }

func (a *authRequest) GetCodeChallenge() *oidc.CodeChallenge {
	if a.CodeChallenge == "" {
		return nil
	}
	return &oidc.CodeChallenge{Challenge: a.CodeChallenge, Method: a.CodeChallengeMethod}
}

type accessToken struct {
	id, clientID, subject, refreshToken string
	expiration                          time.Time
	scopes                              []string
}

type refreshToken struct {
	id, clientID, subject, accessToken string
	authTime, expiration               time.Time
	amr, audience, scopes              []string
}

type refreshRequest struct{ refreshToken }

func (r *refreshRequest) GetAMR() []string                 { return r.amr }
func (r *refreshRequest) GetAudience() []string            { return r.audience }
func (r *refreshRequest) GetAuthTime() time.Time           { return r.authTime }
func (r *refreshRequest) GetClientID() string              { return r.clientID }
func (r *refreshRequest) GetScopes() []string              { return r.scopes }
func (r *refreshRequest) GetSubject() string               { return r.subject }
func (r *refreshRequest) SetCurrentScopes(scopes []string) { r.scopes = scopes }

// storage keeps in memory what oidcop.Storage keeps in Redis and MongoDB, and implements the same
// optional interfaces of the op package: they decide which grants exist.
type storage struct {
	key           ed25519.PrivateKey
	clients       map[string]*client
	requests      map[string]*authRequest
	codes         map[string]string
	accessTokens  map[string]*accessToken
	refreshTokens map[string]*refreshToken
	lastID        map[string]int

	calls    [][]any
	failures map[string]string
}

var (
	_ op.Storage                  = &storage{}
	_ op.ClientCredentialsStorage = &storage{}
)

func newStorage() *storage {
	s := &storage{
		key:           signingKey,
		clients:       map[string]*client{},
		requests:      map[string]*authRequest{},
		codes:         map[string]string{},
		accessTokens:  map[string]*accessToken{},
		refreshTokens: map[string]*refreshToken{},
		lastID:        map[string]int{},
	}
	for _, c := range clients {
		s.clients[c.ID] = c
	}
	return s
}

func (s *storage) nextID(kind string) string {
	s.lastID[kind]++
	return fmt.Sprintf("%s-%d", kind, s.lastID[kind])
}

// call logs the call, and returns the error that the test wants from it.
func (s *storage) call(method string, args ...any) error {
	s.calls = append(s.calls, append([]any{method}, args...))
	if text, ok := s.failures[method]; ok {
		return errors.New(text)
	}
	return nil
}

func (s *storage) findClient(id string) (op.Client, error) {
	if c, ok := s.clients[id]; ok {
		return c, nil
	}
	return nil, errNotFound
}

func (s *storage) CreateAuthRequest(_ context.Context, request *oidc.AuthRequest, userID string) (op.AuthRequest, error) {
	locales := []string{}
	for _, locale := range request.UILocales {
		locales = append(locales, locale.String())
	}
	if err := s.call("CreateAuthRequest", map[string]any{
		"scopes":                request.Scopes,
		"response_type":         request.ResponseType,
		"client_id":             request.ClientID,
		"redirect_uri":          request.RedirectURI,
		"state":                 request.State,
		"nonce":                 request.Nonce,
		"response_mode":         request.ResponseMode,
		"display":               request.Display,
		"prompt":                request.Prompt,
		"max_age":               request.MaxAge,
		"ui_locales":            locales,
		"id_token_hint":         request.IDTokenHint,
		"login_hint":            request.LoginHint,
		"acr_values":            request.ACRValues,
		"code_challenge":        request.CodeChallenge,
		"code_challenge_method": request.CodeChallengeMethod,
		"request":               request.RequestParam,
	}, userID); err != nil {
		return nil, err
	}
	if len(request.Prompt) == 1 && request.Prompt[0] == "none" {
		return nil, oidc.ErrLoginRequired()
	}
	created := &authRequest{AuthRequest: request, id: s.nextID("request"), subject: userID}
	s.requests[created.id] = created
	return created, nil
}

func (s *storage) AuthRequestByID(_ context.Context, id string) (op.AuthRequest, error) {
	if err := s.call("AuthRequestByID", id); err != nil {
		return nil, err
	}
	if request, ok := s.requests[id]; ok {
		return request, nil
	}
	return nil, errNotFound
}

func (s *storage) AuthRequestByCode(_ context.Context, code string) (op.AuthRequest, error) {
	if err := s.call("AuthRequestByCode", code); err != nil {
		return nil, err
	}
	request, ok := s.requests[s.codes[code]]
	delete(s.codes, code)
	if !ok {
		return nil, errNotFound
	}
	return request, nil
}

func (s *storage) SaveAuthCode(_ context.Context, id, code string) error {
	if err := s.call("SaveAuthCode", id, code); err != nil {
		return err
	}
	s.codes[code] = id
	return nil
}

func (s *storage) DeleteAuthRequest(_ context.Context, id string) error {
	if err := s.call("DeleteAuthRequest", id); err != nil {
		return err
	}
	delete(s.requests, id)
	return nil
}

func describe(request op.TokenRequest) map[string]any {
	described := map[string]any{
		"subject":  request.GetSubject(),
		"audience": request.GetAudience(),
		"scopes":   request.GetScopes(),
	}
	switch request := request.(type) {
	case *authRequest:
		described["type"] = "auth"
		described["client_id"] = request.ClientID
	case *refreshRequest:
		described["type"] = "refresh"
		described["client_id"] = request.clientID
	case *oidc.JWTTokenRequest:
		described["type"] = "jwt"
	default:
		panic(fmt.Sprintf("%T", request))
	}
	return described
}

func (s *storage) createAccessToken(clientID, refresh string, request op.TokenRequest) *accessToken {
	token := &accessToken{
		id:           s.nextID("access"),
		clientID:     clientID,
		subject:      request.GetSubject(),
		refreshToken: refresh,
		expiration:   time.Now().Add(accessTokenLifetime),
		scopes:       request.GetScopes(),
	}
	s.accessTokens[token.id] = token
	return token
}

func (s *storage) CreateAccessToken(_ context.Context, request op.TokenRequest) (string, time.Time, error) {
	if err := s.call("CreateAccessToken", describe(request)); err != nil {
		return "", time.Time{}, err
	}
	clientID := ""
	if request, ok := request.(*authRequest); ok {
		clientID = request.ClientID
	}
	token := s.createAccessToken(clientID, "", request)
	return token.id, token.expiration, nil
}

func (s *storage) CreateAccessAndRefreshTokens(_ context.Context, request op.TokenRequest, current string) (string, string, time.Time, error) {
	if err := s.call("CreateAccessAndRefreshTokens", describe(request), current); err != nil {
		return "", "", time.Time{}, err
	}
	refresh := &refreshToken{
		subject:  request.GetSubject(),
		audience: request.GetAudience(),
		scopes:   request.GetScopes(),
	}
	switch request := request.(type) {
	case *authRequest:
		refresh.clientID, refresh.authTime = request.ClientID, request.authTime
	case *refreshRequest:
		refresh.clientID, refresh.authTime = request.clientID, request.authTime
	}
	if current != "" {
		old, ok := s.refreshTokens[current]
		if !ok {
			return "", "", time.Time{}, errNotFound
		}
		delete(s.refreshTokens, current)
		delete(s.accessTokens, old.accessToken)
		if old.expiration.Before(time.Now()) {
			return "", "", time.Time{}, errInvalidToken
		}
		// The scopes of a refreshed token are not narrowed for good.
		refresh.scopes = old.scopes
	}
	refresh.id = s.nextID("refresh")
	refresh.expiration = time.Now().Add(refreshTokenLifetime)
	access := s.createAccessToken(refresh.clientID, refresh.id, request)
	refresh.accessToken = access.id
	s.refreshTokens[refresh.id] = refresh
	return access.id, refresh.id, access.expiration, nil
}

func (s *storage) TokenRequestByRefreshToken(_ context.Context, token string) (op.RefreshTokenRequest, error) {
	if err := s.call("TokenRequestByRefreshToken", token); err != nil {
		return nil, err
	}
	refresh, ok := s.refreshTokens[token]
	if !ok {
		return nil, errNotFound
	}
	return &refreshRequest{*refresh}, nil
}

func (s *storage) TerminateSession(_ context.Context, userID, clientID string) error {
	if err := s.call("TerminateSession", userID, clientID); err != nil {
		return err
	}
	for id, token := range s.accessTokens {
		if token.subject == userID && token.clientID == clientID {
			delete(s.accessTokens, id)
			delete(s.refreshTokens, token.refreshToken)
		}
	}
	return nil
}

func (s *storage) RevokeToken(_ context.Context, tokenOrID, userID, clientID string) *oidc.Error {
	if err := s.call("RevokeToken", tokenOrID, userID, clientID); err != nil {
		return oidc.ErrServerError()
	}
	if token, ok := s.accessTokens[tokenOrID]; ok {
		if token.clientID != clientID {
			return oidc.ErrInvalidClient().WithDescription("token was not issued for this client")
		}
		delete(s.accessTokens, tokenOrID)
		return nil
	}
	refresh, ok := s.refreshTokens[tokenOrID]
	if !ok {
		return nil
	}
	if refresh.clientID != clientID {
		return oidc.ErrInvalidClient().WithDescription("token was not issued for this client")
	}
	delete(s.refreshTokens, tokenOrID)
	delete(s.accessTokens, refresh.accessToken)
	return nil
}

func (s *storage) GetRefreshTokenInfo(_ context.Context, clientID, token string) (string, string, error) {
	if err := s.call("GetRefreshTokenInfo", clientID, token); err != nil {
		return "", "", err
	}
	refresh, ok := s.refreshTokens[token]
	if !ok {
		return "", "", errNotFound
	}
	if refresh.clientID != clientID {
		return "", "", op.ErrInvalidRefreshToken
	}
	return refresh.subject, refresh.id, nil
}

type key struct{ key ed25519.PrivateKey }

func (k key) ID() string                                  { return signingKeyID }
func (k key) Algorithm() jose.SignatureAlgorithm          { return jose.EdDSA }
func (k key) SignatureAlgorithm() jose.SignatureAlgorithm { return jose.EdDSA }
func (k key) Use() string                                 { return "sig" }

type privateKey struct{ key }

func (k privateKey) Key() any { return k.key.key }

type publicKey struct{ key }

func (k publicKey) Key() any { return k.key.key.Public() }

// The calls that cannot fail and do not depend on the request are not logged.

func (s *storage) SigningKey(context.Context) (op.SigningKey, error) {
	return privateKey{key{s.key}}, nil
}

func (s *storage) SignatureAlgorithms(context.Context) ([]jose.SignatureAlgorithm, error) {
	return []jose.SignatureAlgorithm{jose.EdDSA}, nil
}

func (s *storage) KeySet(context.Context) ([]op.Key, error) {
	return []op.Key{publicKey{key{s.key}}}, nil
}

func (s *storage) Health(context.Context) error { return nil }

func (s *storage) SetUserinfoFromScopes(context.Context, *oidc.UserInfo, string, string, []string) error {
	return nil
}

func (s *storage) GetPrivateClaimsFromScopes(context.Context, string, string, []string) (map[string]any, error) {
	return nil, nil
}

func (s *storage) SetIntrospectionFromToken(context.Context, *oidc.IntrospectionResponse, string, string, string) error {
	panic("introspection cannot be reached")
}

func (s *storage) GetClientByClientID(_ context.Context, id string) (op.Client, error) {
	if err := s.call("GetClientByClientID", id); err != nil {
		return nil, err
	}
	return s.findClient(id)
}

func (s *storage) AuthorizeClientIDSecret(_ context.Context, id, secret string) error {
	if err := s.call("AuthorizeClientIDSecret", id, secret); err != nil {
		return err
	}
	_, err := s.findClient(id)
	return err
}

func (s *storage) ClientCredentials(_ context.Context, id, secret string) (op.Client, error) {
	if err := s.call("ClientCredentials", id, secret); err != nil {
		return nil, err
	}
	return s.findClient(id)
}

func (s *storage) ClientCredentialsTokenRequest(_ context.Context, id string, scopes []string) (op.TokenRequest, error) {
	if err := s.call("ClientCredentialsTokenRequest", id, scopes); err != nil {
		return nil, err
	}
	if _, err := s.findClient(id); err != nil {
		return nil, err
	}
	return &oidc.JWTTokenRequest{Subject: id, Audience: []string{id}, Scopes: scopes}, nil
}

func (s *storage) SetUserinfoFromToken(_ context.Context, info *oidc.UserInfo, tokenID, subject, origin string) error {
	if err := s.call("SetUserinfoFromToken", tokenID, subject, origin); err != nil {
		return err
	}
	token, ok := s.accessTokens[tokenID]
	if !ok {
		return errNotFound
	}
	if token.expiration.Before(time.Now()) {
		return errInvalidToken
	}
	if token.subject != user {
		return errNotFound
	}
	for _, scope := range token.scopes {
		switch scope {
		case oidc.ScopeOpenID:
			info.Subject = token.subject
		case oidc.ScopeEmail:
			info.Email = "sysop@ptt.test"
			info.EmailVerified = true
		case oidc.ScopeProfile:
			info.PreferredUsername = token.subject
			info.Name = "Given <Family>"
			info.FamilyName = "<Family>"
			info.GivenName = "Given"
			info.Locale = oidc.NewLocale(taiwan)
		}
	}
	return nil
}

func (s *storage) GetKeyByIDAndClientID(_ context.Context, keyID, clientID string) (*jose.JSONWebKey, error) {
	if err := s.call("GetKeyByIDAndClientID", keyID, clientID); err != nil {
		return nil, err
	}
	if clientID != "web" || keyID != clientKeyID {
		return nil, errNotFound
	}
	return &jose.JSONWebKey{KeyID: keyID, Use: "sig", Key: clientKey.Public()}, nil
}

func (s *storage) ValidateJWTProfileScopes(context.Context, string, []string) ([]string, error) {
	panic("no assertion can be verified: the keys of clients are Ed25519, which the OP does not accept")
}

func sortedKeys[V any](values map[string]V) []string {
	keys := make([]string, 0, len(values))
	for key := range values {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	return keys
}
