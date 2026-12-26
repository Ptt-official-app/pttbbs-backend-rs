package oidc

import (
	"testing"
	"time"
)

func TestRecordAuthorize(t *testing.T) {
	record(t, "authorize", func(r *recorder) {
		r.scenario("parameters", recordParameters)
		r.scenario("redirect URIs", recordRedirectURIs)
		r.scenario("login results", recordLoginResults)
		r.scenario("implicit flow", recordImplicitFlow)
		r.scenario("request object", recordRequestObject)
		r.scenario("odd redirect URIs", recordOddRedirects)
	})
}

func recordParameters(s *scenario) {
	s.get("valid", authorizeURL(webParams()...))
	s.post("valid in a body", "/api/oidc/auth", form(webParams()...))
	s.post("the body wins over the query", authorizeURL("state", "query", "scope", "email"), form(webParams()...))
	s.get("no parameters", "/api/oidc/auth")
	s.get("body of a GET", "/api/oidc/auth", form(webParams()...))
	s.post("JSON body", "/api/oidc/auth", body("application/json", `{"client_id":"web"}`))
	s.post("JSON body with a query", authorizeURL(webParams()...), body("application/json", `{}`))
	s.post("no content type", authorizeURL(webParams()...), body("", "state=body"))
	s.post("malformed content type", authorizeURL(webParams()...), body("text/", "state=body"))
	s.post("malformed parameter of the content type", authorizeURL(webParams()...), body("application/x-www-form-urlencoded; a", "state=body"))
	s.get("malformed escape", authorizeURL(webParams()...)+"&x=%zz")
	s.get("semicolon", authorizeURL(webParams()...)+"&x;y")
	s.get("without a client", authorizeURL(webParams("client_id", "-")...))
	s.get("without a redirect URI", authorizeURL(webParams("redirect_uri", "-")...))
	s.get("without both", authorizeURL("scope", "openid"))
	s.get("unknown client", authorizeURL(webParams("client_id", "<nobody>")...))
	s.get("client storage fails", authorizeURL(webParams()...), failing("GetClientByClientID", "down & out"))
	s.get("saving fails", authorizeURL(webParams()...), failing("CreateAuthRequest", "down & out"))
	s.get("saving fails without a state", authorizeURL(webParams("state", "-")...), failing("CreateAuthRequest", "down"))
	s.get("the last of repeated parameters wins", authorizeURL(append(webParams(), "client_id", "app", "state", "last")...))
	s.get("the last of repeated clients is unknown", authorizeURL(append(webParams(), "client_id", "nobody")...))
	s.get("names in another case", authorizeURL("Client_ID", "web", "REDIRECT_URI", "https://web.test/cb", "Response_Type", "code", "Scope", "openid", "STATE", "s"))
	s.get("the same name twice", authorizeURL(append(webParams(), "state", "last")...))
	s.get("dotted name", authorizeURL(webParams("state.x", "dotted")...))
	s.get("indexed name", authorizeURL(webParams("scope.0", "email")...))
	s.get("unknown parameter", authorizeURL(webParams("unknown", "x", "", "empty name")...))

	for _, scope := range []string{
		"-", "", " ", "openid", "email", "profile openid", "openid  email", "openid openid", " openid", "openid ",
		"openid\toffline_access", "openid+email", "offline_access", "nothing", "OPENID",
	} {
		s.get("scope "+scope, authorizeURL(webParams("scope", scope)...))
	}
	s.get("repeated scope", authorizeURL(append(webParams(), "scope", "email")...))
	for _, responseType := range []string{"-", "", "token", "id_token", "id_token token", "token id_token", "code id_token", "code ", "CODE"} {
		s.get("response type "+responseType, authorizeURL(webParams("response_type", responseType)...))
	}
	for _, responseType := range []string{"id_token", "id_token token", ""} {
		s.get("response type of another client "+responseType, authorizeURL(webParams("client_id", "bare", "redirect_uri", "https://bare.test/cb", "response_type", responseType)...))
	}
	for _, mode := range []string{"", "query", "fragment", "form_post", "web_message", "QUERY"} {
		s.get("response mode "+mode, authorizeURL(webParams("response_mode", mode)...))
		s.get("error in response mode "+mode, authorizeURL(webParams("response_mode", mode, "scope", "-")...))
		s.get("implicit error in response mode "+mode, authorizeURL(webParams("response_mode", mode, "response_type", "id_token", "scope", "-")...))
	}
	for _, prompt := range []string{
		"", " ", "none", "login", "consent", "select_account", "create", "unknown", "NONE", "none login", "login none",
		"login consent", "none ", " none", "none none",
	} {
		s.get("prompt "+prompt, authorizeURL(webParams("prompt", prompt)...))
	}
	s.get("prompt login with a max age", authorizeURL(webParams("prompt", "login", "max_age", "60")...))
	for _, maxAge := range []string{"", "0", "60", "-", "-1", "+1", "1.5", "abc", " 1", "0x10", "1_000", "18446744073709551615", "18446744073709551616"} {
		s.get("max age "+maxAge, "/api/oidc/auth?"+encode(webParams()...)+"&"+encode("max_age", maxAge))
	}
	for _, method := range []string{"-", "", "plain", "S256", "s256", "S512"} {
		s.get("challenge method "+method, authorizeURL(webParams("code_challenge_method", method)...))
		s.get("no challenge, method "+method, authorizeURL(webParams("code_challenge", "-", "code_challenge_method", method)...))
	}
	for _, display := range []string{"", "page", "popup", "touch", "wap", "PAGE", "unknown"} {
		s.get("display "+display, authorizeURL(webParams("display", display)...))
	}
	for _, locales := range []string{"", " ", "en", "en de-CH", "not_a_language!", "en  zh", "zh-Hant-TW en-toolongsubtag", "und"} {
		s.get("ui_locales "+locales, authorizeURL(webParams("ui_locales", locales)...))
	}
	s.get("acr values", authorizeURL(webParams("acr_values", "a b", "login_hint", "someone <x>")...))
	s.get("empty acr values", authorizeURL(webParams("acr_values", "")...))
	s.get("state that needs escapes", authorizeURL(webParams("scope", "-", "state", "a b+c%&=/?#<>\"'中\n")...))
	s.get("large state", authorizeURL(webParams("scope", "-", "state", string(make4096()))...))
}

func make4096() []byte {
	text := make([]byte, 4096)
	for i := range text {
		text[i] = 'a' + byte(i%26)
	}
	return text
}

func recordRedirectURIs(s *scenario) {
	for _, uri := range []string{
		"", "https://web.test/cb", "https://web.test/cb/", "https://web.test/CB", "https://web.test/cb?x=1", "https://web.test/cb#x",
		"HTTPS://web.test/cb", "https://web.test:443/cb", "http://web.test/cb", "https://evil.test/cb", "web.test/cb",
		"https://web.test@evil.test/cb", "javascript:alert(1)", "https://web.test/cb\n", " https://web.test/cb",
	} {
		s.get("web "+uri, authorizeURL(webParams("redirect_uri", uri)...))
	}
	for _, uri := range []string{
		"pttapp://cb", "pttapp://cb/", "pttapp://other", "PTTAPP://cb", "https://app.test/cb", "http://app.test/cb", "https://app.test/other",
		"http://localhost/cb", "http://localhost:1234/cb", "https://localhost:1234/cb", "http://localhost:1234/cb?x=1", "http://localhost:1234/other",
		"http://LOCALHOST:1234/cb", "http://localhost.evil.test/cb", "http://localhost:/cb", "http://localhost:abc/cb",
		"http://user@localhost:1234/cb", "http://localhost:1234/cb#x", "http://localhost:1234/%63b", "http://localhost:1234//cb",
		"http://127.0.0.1/cb?a=1", "http://127.0.0.1:99/cb?a=1", "http://127.0.0.1:99/cb", "http://127.0.0.1:99/cb?a=2", "http://127.1.2.3/cb?a=1",
		"http://127.1/cb?a=1", "http://127.0.0.01/cb?a=1", "http://[::1]/cb", "http://[::1]:5/cb?a=1", "http://[0:0:0:0:0:0:0:1]:5/cb?a=1",
		"http://[::ffff:127.0.0.1]:5/cb?a=1", "http://[::2]/cb?a=1", "http://[::1%25lo]:5/cb?a=1", "http://[::1", "http://[127.0.0.1]/cb?a=1",
		"http://10.0.0.1/cb?a=1", "http://%6c%6f%63alhost/cb", "http://localhost\\cb", "custom:/cb", "://cb", "http://", "http:localhost/cb",
		"http://127.0.0.1:99/cb?a=1#frag", "ftp://localhost/cb", "http://localhost:1234/cb?",
	} {
		s.get("native "+uri, authorizeURL(webParams("client_id", "app", "redirect_uri", uri)...))
	}
	for _, uri := range []string{"https://server.test/cb", "http://server.test/cb", "server://cb", "http://localhost/cb"} {
		s.get("server "+uri, authorizeURL(webParams("client_id", "server", "redirect_uri", uri)...))
		s.get("server without a code, "+uri, authorizeURL(webParams("client_id", "server", "redirect_uri", uri, "response_type", "id_token")...))
	}
	for _, id := range []string{"mixed-web", "mixed-agent", "mixed-native"} {
		for _, uri := range []string{
			"https://mixed.test/cb", "http://mixed.test/cb", "http://localhost/cb", "mixed://cb",
			"http://localhost:1234/cb", "http://127.0.0.1:1234/cb", "http://mixed.test:1234/cb",
		} {
			for _, response := range []string{"code", "id_token", "id_token token"} {
				s.get(id+" "+response+" "+uri, authorizeURL(webParams("client_id", id, "redirect_uri", uri, "response_type", response)...))
			}
		}
	}
	s.get("client without redirect URIs", authorizeURL(webParams("client_id", "machine")...))
	s.get("error for an unregistered URI", authorizeURL(webParams("redirect_uri", "https://evil.test/cb", "scope", "-", "prompt", "none login")...))
	s.get("error for an unknown client", authorizeURL(webParams("client_id", "nobody", "scope", "-")...))
	s.get("error for a native client", authorizeURL(webParams("client_id", "app", "redirect_uri", "pttapp://cb", "scope", "-")...))
	s.get("error for a loopback address", authorizeURL(webParams("client_id", "app", "redirect_uri", "http://127.0.0.1:99/cb?a=1", "scope", "-")...))
}

// Clients whose redirect URI needs care when parameters are added to it.
func recordOddRedirects(s *scenario) {
	for _, c := range clients {
		if c.ID != "odd" {
			continue
		}
		for _, uri := range c.Redirects {
			s.get("error to "+uri, authorizeURL(webParams("client_id", "odd", "redirect_uri", uri, "scope", "-")...))
			s.get("fragment error to "+uri, authorizeURL(webParams("client_id", "odd", "redirect_uri", uri, "scope", "-", "response_type", "id_token")...))
			started := s.get("start "+uri, authorizeURL(webParams("client_id", "odd", "redirect_uri", uri, "response_mode", "form_post")...))
			if started.Status != 302 || started.location(s.t).Host != "localhost:5173" {
				continue
			}
			id := started.location(s.t).Query().Get("authRequestID")
			s.get("form_post to "+uri, callbackURL(id), login(id))
			id = s.get("start with a query to "+uri, authorizeURL(webParams("client_id", "odd", "redirect_uri", uri)...)).location(s.t).Query().Get("authRequestID")
			s.get("code to "+uri, callbackURL(id), login(id))
		}
	}
}

func recordLoginResults(s *scenario) {
	start := func(name string, changes ...string) string {
		return s.get("start "+name, authorizeURL(webParams(changes...)...)).location(s.t).Query().Get("authRequestID")
	}

	s.get("no id", "/api/oidc/auth/callback")
	s.get("empty id", "/api/oidc/auth/callback?id=")
	s.get("unknown id", callbackURL("<nobody>"))
	s.get("malformed query", "/api/oidc/auth/callback?id=%zz")
	s.post("multipart without a boundary", "/api/oidc/auth/callback", body("multipart/form-data", "id=x"))
	s.get("storage fails", callbackURL("request-1"), failing("AuthRequestByID", "down & out"))
	s.get("slash at the end", "/api/oidc/auth/callback/?id=x")

	id := start("query")
	s.get("not logged in", callbackURL(id))
	s.post("not logged in, in a body", "/api/oidc/auth/callback", form("id", id))
	s.get("client is gone", callbackURL(id), login(id), failing("GetClientByClientID", "down & out"))
	s.get("saving the code fails", callbackURL(id), failing("SaveAuthCode", "down & out"))
	s.get("code", callbackURL(id))
	s.get("code again", callbackURL(id))
	s.post("the body wins", callbackURL("other"), form("id", id))
	s.get("the first id wins", "/api/oidc/auth/callback?id="+id+"&id=other")

	id = start("without a state", "state", "-")
	s.get("not logged in, without a state", callbackURL(id))
	s.get("code without a state", callbackURL(id), login(id))

	for _, mode := range []string{"query", "fragment", "form_post", "unknown"} {
		id = start("in mode "+mode, "response_mode", mode, "state", "<b>&\"'+中\x00\n")
		s.get("not logged in, in mode "+mode, callbackURL(id))
		s.get("code in mode "+mode, callbackURL(id), login(id))
		s.get("saving the code fails in mode "+mode, callbackURL(id), failing("SaveAuthCode", "down <&>"))
	}
}

func recordImplicitFlow(s *scenario) {
	run := func(name string, changes ...string) {
		id := s.get("start "+name, authorizeURL(webParams(changes...)...)).location(s.t).Query().Get("authRequestID")
		s.wait(time.Second)
		s.get("not logged in, "+name, callbackURL(id))
		s.get("storage fails for "+name, callbackURL(id), login(id), failing("CreateAccessToken", "down"))
		s.get("deleting fails for "+name, callbackURL(id), failing("DeleteAuthRequest", "down"))
		s.wait(1500 * time.Millisecond)
		s.get(name, callbackURL(id))
		s.get("again "+name, callbackURL(id))
	}
	run("ID token", "response_type", "id_token")
	run("both tokens", "response_type", "id_token token")
	run("ID token without a nonce and state", "response_type", "id_token", "nonce", "-", "state", "-")
	run("both tokens by query", "response_type", "id_token token", "response_mode", "query")
	run("both tokens by form", "response_type", "id_token token", "response_mode", "form_post")
	run("ID token by form", "response_type", "id_token", "response_mode", "form_post")
	run("bearer token", "client_id", "server", "redirect_uri", "https://server.test/cb", "response_type", "id_token token")
	run("other scopes", "response_type", "id_token token", "scope", "email profile address phone custom")
	run("native", "client_id", "app", "redirect_uri", "pttapp://cb", "response_type", "id_token token")
}

func recordRequestObject(s *scenario) {
	valid := map[string]any{"iss": "web", "aud": issuer, "client_id": "web", "response_type": "code", "scope": "openid", "state": "object"}
	send := func(name, object string, changes ...string) {
		s.get(name, authorizeURL(append(webParams(changes...), "request", object)...))
	}
	sign := func(changes ...any) string {
		return jwt(clientKey, `{"alg":"EdDSA","kid":"client-key"}`, claims(s.t, valid, changes...))
	}
	send("empty", "")
	send("valid", sign())
	send("valid with a list of audiences", sign("aud", []string{"other", issuer}))
	send("RS256 with the Ed25519 key", jwt(clientKey, `{"alg":"RS256","kid":"client-key"}`, claims(s.t, valid)))
	send("unknown key", jwt(clientKey, `{"alg":"RS256","kid":"other"}`, claims(s.t, valid)))
	send("without a key id", jwt(clientKey, `{"alg":"RS256"}`, claims(s.t, valid)))
	send("alg none", segment(`{"alg":"none"}`)+"."+segment(claims(s.t, valid))+".")
	send("not a JWT", "x")
	send("two segments", "a.b")
	send("four segments", "a.b.c.d")
	send("payload is not base64", "a.!.c")
	send("payload is not JSON", "a."+segment("nope")+".c")
	send("payload is empty", "a..c")
	send("payload is an array", "a."+segment("[]")+".c")
	send("payload is null", "a."+segment("null")+".c")
	send("claim of another type", "a."+segment(`{"iss":1}`)+".c")
	send("other client", sign("client_id", "app"))
	send("no client", sign("client_id", nil))
	send("other response type", sign("response_type", "id_token"))
	send("no response type", sign("response_type", nil))
	send("other issuer", sign("iss", "app"))
	send("no issuer", sign("iss", nil))
	send("other audience", sign("aud", "https://other.test"))
	send("no audience", sign("aud", nil))
	send("audience of another type", sign("aud", 1))
	for _, claim := range []string{"scope", "prompt", "acr_values", "ui_locales", "max_age", "state", "response_mode"} {
		send(claim+" of another type", sign(claim, true))
		send(claim+" as a list of numbers", sign(claim, []int{1}))
	}
	send("scope out of range", "a."+segment(`{"scope":1e400}`)+".c")
	send("only in the object", sign("redirect_uri", "https://web.test/cb"), "redirect_uri", "-", "client_id", "-", "response_type", "-")
	send("client only in the query", sign("client_id", nil, "iss", nil), "response_type", "-")
	send("unknown client", sign(), "client_id", "nobody")
	send("bad redirect URI", sign(), "redirect_uri", "https://evil.test/cb")

	expired := jwt(signingKey, `{"alg":"EdDSA","kid":"key_id"}`, `{"iss":"https://op.test","sub":"SYSOP","aud":["web"],"exp":1,"iat":1}`)
	for _, hint := range []string{"x", "a.b.c", expired} {
		s.get("id_token_hint "+hint, authorizeURL(webParams("id_token_hint", hint)...))
	}
	id := s.get("start", authorizeURL(webParams("response_type", "id_token")...)).location(s.t).Query().Get("authRequestID")
	fragment := s.get("ID token", callbackURL(id), login(id)).location(s.t).Fragment
	hint := parseQuery(s.t, fragment).Get("id_token")
	s.get("valid id_token_hint", authorizeURL(webParams("id_token_hint", hint)...))
	s.get("valid id_token_hint and an error", authorizeURL(webParams("id_token_hint", hint, "scope", "-")...))
}
