package oidc

import (
	"net/url"
	"strings"
	"testing"
	"time"
)

const tokenURL = "/api/oidc/token"

func TestRecordToken(t *testing.T) {
	record(t, "token", func(r *recorder) {
		r.scenario("code flow", recordCodeFlow)
		r.scenario("code errors", recordCodeErrors)
		r.scenario("form decoding", recordTokenForms)
		r.scenario("client authentication", recordClientAuthentication)
		r.scenario("refresh", recordRefresh)
		r.scenario("client credentials", recordClientCredentials)
		r.scenario("other grants", recordOtherGrants)
		r.scenario("assertions", recordAssertions)
	})
}

func parseQuery(t *testing.T, query string) url.Values {
	values, err := url.ParseQuery(query)
	if err != nil {
		t.Fatal(err)
	}
	return values
}

func recordCodeFlow(s *scenario) {
	run := func(changes ...string) {
		s.wait(time.Second)
		tokens := s.getTokens(changes...)
		s.get("userinfo", "/api/oidc/user", bearer(tokens.access))
		if tokens.refresh != "" {
			id := "web"
			for i := 0; i < len(changes); i += 2 {
				if changes[i] == "client_id" {
					id = changes[i+1]
				}
			}
			s.wait(90 * time.Second)
			s.post("refresh", tokenURL, form("grant_type", "refresh_token", "refresh_token", tokens.refresh, "client_id", id))
		}
	}
	run()
	run("scope", "openid")
	run("scope", "offline_access")
	run("scope", "openid profile email offline_access custom")
	run("nonce", "-", "state", "-")
	run("client_id", "server", "redirect_uri", "https://server.test/cb")
	run("client_id", "app", "redirect_uri", "pttapp://cb")
	run("client_id", "no-refresh")
}

func recordCodeErrors(s *scenario) {
	exchange := func(name string, change func(code string) []string, options ...option) string {
		code := s.getCode()
		s.post(name, tokenURL, append(options, form(change(code)...))...)
		return code
	}
	changed := func(changes ...string) func(string) []string {
		return func(code string) []string { return codeParams(code, changes...) }
	}

	used := exchange("valid", changed())
	s.post("used code", tokenURL, form(codeParams(used)...))
	s.post("no code", tokenURL, form(codeParams("", "code", "-")...))
	s.post("empty code", tokenURL, form(codeParams("")...))
	s.post("unknown code", tokenURL, form(codeParams("<nothing>")...))
	exchange("tampered code", func(code string) []string { return codeParams(code[:len(code)-2] + "xx") })
	exchange("no verifier", changed("code_verifier", "-"))
	exchange("empty verifier", changed("code_verifier", ""))
	exchange("wrong verifier", changed("code_verifier", "wrong"))
	exchange("the challenge as the verifier", changed("code_verifier", challenge))
	exchange("no client", changed("client_id", "-"))
	exchange("unknown client", changed("client_id", "nobody"))
	exchange("client of another code", changed("client_id", "app"))
	exchange("client without the grant", changed("client_id", "bare"))
	exchange("no redirect URI", changed("redirect_uri", "-"))
	exchange("other redirect URI", changed("redirect_uri", "https://web.test/other"))
	exchange("client storage fails", changed(), failing("GetClientByClientID", "down & out"))
	exchange("code storage fails", changed(), failing("AuthRequestByCode", "down & out"))
	exchange("token storage fails", changed(), failing("CreateAccessAndRefreshTokens", "down & out"))
	exchange("deleting the request fails", changed(), failing("DeleteAuthRequest", "down & out"))
	exchange("a secret", changed("client_secret", "secret"))

	id := s.get("start without PKCE", authorizeURL(webParams("code_challenge", "-", "code_challenge_method", "-")...)).location(s.t).Query().Get("authRequestID")
	for _, verifier := range []string{"-", "", verifier} {
		code := s.get("code without PKCE", callbackURL(id), login(id)).location(s.t).Query().Get("code")
		s.post("without PKCE, verifier "+verifier, tokenURL, form(codeParams(code, "code_verifier", verifier)...))
	}

	id = s.get("start for the bare client", authorizeURL(webParams("client_id", "bare", "redirect_uri", "https://bare.test/cb")...)).location(s.t).Query().Get("authRequestID")
	bare := s.get("code for the bare client", callbackURL(id), login(id)).location(s.t).Query().Get("code")
	s.post("client without grants", tokenURL, form(codeParams(bare, "client_id", "bare", "redirect_uri", "https://bare.test/cb")...))

	id = s.get("start of an old code", authorizeURL(webParams()...)).location(s.t).Query().Get("authRequestID")
	legacy := encryptOld(s, id)
	s.post("code in the old format", tokenURL, login(id), code(legacy, id), form(codeParams(legacy)...))
}

func recordTokenForms(s *scenario) {
	valid := func() []string { return codeParams(s.getCode()) }

	s.get("GET", tokenURL)
	s.get("GET with a query", tokenURL+"?"+encode(valid()...))
	s.get("GET with a body", tokenURL, form(valid()...))
	s.post("query of a POST", tokenURL+"?"+encode(valid()...))
	s.post("nothing", tokenURL, form())
	s.post("body before query", tokenURL+"?grant_type=refresh_token&client_id=nobody", form(valid()...))
	s.post("no content type", tokenURL, body("", encode(valid()...)))
	s.post("JSON", tokenURL, body("application/json", `{"grant_type":"authorization_code"}`))
	s.post("content type in capitals with a charset", tokenURL, body("Application/X-WWW-Form-URLencoded; charset=UTF-8", encode(valid()...)))
	s.post("content type with a trailing semicolon", tokenURL, body("application/x-www-form-urlencoded;", encode(valid()...)))
	s.post("malformed content type", tokenURL, body("/", encode(valid()...)))
	s.post("text", tokenURL, body("text/plain", encode(valid()...)))
	s.post("malformed content type with a query", tokenURL+"?"+encode(valid()...), body("application/x-www-form-urlencoded; a", "x=y"))
	s.post("malformed escape", tokenURL, body("application/x-www-form-urlencoded", encode(valid()...)+"&x=%z"))
	s.post("malformed escape first", tokenURL, body("application/x-www-form-urlencoded", "grant_type=%zz&"+encode(valid()...)))
	s.post("semicolon", tokenURL, body("application/x-www-form-urlencoded", encode(valid()...)+"&a;b"))
	s.post("malformed query", tokenURL+"?x=%zz", form(valid()...))
	s.post("no grant type", tokenURL, form("client_id", "web"))
	s.post("empty grant type", tokenURL, form("grant_type", "", "client_id", "web"))
	s.post("repeated grant type", tokenURL, form(append(valid(), "grant_type", "other")...))
	s.post("repeated grant type, other first", tokenURL, form(append([]string{"grant_type", "other"}, valid()...)...))
	s.post("repeated code", tokenURL, form(append(valid(), "code", "other")...))
	s.post("repeated empty code", tokenURL, form(append(valid(), "code", "")...))
	s.post("unknown parameters", tokenURL, form(append(valid(), "extra", "1", "resource", "https://x.test", "", "y")...))
	s.post("names in capitals", tokenURL, form("grant_type", "authorization_code", "CODE", s.getCode(), "Client_ID", "web", "Redirect_URI", "https://web.test/cb", "CODE_VERIFIER", verifier))
	s.post("grant type in capitals", tokenURL, form("GRANT_TYPE", "authorization_code"))
	s.post("body over the limit", tokenURL, body("application/x-www-form-urlencoded", encode(append(valid(), "x", "")...)), padding(10<<20))
	s.post("many parameters", tokenURL, body("application/x-www-form-urlencoded", encode(valid()...)+strings.Repeat("&a", 9_990)))
	s.post("too many parameters", tokenURL, body("application/x-www-form-urlencoded", encode(valid()...)+strings.Repeat("&a", 10_000)))

	multipart := func(params ...string) string {
		var parts strings.Builder
		for i := 0; i < len(params); i += 2 {
			parts.WriteString("--b0undary\r\nContent-Disposition: form-data; name=\"" + params[i] + "\"\r\n\r\n" + params[i+1] + "\r\n")
		}
		return parts.String() + "--b0undary--\r\n"
	}
	const contentType = "multipart/form-data; boundary=b0undary"
	s.post("multipart", tokenURL, body(contentType, multipart(valid()...)))
	s.post("multipart with a query", tokenURL+"?client_id=nobody&grant_type=authorization_code", body(contentType, multipart(with(valid(), "grant_type", "-")...)))
	s.post("multipart, quoted boundary", tokenURL, body(`multipart/form-data; boundary="b0undary"`, multipart(valid()...)))
	s.post("multipart without a boundary", tokenURL, body("multipart/form-data", multipart(valid()...)))
	s.post("multipart that is cut", tokenURL, body(contentType, strings.TrimSuffix(multipart(valid()...), "--b0undary--\r\n")))
	s.post("multipart with another boundary", tokenURL, body("multipart/form-data; boundary=x", multipart(valid()...)))
	s.post("empty multipart", tokenURL, body(contentType, ""))
	s.post("multipart/mixed", tokenURL, body("multipart/mixed; boundary=b0undary", multipart(valid()...)))
	s.post("multipart with bare newlines", tokenURL, body(contentType, strings.ReplaceAll(multipart(valid()...), "\r\n", "\n")))
	file := "--b0undary\r\nContent-Disposition: form-data; name=\"code\"; filename=\"x\"\r\nContent-Type: text/plain\r\n\r\nfile\r\n"
	s.post("multipart with a file", tokenURL, body(contentType, file+multipart(valid()...)))
	quoted := "--b0undary\r\nContent-Disposition: form-data; name=\"scope\"\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\na=20b\r\n"
	s.post("multipart with an encoded part", tokenURL, body(contentType, quoted+multipart(valid()...)))
	s.post("multipart revocation", "/api/oidc/revoke", body(contentType, multipart("client_id", "web", "token", "x")))
	s.post("multipart userinfo", "/api/oidc/user", body(contentType, multipart("access_token", "x")))
}

func recordClientAuthentication(s *scenario) {
	exchange := func(name string, option option, changes ...string) {
		s.post(name, tokenURL, option, form(codeParams(s.getCode(), changes...)...))
	}
	exchange("basic", basicAuth("web", ""), "client_id", "-")
	exchange("basic with a secret", basicAuth("web", "secret"), "client_id", "-")
	exchange("basic over the form", basicAuth("web", ""), "client_id", "app")
	exchange("basic of another client", basicAuth("app", ""))
	exchange("basic without a client", basicAuth("", ""))
	exchange("basic and a secret in the form", basicAuth("web", "secret"), "client_secret", "secret")
	exchange("basic with escapes", basicAuth("%77eb", "a%20b+c"), "client_id", "-")
	exchange("malformed escape in the id", basicAuth("%zz", "x"))
	exchange("malformed escape in the secret", basicAuth("web", "%zz"))
	exchange("not base64", header("Authorization", "Basic !!!"))
	exchange("no colon", header("Authorization", "Basic d2Vi"))
	exchange("lower case scheme", header("Authorization", "basic d2ViOg=="))
	exchange("no padding", header("Authorization", "Basic d2ViOg"))
	exchange("two spaces", header("Authorization", "Basic  d2ViOg=="))
	exchange("bearer", header("Authorization", "Bearer x"))
	exchange("colon in the secret", basicAuth("web", "a:b"), "client_id", "-")

	const jwtBearer = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
	none := header("X-Test", "1")
	exchange("assertion", none, "client_assertion_type", jwtBearer, "client_assertion", "x")
	exchange("assertion without a type", none, "client_assertion", "x")
	exchange("assertion of an unknown type", none, "client_assertion_type", "other", "client_assertion", "x")
	exchange("assertion type alone", none, "client_assertion_type", jwtBearer)
	exchange("assertion and a secret", none, "client_assertion_type", jwtBearer, "client_assertion", "x", "client_secret", "secret")
	exchange("assertion and basic", basicAuth("web", ""), "client_assertion_type", jwtBearer, "client_assertion", "x")
	exchange("assertion type and basic", basicAuth("web", ""), "client_assertion_type", jwtBearer)
	exchange("dotted name of the assertion", none, "ClientAssertionParams.client_assertion_type", jwtBearer, "ClientAssertionParams.client_assertion", "x")
	exchange("signed assertion", none, "client_assertion_type", jwtBearer, "client_assertion",
		jwt(clientKey, `{"alg":"EdDSA","kid":"client-key"}`, assertionClaims(s, nil)))
	exchange("signed assertion of another algorithm", none, "client_assertion_type", jwtBearer, "client_assertion",
		jwt(clientKey, `{"alg":"RS256","kid":"client-key"}`, assertionClaims(s, nil)))
	s.post("assertion with a used code", tokenURL, form(codeParams("used", "client_assertion_type", jwtBearer, "client_assertion", "x")...))
}

func assertionClaims(s *scenario, changes []any) string {
	now := time.Now().Unix()
	return claims(s.t, map[string]any{"iss": "web", "sub": "web", "aud": issuer, "iat": now, "exp": now + 600}, changes...)
}

func recordRefresh(s *scenario) {
	refresh := func(name, token string, changes ...string) *response {
		return s.post(name, tokenURL, form(with([]string{"grant_type", "refresh_token", "refresh_token", token, "client_id", "web"}, changes...)...))
	}
	first := s.getTokens("scope", "openid profile offline_access").refresh
	s.wait(time.Hour)
	second := refresh("valid", first).field(s.t, "refresh_token")
	refresh("used token", first)
	third := refresh("fewer scopes", second, "scope", "openid").field(s.t, "refresh_token")
	fourth := refresh("the scopes are not lost", third, "scope", "openid profile offline_access").field(s.t, "refresh_token")
	refresh("more scopes", fourth, "scope", "openid email")
	refresh("empty scope", fourth, "scope", "")
	fourth = s.getTokens().refresh
	refresh("repeated scope", fourth, "scope", "openid openid")
	fourth = s.getTokens().refresh
	refresh("scope in capitals", fourth, "scope", "OPENID")
	refresh("no token", fourth, "refresh_token", "-")
	refresh("empty token", "")
	refresh("unknown token", "<nothing>")
	refresh("no client", fourth, "client_id", "-")
	refresh("unknown client", fourth, "client_id", "nobody")
	refresh("other client", fourth, "client_id", "app")
	refresh("client without the grant", fourth, "client_id", "bare")
	refresh("a secret", fourth, "client_secret", "secret")
	fourth = s.getTokens().refresh
	s.post("client storage fails", tokenURL, failing("GetClientByClientID", "down <&> out"),
		form("grant_type", "refresh_token", "refresh_token", fourth, "client_id", "web"))
	s.post("token storage fails", tokenURL, failing("TokenRequestByRefreshToken", "down"),
		form("grant_type", "refresh_token", "refresh_token", fourth, "client_id", "web"))
	s.post("rotation fails", tokenURL, failing("CreateAccessAndRefreshTokens", "down"),
		form("grant_type", "refresh_token", "refresh_token", fourth, "client_id", "web"))
	s.post("basic", tokenURL, basicAuth("web", ""), form("grant_type", "refresh_token", "refresh_token", fourth))
	s.post("assertion", tokenURL, form("grant_type", "refresh_token", "refresh_token", "x", "client_id", "web",
		"client_assertion_type", "urn:ietf:params:oauth:client-assertion-type:jwt-bearer", "client_assertion", "x"))
	s.post("malformed body", tokenURL, body("application/x-www-form-urlencoded", "grant_type=refresh_token&x=%zz"))
	expired := s.getTokens().refresh
	s.wait(refreshTokenLifetime)
	last := s.getTokens().refresh
	refresh("in the last moment", expired)
	s.wait(refreshTokenLifetime + time.Nanosecond)
	refresh("expired", last)
	refresh("expired and consumed", last)
}

func recordClientCredentials(s *scenario) {
	request := func(name string, params []string, options ...option) string {
		answer := s.post(name, tokenURL, append(options, form(append([]string{"grant_type", "client_credentials"}, params...)...))...)
		token, _ := answer.json(s.t)["access_token"].(string)
		return token
	}
	s.get("userinfo", "/api/oidc/user", bearer(request("in the form", []string{"client_id", "machine", "client_secret", "secret", "scope", "openid a"})))
	s.get("userinfo of an opaque token", "/api/oidc/user", bearer(request("opaque token", []string{"client_id", "server", "client_secret", "secret", "scope", "openid"})))
	request("without a scope", []string{"client_id", "machine", "client_secret", "secret"})
	request("empty scope", []string{"client_id", "machine", "client_secret", "secret", "scope", ""})
	request("offline access", []string{"client_id", "machine", "client_secret", "secret", "scope", "offline_access"})
	request("without a secret", []string{"client_id", "machine"})
	request("without a client", nil)
	request("basic", []string{"scope", "a"}, basicAuth("machine", "secret"))
	request("basic over the form", []string{"client_id", "web", "client_secret", "x"}, basicAuth("machine", "secret"))
	request("basic without a client", []string{"client_id", "machine"}, basicAuth("", ""))
	request("basic without a secret", []string{"client_id", "machine", "client_secret", "secret"}, basicAuth("machine", ""))
	request("malformed basic", []string{"client_id", "machine"}, basicAuth("%zz", ""))
	request("malformed basic secret", []string{"client_id", "machine"}, basicAuth("machine", "%zz"))
	request("client without the grant", []string{"client_id", "web", "client_secret", "secret"})
	request("unknown client", []string{"client_id", "nobody", "client_secret", "secret"})
	request("client storage fails", []string{"client_id", "machine"}, failing("ClientCredentials", "down"))
	request("request fails", []string{"client_id", "machine"}, failing("ClientCredentialsTokenRequest", "down & out"))
	request("token storage fails", []string{"client_id", "machine"}, failing("CreateAccessToken", "down & out"))
	request("assertion", []string{"client_id", "machine", "client_assertion", "x",
		"client_assertion_type", "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"})
	s.post("malformed body", tokenURL, body("application/x-www-form-urlencoded", "grant_type=client_credentials&x=%zz"))
}

func recordOtherGrants(s *scenario) {
	for _, grant := range []string{
		"urn:ietf:params:oauth:grant-type:token-exchange", "urn:ietf:params:oauth:grant-type:device_code",
		"implicit", "password", "<unknown>", "AUTHORIZATION_CODE", " authorization_code",
	} {
		s.post(grant, tokenURL, form("grant_type", grant, "client_id", "web"))
	}
}

func recordAssertions(s *scenario) {
	const grant = "urn:ietf:params:oauth:grant-type:jwt-bearer"
	send := func(name, assertion string) {
		s.post(name, tokenURL, form("grant_type", grant, "assertion", assertion, "scope", "openid"))
	}
	valid := `{"alg":"EdDSA","kid":"client-key"}`
	signed := func(header string, changes ...any) string { return jwt(clientKey, header, assertionClaims(s, changes)) }
	s.post("no assertion", tokenURL, form("grant_type", grant))
	s.post("malformed body", tokenURL, body("application/x-www-form-urlencoded", "grant_type="+url.QueryEscape(grant)+"&x=%zz"))
	send("empty", "")
	send("one segment", "x")
	send("two segments", "a.b")
	send("four segments", "a.b.c.d")
	send("payload is not base64", "a.b!.c")
	send("payload with padding", "a."+segment(`{"a":1}`)+"==.c")
	send("payload with a line break", segment(valid)+"."+segment("{}")[:1]+"\r\n"+segment("{}")[1:]+".c")

	for _, payload := range []string{
		"", " ", "x", "nul", "null", "[]", "1", `"text"`, "{", "{}", "{} x", `{"iss":"a",}`, `{"iss":1}`, `{"iss":{}}`, `{"iss":null}`, `{"sub":["a"]}`,
		`{"aud":1}`, `{"aud":[1]}`, `{"aud":{}}`, `{"aud":null}`, `{"aud":[]}`, `{"aud":["https://op.test",1]}`, `{"iat":"1"}`, `{"exp":"1"}`, `{"exp":"2020-01-01T00:00:00Z"}`, `{"exp":[]}`, `{"exp":true}`,
		`{"iss":"a","iss":"b"}`, `{"ISS":"a","aud":"https://op.test"}`, `{"exp":1e400}`, `{"exp":-1}`, `{"aud":"https://op.test","exp":99999999999999999999}`,
		`{"aud":"https://op.test","exp":1e30,"iat":1}`, `{"aud":"https://op.test","exp":-1e30}`, `{"aud":"https://op.test","exp":946684800.9}`,
		`{"iss":"\ud800"}`, "{\"iss\":\"\x01\"}", `{"iss":"\x"}`, `{"a":` + strings.Repeat("[", 50) + strings.Repeat("]", 50) + "}",
	} {
		send("payload "+payload, segment(valid)+"."+segment(payload)+".c")
	}
	send("payload nested too deep", segment(valid)+"."+segment(strings.Repeat("[", 10_001))+".c")
	send("payload nested below the limit", segment(valid)+"."+segment(`{"a":`+strings.Repeat("[", 9_999)+strings.Repeat("]", 9_999)+"}")+".c")

	// The scenario starts at a fraction of a second, but these depend on the exact time.
	s.wait(time.Until(time.Now().Truncate(time.Second).Add(time.Second)))
	send("valid", signed(valid))
	send("audience in a list", signed(valid, "aud", []string{"a", issuer}))
	send("other audience", signed(valid, "aud", "https://other.test"))
	send("audience with a slash", signed(valid, "aud", issuer+"/"))
	send("no audience", signed(valid, "aud", nil))
	now := time.Now().Unix()
	for _, offset := range []int64{-7200, -1, 0, 1, 2, 3} {
		send("expires at "+time.Duration(offset*1e9).String(), signed(valid, "exp", now+offset))
		send("issued at "+time.Duration(offset*1e9).String(), signed(valid, "iat", now+offset))
	}
	for _, offset := range []int64{-3598, -3599, -3600, -3601, -3602, -86400 * 400, 86400} {
		send("issued at "+time.Duration(offset*1e9).String(), signed(valid, "iat", now+offset))
	}
	s.wait(400 * time.Millisecond)
	send("issued a moment ago", signed(valid))
	s.wait(200 * time.Millisecond)
	send("expires at a fraction", signed(valid, "exp", now+1))
	send("issued later than a fraction", signed(valid, "iat", now+2))
	send("issued an hour before a fraction", signed(valid, "iat", now-3600))
	send("no expiration", signed(valid, "exp", nil))
	send("no issue time", signed(valid, "iat", nil))
	send("zero issue time", signed(valid, "iat", 0))
	send("fractional issue time", signed(valid, "iat", float64(now)+0.5))
	send("issued in the year 10000", signed(valid, "iat", 253402300800))
	send("issued before the year 1", signed(valid, "iat", -62135596801))
	send("other subject", signed(valid, "sub", "app"))
	send("no subject", signed(valid, "sub", nil))
	send("no issuer", signed(valid, "iss", nil))
	send("neither issuer nor subject", signed(valid, "iss", nil, "sub", nil))
	send("unknown issuer", signed(valid, "iss", "nobody", "sub", "nobody"))

	for _, header := range []string{
		`{"alg":"RS256","kid":"client-key"}`, `{"alg":"ES256","kid":"client-key"}`, `{"alg":"PS256","kid":"client-key"}`, `{"alg":"HS256","kid":"client-key"}`,
		`{"alg":"none"}`, `{"alg":"NONE"}`, `{"alg":"rs256"}`, `{"alg":""}`, `{}`, ``, `x`, `null`, `[]`, `"RS256"`, `{"alg":1}`, `{"alg":null}`, `{"alg":["RS256"]}`,
		`{"alg":"RS256"}`, `{"alg":"RS256","kid":""}`, `{"alg":"RS256","kid":"other"}`, `{"alg":"RS256","kid":1}`, `{"alg":"RS256","kid":null}`,
		`{"alg":"RS256","alg":"RS256"}`, `{"alg":"none","a":1,"a":2}`, `{"alg":"none","a":{"b":1,"b":2}}`, `{"alg":"none","alg":"RS256"}`, `{"alg":"RS256","alg":"none"}`,
		`{"alg":"RS256","kid":"client-key","a":1,"a":2}`, `{"alg":"RS256","kid":"client-key","a":{"b":1,"b":2}}`, `{"alg":"RS256","kid":"client-key","a":"\":"}`, `{"alg":"RS256","Alg":"none"}`, `{"ALG":"RS256"}`, `{"alg":"RS256","kid":"client-key","crit":["exp"]}`,
		`{"alg":"RS256","kid":"client-key","crit":["b64"],"b64":true}`, `{"alg":"RS256","kid":"client-key","crit":["b64"],"b64":false}`,
		`{"alg":"RS256","kid":"client-key","b64":false}`, `{"alg":"RS256","kid":"client-key","b64":"x"}`,
		`{"alg":"RS256","kid":"client-key","crit":[]}`, `{"alg":"RS256","kid":"client-key","crit":"b64"}`, `{"alg":"RS256","kid":"client-key","crit":null}`, `{"alg":"RS256","kid":"client-key","crit":[1]}`,
		`{"alg":"RS256","kid":"client-key","typ":1}`, `{"alg":"RS256","kid":"client-key","nonce":1}`, `{"alg":"RS256","kid":"client-key","nonce":"x"}`,
		`{"alg":"RS256","kid":"client-key","jwk":1}`, `{"alg":"RS256","kid":"client-key","jwk":{}}`, `{"alg":"RS256","kid":"client-key","jwk":null}`,
		`{"alg":"RS256","kid":"client-key","jwk":{"kty":"oct","k":"AAAA"}}`,
		`{"alg":"RS256","kid":"client-key","jwk":{"kty":"OKP","crv":"Ed25519","x":"` + segment(string(clientKey[32:])) + `"}}`,
		`{"alg":"RS256","kid":"client-key","x5c":1}`, `{"alg":"RS256","kid":"client-key","x5c":["AAAA"]}`, `{"alg":"RS256","kid":"client-key","x5c":[]}`,
		`{"alg":"RS256","kid":"client-key","other":{"a":[1,{"b":null}]}}`, `{"alg":"RS256","kid":"client-key"} x`, ` {"alg":"RS256","kid":"client-key"} `,
		`{"alg":"RS256","kid":"\ud800"}`, "{\"alg\":\"RS256\",\"kid\":\"<中>\"}",
	} {
		send("header "+header, signed(header))
	}
	token := signed(`{"alg":"RS256","kid":"client-key"}`)
	send("signature is not base64", token[:strings.LastIndex(token, ".")]+".!")
	send("no signature", token[:strings.LastIndex(token, ".")]+".")
	send("header is not base64", "!"+token[strings.Index(token, "."):])
	send("padded signature", token+"==")
	s.post("key storage fails", tokenURL, failing("GetKeyByIDAndClientID", "down <&> out"),
		form("grant_type", grant, "assertion", token))
	s.post("assertion in the query", tokenURL+"?"+encode("grant_type", grant, "assertion", token))
}
