// Package oidc records how the OpenID provider of zitadel/oidc answers, with the configuration of
// oidcop/server.go and a storage in memory.
//
// The clock is the one of testing/synctest and all randomness comes from testing/cryptotest, so a
// recording is the same every time and holds no value that a test would have to ignore.
package oidc

import (
	"bufio"
	"bytes"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"testing/cryptotest"
	"testing/synctest"
	"time"

	jose "github.com/go-jose/go-jose/v4"
	"github.com/zitadel/oidc/v3/pkg/op"
	"golang.org/x/text/language"
)

// These keys were made for the tests and protect nothing.
const (
	opKey        = "test-only-op-key"
	signingKeyID = "key_id"
	clientKeyID  = "client-key"

	issuer = "https://op.test"
	user   = "SYSOP"

	// More than any request consumes: a code or an opaque token takes 56 bytes.
	recordedRandomBytes = 128
)

var (
	signingKey = ed25519.NewKeyFromSeed([]byte("test-only signing key of the OP!"))
	clientKey  = ed25519.NewKeyFromSeed([]byte("test-only signing key of client!"))
	cryptoKey  = sha256.Sum256([]byte(opKey))

	taiwan = language.MustParse("zh-Hant-TW")
)

type config struct {
	Issuer        string `json:"issuer"`
	AllowInsecure bool   `json:"allow_insecure"`
	LogoutURL     string `json:"logout_url"`
}

var defaultConfig = config{Issuer: issuer, LogoutURL: "http://localhost:5173"}

type scenario struct {
	t        *testing.T
	storage  *storage
	provider http.Handler

	Name   string  `json:"name"`
	Config config  `json:"config"`
	Steps  []*step `json:"steps"`
}

// step is one request. What the storage does before it is part of the step.
type step struct {
	Name string `json:"name"`
	Now  int64  `json:"now"`
	// The bytes that the random source returns next.
	Random string `json:"random"`
	// The auth request that is marked as logged in before the request.
	Login string `json:"login,omitempty"`
	// The storage methods that fail, with the text of the error.
	Failures map[string]string `json:"failures,omitempty"`
	// A code that the storage knows although the OP did not issue it in this scenario.
	Codes map[string]string `json:"codes,omitempty"`

	Request  request  `json:"request"`
	Response response `json:"response"`
	Calls    [][]any  `json:"calls"`
}

type request struct {
	Method  string      `json:"method"`
	Target  string      `json:"target"`
	Headers [][2]string `json:"headers"`
	Body    string      `json:"body"`
	// The body goes on with this number of "a".
	Padding int `json:"padding,omitempty"`
}

type response struct {
	Status  int         `json:"status"`
	Headers [][2]string `json:"headers"`
	Body    string      `json:"body"`
}

type recorder struct {
	t         *testing.T
	group     string
	scenarios []*scenario
}

// record writes one fixture file.
func record(t *testing.T, group string, run func(r *recorder)) {
	synctest.Test(t, func(t *testing.T) {
		// The errors of the OP go to the client, which is what counts.
		slog.SetDefault(slog.New(slog.DiscardHandler))
		time.Local = time.UTC

		r := &recorder{t: t, group: group}
		run(r)
		write(t, group+".json", map[string]any{"scenarios": r.scenarios})
	})
}

func write(t *testing.T, name string, content any) {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", " ")
	if err := encoder.Encode(content); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name), out.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
}

func (r *recorder) scenario(name string, run func(s *scenario)) {
	r.scenarioWith(name, defaultConfig, run)
}

func (r *recorder) scenarioWith(name string, config config, run func(s *scenario)) {
	storage := newStorage()
	provider, err := newProvider(config, storage)
	if err != nil {
		r.t.Fatalf("%s: %v", name, err)
	}
	s := &scenario{t: r.t, storage: storage, provider: provider, Name: name, Config: config}
	run(s)
	r.scenarios = append(r.scenarios, s)
}

// newProvider is NewProvider of oidcop/server.go.
func newProvider(config config, storage op.Storage) (http.Handler, error) {
	options := []op.Option{
		op.WithCustomEndpoints(
			op.NewEndpoint("/api/oidc/auth"),
			op.NewEndpoint("/api/oidc/token"),
			op.NewEndpoint("/api/oidc/user"),
			op.NewEndpoint("/api/oidc/revoke"),
			op.NewEndpoint("/api/oidc/end_session"),
			op.NewEndpoint("/api/oidc/keys"),
		),
		op.WithAccessTokenVerifierOpts(func(verifier *op.AccessTokenVerifier) {
			verifier.SupportedSignAlgs = []string{string(jose.EdDSA)}
		}),
	}
	if config.AllowInsecure {
		options = append(options, op.WithAllowInsecure())
	}
	return op.NewProvider(&op.Config{
		CryptoKey:                cryptoKey,
		CryptoKeyId:              "test-only-op-key-id",
		DefaultLogoutRedirectURI: config.LogoutURL,
		CodeMethodS256:           true,
		AuthMethodPost:           true,
		AuthMethodPrivateKeyJWT:  true,
		GrantTypeRefreshToken:    true,
		RequestObjectSupported:   true,
		SupportedUILocales:       []language.Tag{language.English},
		SupportedScopes:          []string{"openid", "offline_access"},
		SupportedClaims: []string{
			"sub", "aud", "exp", "iat", "iss", "auth_time", "nonce", "acr", "amr", "scopes", "client_id", "azp",
		},
		DeviceAuthorization: op.DeviceAuthorizationConfig{
			Lifetime:     5 * time.Minute,
			PollInterval: 5 * time.Second,
			UserFormPath: "/device",
			UserCode:     op.UserCodeBase20,
		},
	}, storage, op.StaticIssuer(config.Issuer), options...)
}

// Every request gets its own seed, so that inserting one does not change the others.
func seedOf(texts ...string) uint64 {
	sum := sha256.Sum256([]byte(strings.Join(texts, "\x00")))
	seed := uint64(0)
	for _, b := range sum[:8] {
		seed = seed<<8 | uint64(b)
	}
	return seed
}

type option func(*step)

func header(name, value string) option {
	return func(s *step) { s.Request.Headers = append(s.Request.Headers, [2]string{name, value}) }
}

func body(contentType, body string) option {
	return func(s *step) {
		if contentType != "" {
			header("Content-Type", contentType)(s)
		}
		s.Request.Body = body
	}
}

func form(params ...string) option {
	return body("application/x-www-form-urlencoded", encode(params...))
}

func basicAuth(id, secret string) option {
	return header("Authorization", "Basic "+base64.StdEncoding.EncodeToString([]byte(id+":"+secret)))
}

func bearer(token string) option { return header("Authorization", "Bearer "+token) }

func login(id string) option { return func(s *step) { s.Login = id } }

func code(code, requestID string) option {
	return func(s *step) { s.Codes = map[string]string{code: requestID} }
}

func failing(method, text string) option {
	return func(s *step) { s.Failures = map[string]string{method: text} }
}

func padding(length int) option { return func(s *step) { s.Request.Padding = length } }

// encode keeps the order and the repetitions of the parameters.
func encode(params ...string) string {
	pairs := []string{}
	for i := 0; i+1 < len(params); i += 2 {
		pairs = append(pairs, url.QueryEscape(params[i])+"="+url.QueryEscape(params[i+1]))
	}
	return strings.Join(pairs, "&")
}

// with replaces parameters, or removes the ones whose new value is "-".
func with(params []string, changes ...string) []string {
	changed := []string{}
	values := map[string]string{}
	for i := 0; i < len(changes); i += 2 {
		values[changes[i]] = changes[i+1]
	}
	for i := 0; i < len(params); i += 2 {
		value, ok := values[params[i]]
		if !ok {
			value = params[i+1]
		}
		delete(values, params[i])
		if value != "-" {
			changed = append(changed, params[i], value)
		}
	}
	for _, name := range sortedKeys(values) {
		if values[name] != "-" {
			changed = append(changed, name, values[name])
		}
	}
	return changed
}

func (s *scenario) wait(duration time.Duration) { time.Sleep(duration) }

func (s *scenario) send(name, method, target string, options ...option) *response {
	step := &step{Name: name, Now: time.Now().UnixNano()}
	step.Request = request{Method: method, Target: target, Headers: [][2]string{}}
	for _, option := range options {
		option(step)
	}

	if step.Login != "" {
		request := s.storage.requests[step.Login]
		request.done, request.subject, request.authTime = true, user, time.Now()
	}
	for code, id := range step.Codes {
		s.storage.codes[code] = id
	}
	s.storage.calls, s.storage.failures = [][]any{}, step.Failures

	repetitions := 0
	for _, earlier := range s.Steps {
		if earlier.Name == name {
			repetitions++
		}
	}
	seed := seedOf(s.Name, name, strconv.Itoa(repetitions))
	random := make([]byte, recordedRandomBytes)
	cryptotest.SetGlobalRandom(s.t, seed)
	rand.Read(random)
	step.Random = hex.EncodeToString(random)
	cryptotest.SetGlobalRandom(s.t, seed)

	step.Response = roundTrip(s.t, s.provider, step.Request)
	step.Calls = s.storage.calls
	s.Steps = append(s.Steps, step)
	return &step.Response
}

func (s *scenario) get(name, target string, options ...option) *response {
	return s.send(name, "GET", target, options...)
}

func (s *scenario) post(name, target string, options ...option) *response {
	return s.send(name, "POST", target, options...)
}

// These headers come from the HTTP server and not from the provider.
var serverHeaders = map[string]bool{"Date": true, "Content-Length": true, "Connection": true}

func roundTrip(t *testing.T, handler http.Handler, request request) response {
	var raw bytes.Buffer
	fmt.Fprintf(&raw, "%s %s HTTP/1.1\r\nHost: op.test\r\n", request.Method, request.Target)
	for _, header := range request.Headers {
		fmt.Fprintf(&raw, "%s: %s\r\n", header[0], header[1])
	}
	content := request.Body + strings.Repeat("a", request.Padding)
	if content != "" || request.Method == "POST" {
		fmt.Fprintf(&raw, "Content-Length: %d\r\n", len(content))
	}
	raw.WriteString("\r\n" + content)

	client, connection := net.Pipe()
	server := &http.Server{Handler: handler}
	listener := &listener{connections: make(chan net.Conn, 1)}
	listener.connections <- connection
	go server.Serve(listener)
	// The server may answer before it has read all of the body.
	go client.Write(raw.Bytes())

	answer, err := http.ReadResponse(bufio.NewReader(client), &http.Request{Method: request.Method})
	if err != nil {
		t.Fatalf("%s %s: %v", request.Method, request.Target, err)
	}
	text, err := io.ReadAll(answer.Body)
	if err != nil {
		t.Fatal(err)
	}
	client.Close()
	server.Close()
	synctest.Wait()

	recorded := response{Status: answer.StatusCode, Headers: [][2]string{}, Body: string(text)}
	for _, name := range sortedKeys(answer.Header) {
		if serverHeaders[name] {
			continue
		}
		for _, value := range answer.Header[name] {
			recorded.Headers = append(recorded.Headers, [2]string{name, value})
		}
	}
	return recorded
}

type listener struct{ connections chan net.Conn }

func (l *listener) Accept() (net.Conn, error) {
	if connection, ok := <-l.connections; ok {
		return connection, nil
	}
	return nil, errors.New("closed")
}

func (l *listener) Close() error {
	close(l.connections)
	return nil
}

func (l *listener) Addr() net.Addr { return &net.TCPAddr{} }

func (r *response) location(t *testing.T) *url.URL {
	for _, header := range r.Headers {
		if header[0] == "Location" {
			location, err := url.Parse(header[1])
			if err != nil {
				t.Fatal(err)
			}
			return location
		}
	}
	t.Fatalf("not a redirect: %+v", r)
	return nil
}

func (r *response) json(t *testing.T) map[string]any {
	decoded := map[string]any{}
	if err := json.Unmarshal([]byte(r.Body), &decoded); err != nil {
		t.Fatalf("%q: %v", r.Body, err)
	}
	return decoded
}

func (r *response) field(t *testing.T, name string) string {
	value, ok := r.json(t)[name].(string)
	if !ok {
		t.Fatalf("no %s in %s", name, r.Body)
	}
	return value
}
