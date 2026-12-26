package oidc

import (
	"net/url"
	"slices"
)

// recordFieldNames sends the names that zitadel/schema finds in the Go structs of the requests: those
// of embedded structs, of their fields, and ones that lead nowhere.
func recordFieldNames(s *scenario) {
	const target = "/api/oidc/revoke"
	with := func(params []string, name, value string) option {
		return form(append(slices.Clone(params), name, value)...)
	}
	revocation := []string{"token", "<nothing>", "token_type_hint", "access_token", "client_id", "web"}
	names := []string{
		"RevocationRequest.token.x", "RevocationRequest.client_id", "RevocationRequest.client_assertion", "RevocationRequest.ClientAssertionParams",
		"ClientAssertionParams.client_assertion", "ClientAssertionParams.client_assertion.x", "ClientAssertionParams.client_assertion_type", "ClientAssertionParams.token", "ClientAssertionParams.RevocationRequest",
		"TokenTypeHint", "ClientID", "ClientSecret", "token.x", "client_id.x", "", ".", "..", "0",
	}
	for _, name := range []string{
		"RevocationRequest", "revocationrequest", "REVOCATIONREQUEST", "Revocation\u017fRequest", "Revocation_request", "ClientAssertionParams", "clientassertionparams", "ClientA\u017f\u017fertionParam\u017f",
	} {
		names = append(names, name, name+".", "."+name, name+".0", name+".x", name+"."+name, name+" ")
	}
	for _, name := range names {
		s.post("revoke "+name, target, with(revocation, name, "x"))
	}
	for _, name := range []string{"RevocationRequest", "ClientAssertionParams"} {
		for _, values := range [][]string{{""}, {"", ""}, {"x", "y"}, {"x", ""}, {"", "x"}, {" "}} {
			query := url.Values{name: values}.Encode()
			s.post("revoke with "+query, target+"?"+query, form(revocation...))
		}
		s.post("revoke with "+name+" in the body and an empty one in the query", target+"?"+name+"=", with(revocation, name, "x"))
	}

	// The structs of the other endpoints embed nothing.
	for _, endpoint := range []struct {
		label, target string
		params        []string
	}{
		{"auth", "/api/oidc/auth", webParams()},
		{"callback", "/api/oidc/auth/callback", []string{"id", "nothing"}},
		{"end_session", "/api/oidc/end_session", []string{"client_id", "web"}},
		{"userinfo", "/api/oidc/user", []string{"access_token", "x"}},
		{"code", tokenURL, codeParams("x")},
		{"refresh_token", tokenURL, []string{"grant_type", "refresh_token", "refresh_token", "x", "client_id", "web"}},
		{"client_credentials", tokenURL, []string{"grant_type", "client_credentials", "client_id", "machine", "client_secret", "secret"}},
		{"jwt-bearer", tokenURL, []string{"grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer", "assertion", "x"}},
	} {
		for _, name := range []string{
			"RevocationRequest", "ClientAssertionParams", "ClientAssertionParams.client_assertion",
			"AuthRequest", "AccessTokenRequest", "RefreshTokenRequest", "ClientCredentialsRequest", "JWTProfileGrantRequest", "EndSessionRequest", "UserInfoRequest",
			"MaxAge", "UILocales", "client_id.x", "ui_locales.0", "ui_locales.x", "scope.0", "max_age.x",
		} {
			s.post(endpoint.label+" "+name, endpoint.target, with(endpoint.params, name, "x"))
		}
	}

	// Go takes a random one of two names for the same field, so these are sent alone.
	s.post("the token under its longer name", target, form("RevocationRequest.token", "<nothing>", "token_type_hint", "access_token", "client_id", "web"))
	s.post("the token in another case", target, form("Token", "<nothing>", "token_type_hint", "access_token", "client_id", "web"))
	s.post("the hint under its longer name", target, form("token", "<nothing>", "RevocationRequest.token_type_hint", "access_token", "client_id", "web"))
	refresh := s.getTokens().refresh
	s.post("a token that is not revoked", target+"?ClientAssertionParams=x", form("token", refresh, "client_id", "web"))
	s.post("the token after the error", target, form("token", refresh, "client_id", "web"))
	s.post("both embedded structs", target, form("token", "x", "client_id", "web", "ClientAssertionParams", "x", "RevocationRequest", "x"))
	s.post("an embedded struct and an assertion", target, form("ClientAssertionParams", "x", "client_assertion_type", "urn:ietf:params:oauth:client-assertion-type:jwt-bearer", "client_assertion", "x"))
	s.post("an embedded struct and malformed credentials", target, basicAuth("%zz", "x"), form("token", "x", "RevocationRequest", "x"))
	s.post("an embedded struct and a malformed body", target, body("application/x-www-form-urlencoded", "RevocationRequest=x&a=%zz"))
	s.get("an embedded struct in a GET", target+"?RevocationRequest=x&token=x&client_id=web")
	s.post("an embedded struct alone", target, form("RevocationRequest", "x"))
	s.post("an embedded struct in a multipart body", target, body("multipart/form-data; boundary=x", "--x\r\nContent-Disposition: form-data; name=\"RevocationRequest\"\r\n\r\nx\r\n--x--\r\n"))
}
