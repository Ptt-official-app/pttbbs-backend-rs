package oidc

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/zitadel/oidc/v3/pkg/crypto"
)

func TestRecordSession(t *testing.T) {
	record(t, "session", func(r *recorder) {
		r.scenario("userinfo", recordUserinfo)
		r.scenario("opaque tokens", recordOpaqueTokens)
		r.scenario("revoke", recordRevoke)
		r.scenario("field names", recordFieldNames)
		r.scenario("end session", recordEndSession)
		logout := defaultConfig
		logout.LogoutURL = "https://web.test/bye?b=1&a=2"
		r.scenarioWith("end session with a query in the default URL", logout, func(s *scenario) {
			s.get("no parameters", "/api/oidc/end_session")
			s.get("state", "/api/oidc/end_session?state=x")
		})
	})
}

func recordUserinfo(s *scenario) {
	const target = "/api/oidc/user"
	token := s.getTokens("scope", "openid email profile").access
	s.get("header", target, bearer(token))
	s.post("header of a POST", target, bearer(token))
	s.get("query", target+"?access_token="+token)
	s.post("body", target, form("access_token", token))
	s.get("body of a GET", target, form("access_token", token))
	s.get("the header wins", target+"?access_token="+token, bearer("x"))
	s.get("header in capitals", target, header("AUTHORIZATION", "BEARER "+token))
	s.get("other scheme", target, header("Authorization", "Basic "+token))
	s.get("other scheme and a query", target+"?access_token="+token, header("Authorization", "Basic x"))
	s.get("scheme alone", target, header("Authorization", "Bearer"))
	s.get("scheme and a space", target, header("Authorization", "Bearer "))
	s.get("two spaces", target, header("Authorization", "Bearer  "+token))
	s.get("two headers", target, bearer(token), bearer("x"))
	s.get("empty header first", target, header("Authorization", ""), bearer(token))
	s.get("nothing", target)
	s.get("empty query", target+"?access_token=")
	s.get("repeated query", target+"?access_token="+token+"&access_token=x")
	s.get("malformed query", target+"?access_token="+token+"&x=%zz")
	s.get("name in capitals", target+"?ACCESS_TOKEN="+token)
	s.get("origin", target, bearer(token), header("Origin", "https://web.test"))
	s.get("storage fails", target, bearer(token), failing("SetUserinfoFromToken", "down"))
	s.get("only openid", target, bearer(s.getTokens("scope", "openid").access))
	s.get("no scope that is known", target, bearer(s.getTokens("scope", "custom").access))

	parts := strings.Split(token, ".")
	s.get("one segment", target, bearer("x"))
	s.get("three segments", target, bearer("a.b.c"))
	s.get("empty segments", target, bearer(".."))
	s.get("changed payload", target, bearer(parts[0]+"."+parts[1][:len(parts[1])-1]+"."+parts[2]))
	s.get("no signature", target, bearer(parts[0]+"."+parts[1]+"."))
	s.get("alg none", target, bearer(segment(`{"alg":"none"}`)+"."+parts[1]+"."))
	valid := map[string]any{"iss": issuer, "sub": user, "jti": "access-1", "exp": time.Now().Unix() + 100}
	signed := func(name, header string, changes ...any) {
		s.get(name, target, bearer(jwt(signingKey, header, claims(s.t, valid, changes...))))
	}
	const jwtHeader = `{"alg":"EdDSA","kid":"key_id","typ":"JWT"}`
	signed("minimal token", jwtHeader)
	for _, header := range []string{
		`{"alg":"EdDSA"}`, `{"alg":"EdDSA","kid":""}`, `{"alg":"EdDSA","kid":"other"}`, `{"alg":"HS256","kid":"key_id"}`, `{"alg":"RS256","kid":"key_id"}`,
		`{"alg":"none","kid":"key_id"}`, `{"alg":"eddsa","kid":"key_id"}`, `{"kid":"key_id"}`, `{"alg":"EdDSA","kid":"key_id","crit":["exp"]}`,
		`{"alg":"EdDSA","kid":"key_id","crit":["b64"],"b64":true}`, `{"alg":"EdDSA","kid":"key_id","crit":["b64"],"b64":false}`,
		`{"alg":"EdDSA","kid":"key_id","b64":false}`, `{"alg":"EdDSA","kid":"key_id","b64":"x"}`, `{"alg":"EdDSA","alg":"EdDSA","kid":"key_id"}`, `{"alg":"EdDSA","kid":"key_id","jwk":{}}`,
		`{"alg":"EdDSA","kid":"key_id","jwk":null}`, `{"alg":"EdDSA","kid":"key_id","x5c":["AAAA"]}`, `{"alg":"EdDSA","kid":"key_id","typ":1}`, `{"alg":"EdDSA","kid":"key_id","other":[{}]}`,
		`{"alg":"EdDSA","kid":"key_id","nonce":1}`, `{"alg":"EdDSA","kid":"key_id","epk":{}}`, `{"alg":"EdDSA","kid":"key_id","crit":null}`, `{"alg":"EdDSA","kid":null}`,
		`{"alg":"EdDSA","kid":"key_id","crit":[]}`, `{"alg":"EdDSA","kid":"key_id","x5c":[]}`,
	} {
		signed("header "+header, header)
	}
	for _, members := range []string{
		`"a":1,"a":2`, `"a":1,"\u0061":2`, `"a":1,"A":2`, `"a":{"b":1,"b":2}`, `"a":{"b":{"c":1,"c":2}}`, `"a":[{"b":1},{"b":2}]`, `"a":[{"b":1,"b":2}]`,
		`"a":{"a":{"a":1}}`, `"a":"\":\"","b":":"`, `"a\\":1,"b":"\\"`, `"a\"":1,"a\"":2`, `"kid":"key_id"`,
	} {
		signed("header with "+members, `{"alg":"EdDSA","kid":"key_id",`+members+"}")
	}
	for _, members := range []string{
		`"iss":"https://ab.test","iss":"https://op.test"`, `"iss":"https://op.test","iss":"https://ab.test"`, `"iss":"https://op.test","ISS":"https://ab.test"`,
		`"iss":"https://op.test","sub":"other","sub":"SYSOP"`, `"iss":"https://op.test","jti":"access-1","jti":"access-2"`, `"iss":"https://op.test","exp":1`,
	} {
		s.get("claims with "+members, target, bearer(jwt(signingKey, jwtHeader, fmt.Sprintf(`{"sub":"SYSOP","jti":"access-1","exp":%d,%s}`, time.Now().Unix()+100, members))))
	}
	s.get("signed with another key", target, bearer(jwt(clientKey, jwtHeader, claims(s.t, valid))))
	signed("other issuer", jwtHeader, "iss", "https://other.test")
	signed("other issuer of the same length", jwtHeader, "iss", "https://ab.test")
	signed("no issuer", jwtHeader, "iss", nil)
	signed("issuer with a slash", jwtHeader, "iss", issuer+"/")
	signed("no expiration", jwtHeader, "exp", nil)
	signed("no token id", jwtHeader, "jti", nil)
	signed("unknown token id", jwtHeader, "jti", "<nothing>")
	signed("no subject", jwtHeader, "sub", nil)
	signed("other subject", jwtHeader, "sub", "other")
	signed("id of a refresh token", jwtHeader, "jti", "refresh-1")
	signed("not valid yet", jwtHeader, "nbf", time.Now().Unix()+50)
	signed("issued in the future", jwtHeader, "iat", time.Now().Unix()+50)
	signed("expiration as a text", jwtHeader, "exp", "2100-01-01T00:00:00Z")
	signed("fractional expiration", jwtHeader, "exp", float64(time.Now().Unix())+0.5)
	signed("huge expiration", jwtHeader, "exp", 1e30)
	signed("scope as a list", jwtHeader, "scope", []string{"a"})
	signed("scope as a text", jwtHeader, "scope", "a b")
	signed("actor", jwtHeader, "act", map[string]any{"sub": "a", "act": map[string]any{"sub": "b"}})
	signed("actor of another type", jwtHeader, "act", "a")
	signed("nested claim", jwtHeader, "custom", map[string]any{"a": []any{1, nil}})
	signed("amr as a text", jwtHeader, "amr", "a")
	signed("audience as a text", jwtHeader, "aud", "a")
	signed("audience as a number", jwtHeader, "aud", 1)
	signed("expires now", jwtHeader, "exp", time.Now().Unix())
	signed("expires in a second", jwtHeader, "exp", time.Now().Unix()+1)
	s.wait(999 * time.Millisecond)
	signed("expires in a millisecond", jwtHeader, "exp", time.Now().Unix()+1)

	s.wait(accessTokenLifetime - 1000*time.Millisecond)
	s.get("in the last moment", target, bearer(token))
	s.wait(time.Millisecond)
	s.get("expired", target, bearer(token))
}

func recordOpaqueTokens(s *scenario) {
	const target = "/api/oidc/user"
	opaque := s.getTokens("client_id", "server", "redirect_uri", "https://server.test/cb").access
	s.get("valid", target, bearer(opaque))
	parts := strings.Split(opaque, ".")
	for i := range parts {
		changed := append([]string{}, parts...)
		if parts[i] == "" {
			changed[i] = "AAAA"
		} else {
			flipped := []byte(parts[i])
			if flipped[4] == 'A' {
				flipped[4] = 'B'
			} else {
				flipped[4] = 'A'
			}
			changed[i] = string(flipped)
		}
		s.get("changed segment "+string(rune('0'+i)), target, bearer(strings.Join(changed, ".")))
		changed[i] = ""
		s.get("empty segment "+string(rune('0'+i)), target, bearer(strings.Join(changed, ".")))
	}
	s.get("four segments", target, bearer(strings.Join(parts[:4], ".")))
	s.get("six segments", target, bearer(opaque+".x"))
	s.get("padded", target, bearer(opaque+"=="))

	encrypt := func(text string) string { return encryptOld(s, text) }
	old := encrypt("access-1:SYSOP")
	s.get("old format", target, bearer(old))
	s.get("old format, unknown id", target, bearer(encrypt("other:SYSOP")))
	s.get("old format, no colon", target, bearer(encrypt("access-1")))
	s.get("old format, two colons", target, bearer(encrypt("access-1:SYSOP:x")))
	s.get("old format, empty", target, bearer(encrypt("")))
	s.get("old format, changed", target, bearer(old[:len(old)-1]+"A"))
	s.get("old format, only the start", target, bearer(old[:22]))
	s.get("old format, too short", target, bearer(old[:20]))
	s.get("old format, padded", target, bearer(old+"="))
	s.get("code instead of a token", target, bearer(s.getCode()))
	s.post("revoke", "/api/oidc/revoke", form("token", opaque, "client_id", "server"))
	s.get("after the revocation", target, bearer(opaque))
}

func recordRevoke(s *scenario) {
	const target = "/api/oidc/revoke"
	revoke := func(name, token string, changes ...string) {
		s.post(name, target, form(with([]string{"token", token, "client_id", "web"}, changes...)...))
	}
	first := s.getTokens()
	revoke("access token of another client", first.access, "client_id", "app")
	revoke("refresh token of another client", first.refresh, "client_id", "app")
	revoke("access token", first.access)
	s.get("userinfo", "/api/oidc/user", bearer(first.access))
	revoke("access token again", first.access)
	revoke("refresh token", first.refresh)
	revoke("refresh token again", first.refresh)

	second := s.getTokens()
	revoke("refresh token first", second.refresh)
	s.get("userinfo after the refresh token", "/api/oidc/user", bearer(second.access))

	for _, hint := range []string{"access_token", "refresh_token", "other", ""} {
		tokens := s.getTokens()
		revoke("access token, hint "+hint, tokens.access, "token_type_hint", hint)
		revoke("refresh token, hint "+hint, tokens.refresh, "token_type_hint", hint)
	}
	third := s.getTokens()
	revoke("ID token", third.id)
	revoke("unknown token", "<nothing>")
	revoke("empty token", "")
	revoke("no token", "", "token", "-")
	revoke("no client", third.access, "client_id", "-")
	revoke("empty client", third.access, "client_id", "")
	revoke("unknown client", third.access, "client_id", "nobody")
	revoke("dotted name", "", "token", "-", "RevocationRequest.token", third.access)
	revoke("a secret", s.getTokens().access, "client_secret", "secret")
	revoke("a secret of an unknown client", third.access, "client_id", "nobody", "client_secret", "secret")
	revoke("empty secret", third.access, "client_secret", "")
	s.post("repeated token", target, form("token", third.access, "client_id", "web", "token", third.refresh))

	s.post("basic", target, basicAuth("web", "secret"), form("token", s.getTokens().access))
	s.post("basic over the form", target, basicAuth("web", "secret"), form("token", s.getTokens().access, "client_id", "app"))
	s.post("basic of an unknown client", target, basicAuth("nobody", "x"), form("token", third.access))
	s.post("basic without a client", target, basicAuth("", ""), form("token", third.access, "client_id", "web"))
	s.post("malformed basic", target, basicAuth("%zz", "x"), form("token", third.access))
	s.post("malformed basic secret", target, basicAuth("web", "%zz"), form("token", third.access))

	s.get("GET", target+"?"+encode("token", s.getTokens().access, "client_id", "web"))
	s.post("query of a POST", target+"?"+encode("token", s.getTokens().access, "client_id", "web"))
	s.get("nothing", target)
	s.post("malformed body", target, body("application/x-www-form-urlencoded", "token=%zz"))
	s.post("malformed content type", target, body("a/", "token=x"))
	s.post("JSON", target, body("application/json", `{"token":"x"}`))

	const jwtBearer = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
	revoke("assertion", third.access, "client_assertion_type", jwtBearer, "client_assertion", "x")
	revoke("assertion of an unknown type", s.getTokens().access, "client_assertion_type", "other", "client_assertion", "x")
	revoke("assertion without a type", s.getTokens().access, "client_assertion", "x")
	revoke("assertion type alone", s.getTokens().access, "client_assertion_type", jwtBearer)
	revoke("dotted assertion", third.access, "ClientAssertionParams.client_assertion_type", jwtBearer, "ClientAssertionParams.client_assertion", "x")
	revoke("signed assertion", third.access, "client_assertion_type", jwtBearer, "client_assertion",
		jwt(clientKey, `{"alg":"RS256","kid":"client-key"}`, assertionClaims(s, nil)))
	revoke("expired assertion", third.access, "client_assertion_type", jwtBearer, "client_assertion",
		jwt(clientKey, `{"alg":"RS256","kid":"client-key"}`, assertionClaims(s, []any{"exp", 1})))

	foreign := s.getTokens()
	for _, hint := range []string{"access_token", ""} {
		for _, issuer := range []string{"https://ab.test", "https://op.test"} {
			claims := fmt.Sprintf(`{"iss":%q,"sub":"SYSOP","jti":"access-9","exp":%d}`, issuer, time.Now().Unix()+100)
			revoke("issuer "+issuer+", hint "+hint, jwt(signingKey, `{"alg":"EdDSA","kid":"key_id"}`, claims), "token_type_hint", hint)
		}
	}
	s.get("userinfo with the issuer of the OP", "/api/oidc/user", bearer(foreign.access))

	fourth := s.getTokens()
	send := func(name, token, method string) {
		s.post(name, target, failing(method, "down <&> out"), form("token", token, "client_id", "web", "client_secret", "x"))
	}
	send("client storage fails", fourth.access, "GetClientByClientID")
	send("secret storage fails", fourth.access, "AuthorizeClientIDSecret")
	send("refresh token storage fails", fourth.refresh, "GetRefreshTokenInfo")
	send("revocation fails", fourth.access, "RevokeToken")
	s.post("storage fails for basic", target, basicAuth("web", "x"), failing("AuthorizeClientIDSecret", "down"), form("token", fourth.access))
	revoke("old format", encryptOld(s, "access-1:SYSOP"))
	s.wait(accessTokenLifetime)
	revoke("expired access token", fourth.access)
	revoke("expired access token, hint", fourth.access, "token_type_hint", "access_token")
}

func encryptOld(s *scenario, text string) string {
	encrypted, err := crypto.EncryptAES(text, string(cryptoKey[:]))
	if err != nil {
		s.t.Fatal(err)
	}
	return encrypted
}

func recordEndSession(s *scenario) {
	const target = "/api/oidc/end_session"
	end := func(name string, params ...string) { s.get(name, target+"?"+encode(params...)) }
	tokens := s.getTokens()

	s.get("no parameters", target)
	s.post("nothing in a POST", target)
	end("only a state", "state", "a b&c")
	end("client", "client_id", "web")
	end("client and state", "client_id", "web", "state", "x")
	end("unknown client", "client_id", "nobody")
	end("empty client", "client_id", "")
	end("redirect", "client_id", "web", "post_logout_redirect_uri", "https://web.test/bye")
	end("redirect with a state", "client_id", "web", "post_logout_redirect_uri", "https://web.test/bye", "state", "a b&c=中")
	end("redirect with a query and a state", "client_id", "web", "post_logout_redirect_uri", "https://web.test/bye?from=op", "state", "x")
	end("relative redirect", "client_id", "web", "post_logout_redirect_uri", "relative/bye")
	end("relative redirect with a state", "client_id", "web", "post_logout_redirect_uri", "relative/bye", "state", "x")
	end("redirect without a client", "post_logout_redirect_uri", "https://web.test/bye")
	end("unregistered redirect without a client", "post_logout_redirect_uri", "https://evil.test/", "state", "x")
	end("unregistered redirect", "client_id", "web", "post_logout_redirect_uri", "https://evil.test/")
	end("unregistered redirect with a state", "client_id", "web", "post_logout_redirect_uri", "https://web.test/bye/", "state", "x")
	end("empty redirect", "client_id", "web", "post_logout_redirect_uri", "")
	end("client without redirects", "client_id", "bare", "post_logout_redirect_uri", "https://web.test/bye")
	end("ID token of the OP", "id_token_hint", tokens.id)
	end("ID token and the client", "id_token_hint", tokens.id, "client_id", "web", "post_logout_redirect_uri", "https://web.test/bye")
	end("access token as the hint", "id_token_hint", tokens.access)
	end("malformed hint", "id_token_hint", "x")
	end("malformed hint and an unknown client", "id_token_hint", "x", "client_id", "nobody", "state", "s")
	end("empty hint", "id_token_hint", "", "client_id", "web")
	end("logout hint and locales", "client_id", "web", "logout_hint", "x", "ui_locales", "en zh")
	end("malformed locales", "client_id", "web", "ui_locales", "not_a_locale!")
	end("unknown parameters", "client_id", "web", "a.b", "x", "", "y")
	end("repeated client", "client_id", "nobody", "client_id", "web")
	s.post("POST", target, form("client_id", "web", "post_logout_redirect_uri", "https://web.test/bye", "state", "x"))
	s.post("POST over the query", target+"?client_id=nobody&state=query", form("client_id", "web", "state", "body"))
	s.post("query of a POST with JSON", target+"?client_id=web", body("application/json", "{}"))
	s.get("malformed query", target+"?a=%zz")
	s.get("semicolon", target+"?a;b")
	s.post("malformed content type", target, body("a/", "a=b"))
	s.post("multipart", target, body("multipart/form-data; boundary=x", "--x\r\nContent-Disposition: form-data; name=\"client_id\"\r\n\r\nweb\r\n--x--\r\n"))
	for _, id := range []string{"mixed-web", "mixed-agent", "mixed-native"} {
		for _, uri := range []string{"https://mixed.test/bye", "http://localhost/bye", "http://localhost:1234/bye", "https://127.0.0.1/bye", "https://mixed.test:1234/bye"} {
			end(id+" "+uri, "client_id", id, "post_logout_redirect_uri", uri)
		}
	}
	s.get("client storage fails", target+"?client_id=web", failing("GetClientByClientID", "down & out"))
	s.get("termination fails", target+"?client_id=web", failing("TerminateSession", "down & out"))
	s.get("the tokens still work", "/api/oidc/user", bearer(tokens.access))
}
