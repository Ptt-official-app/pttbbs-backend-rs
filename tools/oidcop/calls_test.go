package oidcop

import (
	"context"
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"errors"
	"net/http"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
)

type rustCall struct {
	Function  string   `json:"function"`
	Arguments []string `json:"arguments"`
}

// serveRustCall calls a function and answers with its result. The Rust version has the same in
// src/oidcop/go_calls_test.rs.
func serveRustCall(c *gin.Context) {
	call := rustCall{}
	if err := c.ShouldBindJSON(&call); err != nil {
		panic(err)
	}
	result, err := callRust(c, call.Function, call.Arguments)
	answer := gin.H{"result": result}
	if err != nil {
		answer = gin.H{"error": err.Error(), "kind": rustErrorKind(err)}
		// These two fill in what they know before they fail.
		if strings.HasSuffix(call.Function, "FromToken") {
			answer["result"] = result
		}
	}
	c.JSON(http.StatusOK, answer)
}

// rustText is JSON as text, to see the order of the fields.
func rustText(value any) string {
	text, err := json.Marshal(value)
	if err != nil {
		panic(err)
	}
	return string(text)
}

func rustErrorKind(err error) string {
	oidcErr := &oidc.Error{}
	switch {
	case errors.As(err, &oidcErr):
		return "oidc"
	case errors.Is(err, op.ErrInvalidRefreshToken):
		return "refresh"
	}
	return "other"
}

func rustTokenRequest(ctx context.Context, s *Storage, kind string, name string) op.TokenRequest {
	var request op.TokenRequest
	var err error
	switch kind {
	case "id":
		request, err = s.AuthRequestByID(ctx, name)
	case "username":
		request = schema.NewAuthRequestByUsername(name, "app")
	case "refresh":
		request, err = s.TokenRequestByRefreshToken(ctx, name)
	case "client":
		request, err = s.ClientCredentialsTokenRequest(ctx, name, []string{"a", "b"})
	default:
		panic(kind)
	}
	if err != nil {
		panic(err)
	}
	return request
}

func rustAuthRequest(request op.AuthRequest, err error) (any, error) {
	if err != nil {
		return nil, err
	}
	// The order matters: the methods load the login into the request.
	stored := rustText(request)
	authTime := request.GetAuthTime()
	return gin.H{
		"stored": stored, "auth_time": authTime, "subject": request.GetSubject(), "done": request.Done(),
		"id": request.GetID(), "acr": request.GetACR(), "amr": request.GetAMR(), "audience": request.GetAudience(),
		"client_id": request.GetClientID(), "code_challenge": request.GetCodeChallenge(), "nonce": request.GetNonce(),
		"redirect_uri": request.GetRedirectURI(), "response_type": request.GetResponseType(),
		"response_mode": request.GetResponseMode(), "scopes": request.GetScopes(), "state": request.GetState(),
	}, nil
}

func rustClient(client op.Client, err error) (any, error) {
	if err != nil {
		return nil, err
	}
	return gin.H{
		"id": client.GetID(), "application_type": int(client.ApplicationType()),
		"access_token_type": int(client.AccessTokenType()), "redirect_uris": append([]string{}, client.RedirectURIs()...),
		"post_logout_redirect_uris": append([]string{}, client.PostLogoutRedirectURIs()...),
		"response_types": append([]oidc.ResponseType{}, client.ResponseTypes()...),
		"grant_types": append([]oidc.GrantType{}, client.GrantTypes()...), "login_url": client.LoginURL("request 1"),
		"id_token_lifetime": client.IDTokenLifetime(),
	}, nil
}

func callRust(ctx context.Context, function string, a []string) (any, error) {
	s := PROVIDER.Storage().(*Storage)
	switch function {
	case "SetAuthRequestIsAuth":
		return schema.SetAuthRequestIsAuth(a[0], a[1])
	case "AUTH_CALLBACK_URL":
		return AUTH_CALLBACK_URL(ctx, a[0], a[1]), nil
	case "CreateAuthRequest":
		request := &oidc.AuthRequest{}
		if err := json.Unmarshal([]byte(a[0]), request); err != nil {
			panic(err)
		}
		return rustAuthRequest(s.CreateAuthRequest(ctx, request, a[1]))
	case "AuthRequestByID":
		return rustAuthRequest(s.AuthRequestByID(ctx, a[0]))
	case "AuthRequestByCode":
		return rustAuthRequest(s.AuthRequestByCode(ctx, a[0]))
	case "SaveAuthCode":
		return nil, s.SaveAuthCode(ctx, a[0], a[1])
	case "DeleteAuthRequest":
		return nil, s.DeleteAuthRequest(ctx, a[0])
	case "CreateAccessToken":
		id, expiration, err := s.CreateAccessToken(ctx, rustTokenRequest(ctx, s, a[0], a[1]))
		return gin.H{"id": id, "expiration": expiration}, err
	case "CreateAccessAndRefreshTokens":
		id, refresh, expiration, err := s.CreateAccessAndRefreshTokens(ctx, rustTokenRequest(ctx, s, a[0], a[1]), a[2])
		return gin.H{"id": id, "refresh_token": refresh, "expiration": expiration}, err
	case "TokenRequestByRefreshToken":
		request, err := s.TokenRequestByRefreshToken(ctx, a[0])
		if err != nil {
			return nil, err
		}
		result := gin.H{
			"amr": request.GetAMR(), "audience": request.GetAudience(), "auth_time": request.GetAuthTime(),
			"client_id": request.GetClientID(), "scopes": request.GetScopes(), "subject": request.GetSubject(),
		}
		request.SetCurrentScopes([]string{"changed"})
		result["changed_scopes"] = request.GetScopes()
		return result, nil
	case "TerminateSession":
		return nil, s.TerminateSession(ctx, a[0], a[1])
	case "RevokeToken":
		if err := s.RevokeToken(ctx, a[0], a[1], a[2]); err != nil {
			return nil, err
		}
		return nil, nil
	case "GetRefreshTokenInfo":
		userID, tokenID, err := s.GetRefreshTokenInfo(ctx, a[0], a[1])
		return []string{userID, tokenID}, err
	case "GetClientByClientID":
		return rustClient(s.GetClientByClientID(ctx, a[0]))
	case "ClientCredentials":
		return rustClient(s.ClientCredentials(ctx, a[0], a[1]))
	case "AuthorizeClientIDSecret":
		return nil, s.AuthorizeClientIDSecret(ctx, a[0], a[1])
	case "ClientCredentialsTokenRequest":
		request, err := s.ClientCredentialsTokenRequest(ctx, a[0], []string{"a", "b"})
		if err != nil {
			return nil, err
		}
		return gin.H{"subject": request.GetSubject(), "audience": request.GetAudience(), "scopes": request.GetScopes()}, nil
	case "SetUserinfoFromToken":
		userinfo := &oidc.UserInfo{}
		err := s.SetUserinfoFromToken(ctx, userinfo, a[0], a[1], a[2])
		return rustText(userinfo), err
	case "SetIntrospectionFromToken":
		introspection := &oidc.IntrospectionResponse{}
		err := s.SetIntrospectionFromToken(ctx, introspection, a[0], a[1], a[2])
		return rustText(introspection), err
	case "GetKeyByIDAndClientID":
		key, err := s.GetKeyByIDAndClientID(ctx, a[0], a[1])
		if err != nil {
			return nil, err
		}
		return []string{key.KeyID, hex.EncodeToString(key.Key.(ed25519.PublicKey))}, nil
	case "GenAccessAndRefreshTokens":
		// api.genAccessAndRefreshTokens
		client, err := schema.GetClient(a[1])
		if err != nil {
			return nil, err
		}
		request := schema.NewAuthRequestByUsername(a[0], a[1])
		issuerCtx := op.ContextWithIssuer(ctx, types.OIDC_OP_ISSUER)
		access, refresh, validity, err := op.CreateAccessToken(issuerCtx, request, op.AccessTokenTypeJWT, PROVIDER, client, a[2])
		return gin.H{"access_token": access, "refresh_token": refresh, "seconds": validity.Round(10e9).Seconds()}, err
	case "VerifyAccessToken":
		issuerCtx := op.ContextWithIssuer(ctx, types.OIDC_OP_ISSUER)
		claims, err := op.VerifyAccessToken[*oidc.AccessTokenClaims](issuerCtx, a[0], PROVIDER.AccessTokenVerifier(issuerCtx))
		if err != nil {
			return nil, nil
		}
		return claims, nil
	}
	panic("unknown function " + function)
}
