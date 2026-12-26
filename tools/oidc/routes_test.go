package oidc

import (
	"testing"

	"github.com/zitadel/oidc/v3/pkg/op"
)

func TestRecordRoutes(t *testing.T) {
	record(t, "routes", func(r *recorder) {
		r.scenario("routes", recordRoutes)
		r.scenario("CORS", recordCORS)
		for _, issuer := range []string{
			"https://op.test/", "https://op.test/base", "https://op.test/base/", "https://op.test:8443", "https://OP.test//", "https://op.test/<b>&中", "https://op.test/?&",
		} {
			c := defaultConfig
			c.Issuer = issuer
			r.scenarioWith("issuer "+issuer, c, recordIssuer)
		}
		c := defaultConfig
		c.Issuer, c.AllowInsecure = "http://localhost:3457", true
		r.scenarioWith("insecure issuer", c, recordIssuer)
	})
}

func recordIssuer(s *scenario) {
	s.get("discovery", "/.well-known/openid-configuration")
	tokens := s.getTokens()
	s.get("userinfo", "/api/oidc/user", bearer(tokens.access))
}

func recordRoutes(s *scenario) {
	paths := []string{
		"/.well-known/openid-configuration", "/api/oidc/keys", "/api/oidc/auth", "/api/oidc/auth/callback",
		"/api/oidc/token", "/api/oidc/user", "/api/oidc/revoke", "/api/oidc/end_session", "/api/oidc/other",
	}
	for _, method := range []string{"GET", "POST", "HEAD", "PUT", "PATCH", "DELETE", "OPTIONS", "TRACE", "CONNECT", "QUERY", "PROPFIND", "get"} {
		for _, path := range paths {
			if method == "CONNECT" {
				continue // Go parses the target of CONNECT in another way, and gin never passes it on.
			}
			s.send(method+" "+path, method, path)
		}
	}
	for _, target := range []string{
		"/api/oidc", "/api/oidc/", "/api/oidc//keys", "/api/oidc/keys/", "/api/oidc/keys?x=1", "/api/oidc/keys?", "/api/oidc/KEYS", "/api/oidc/%6beys",
		"/api/oidc/keys%2f", "/api/oidc/../oidc/keys", "/api/oidc/keys;x", "/api/oidc/oauth/introspect", "/api/oidc/introspect", "/api/oidc/device_authorization",
		"/api/oidc/healthz", "/api/oidc/ready", "/api/oidc/中", "/api/oidc/.well-known/openid-configuration", "/api/oidc/auth/callback/x",
	} {
		s.get("GET "+target, target)
	}
	s.post("body for the keys", "/api/oidc/keys", form("a", "b"))
	s.get("without a trace header", "/api/oidc/keys", header("X-Request-Id", "x"))
}

func recordCORS(s *scenario) {
	const target = "/api/oidc/token"
	origin := header("Origin", "https://web.test")
	s.post("no origin", target)
	s.post("origin", target, origin)
	s.post("null origin", target, header("Origin", "null"))
	s.post("empty origin", target, header("Origin", ""))
	s.post("two origins", target, origin, header("Origin", "https://evil.test"))
	s.post("odd origin", target, header("Origin", "<any thing>"))
	s.get("discovery", "/.well-known/openid-configuration", origin)
	s.get("keys", "/api/oidc/keys", origin)
	s.get("redirect", authorizeURL(webParams()...), origin)
	s.get("error page", "/api/oidc/auth", origin)
	s.get("unknown path", "/api/oidc/other", origin)
	s.send("PUT", "PUT", target, origin)
	s.send("PROPFIND", "PROPFIND", target, origin)
	s.send("OPTIONS that is no preflight", "OPTIONS", target, origin)
	s.send("OPTIONS that is no preflight, unknown path", "OPTIONS", "/api/oidc/other", origin)
	s.send("OPTIONS with an empty method", "OPTIONS", target, origin, header("Access-Control-Request-Method", ""))

	preflight := func(name, method string, headers ...string) {
		options := []option{origin, header("Access-Control-Request-Method", method)}
		for _, value := range headers {
			options = append(options, header("Access-Control-Request-Headers", value))
		}
		s.send("preflight "+name, "OPTIONS", target, options...)
	}
	for _, method := range []string{"GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "post", "Get", "PROPFIND", " POST", "POST, GET"} {
		preflight(method, method)
	}
	for _, headers := range []string{
		"", "authorization", "Authorization", "accept,accept-language,authorization,content-type,origin,x-requested-with", "authorization, content-type",
		"authorization,  content-type", "authorization ,content-type", "authorization , content-type", "content-type,authorization", "authorization,authorization",
		"x-other", "authorization,x-other", ",", ",,authorization", "authorization,", "authorization,,,content-type", ",,,,,,,,,,,,,,,,,authorization", " authorization",
		"\tauthorization", "accept,\torigin", ",,,,,,,,,,,,,,,,authorization", "*",
	} {
		preflight("headers "+headers, "POST", headers)
	}
	preflight("two header lines", "POST", "accept", "authorization")
	preflight("two header lines in another order", "POST", "origin", "accept")
	s.send("preflight without an origin", "OPTIONS", target, header("Access-Control-Request-Method", "POST"))
	s.send("preflight with a null origin", "OPTIONS", target, header("Origin", "null"), header("Access-Control-Request-Method", "POST"))
	s.send("preflight for an unknown path", "OPTIONS", "/api/oidc/other", origin, header("Access-Control-Request-Method", "POST"))
	s.send("preflight for a private network", "OPTIONS", target, origin, header("Access-Control-Request-Method", "POST"), header("Access-Control-Request-Private-Network", "true"))
	s.get("GET with preflight headers", "/api/oidc/keys", origin, header("Access-Control-Request-Method", "POST"))
}

// TestRecordIssuers records which issuers NewProvider accepts.
func TestRecordIssuers(t *testing.T) {
	type issuerCase struct {
		Issuer        string  `json:"issuer"`
		AllowInsecure bool    `json:"allow_insecure"`
		Error         *string `json:"error"`
	}
	cases := []issuerCase{}
	for _, issuer := range []string{
		"", "https://op.test", "http://op.test", "http://localhost", "op.test", "//op.test", "https://", "https:///path", "ftp://op.test", "HTTPS://op.test",
		"https://op.test?", "https://op.test?a=b", "https://op.test/?&", "https://op.test?&&", "https://op.test?=", "https://op.test?&a", "https://op.test?%zz", "https://op.test?a;b", "https://op.test??", "https://op.test#", "https://op.test#x", "https://op.test/path", "https://op.test:x", "https://op test",
		"https://op.test/%zz", "http://", "http://op.test?a", "http://op.test#x", "https:op.test", "://op.test", "https://op.test\n", "mailto:a@b", "https://:443", "https://user@op.test",
	} {
		for _, allowInsecure := range []bool{false, true} {
			c := issuerCase{Issuer: issuer, AllowInsecure: allowInsecure}
			if _, err := newProvider(config{Issuer: issuer, AllowInsecure: allowInsecure}, newStorage()); err != nil {
				text := err.Error()
				c.Error = &text
			}
			cases = append(cases, c)
		}
	}
	callbacks := map[string]string{}
	for _, id := range []string{"request-1", "a b&c=/中"} {
		provider, err := newProvider(defaultConfig, newStorage())
		if err != nil {
			t.Fatal(err)
		}
		callbacks[id] = op.AuthCallbackURL(provider.(*op.Provider))(op.ContextWithIssuer(t.Context(), issuer), id)
	}
	write(t, "issuers.json", map[string]any{"issuers": cases, "callback_urls": callbacks})
}
