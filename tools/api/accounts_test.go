package api

import (
	"bufio"
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"maps"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/oidcop"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/sirupsen/logrus"
	"github.com/stretchr/testify/require"
	"github.com/zitadel/oidc/v3/pkg/oidc"
)

// rustUpstreamAnswer is what go-pttbbs answers.
type rustUpstreamAnswer struct {
	Status int    `json:"status"`
	Body   string `json:"body"`
}

// rustStep is a request to a handler, or a change of what is stored. The texts of the request may
// have the names that rustNames has given.
type rustStep struct {
	Do   string   `json:"do"`
	Args []string `json:"args,omitempty"`

	Route         string                        `json:"route,omitempty"`
	Method        string                        `json:"method,omitempty"`
	Target        string                        `json:"target,omitempty"`
	ClientIP      string                        `json:"client_ip,omitempty"`
	Mode          string                        `json:"mode,omitempty"`
	Headers       [][2]string                   `json:"headers,omitempty"`
	Body          string                        `json:"body,omitempty"`
	Answers       map[string]rustUpstreamAnswer `json:"answers,omitempty"`
	IsMailRefused bool                          `json:"is_mail_refused,omitempty"`

	Status          int         `json:"status,omitempty"`
	ResponseHeaders [][2]string `json:"response_headers,omitempty"`
	ResponseBody    string      `json:"response_body,omitempty"`
	// Requests has what go-pttbbs has received.
	Requests []string `json:"requests,omitempty"`
	Mails    []string `json:"mails,omitempty"`
	Added    []string `json:"added,omitempty"`
	Removed  []string `json:"removed,omitempty"`
	// LoginLog is the record of the login, and Logged has the names of the secrets in the log.
	LoginLog string   `json:"login_log,omitempty"`
	Logged   []string `json:"logged,omitempty"`
}

type rustScenario struct {
	Name  string      `json:"name"`
	Steps []*rustStep `json:"steps"`
}

// rustNames replaces what is different in each run. src/api/go_accounts_test.rs has the same.
type rustNames struct {
	values map[string]string
	counts map[string]int
}

var (
	rustNamedTexts  = regexp.MustCompile(`eyJ[\w-]+\.[\w-]+\.[\w-]+|friend\.[\w-]+|\d{4}-\d\d-\d\d(?:T[\d:.]+(?:Z|[+-]\d\d:\d\d)| [\d:.]+ \+0800 CST)|[\w-]+`)
	rustUUID        = regexp.MustCompile(`^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`)
	rustRandomText  = regexp.MustCompile(`[A-Z0-9]`)
	rustTime        = regexp.MustCompile(`\d{4}-\d\d-\d\d[T ][\d:.]{8,}`)
	rustLoginCode   = regexp.MustCompile(`^2fa:.* {"token":"(\d{6})"}$`)
	rustTSOfNow     = regexp.MustCompile(`^1[7-9]\d{8}(\d{9})?$`)
	rustSecondsLeft = regexp.MustCompile(`^8639\d$`)
)

// rustNewCSRFToken is how the tokens start that the pages create. They only differ in the time.
const rustNewCSRFToken = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJleHAi"

// rustKind returns an empty string for a text that is always the same.
func rustKind(text string) string {
	switch {
	case strings.HasPrefix(text, "eyJ") && strings.Count(text, ".") == 2:
		return "jwt"
	case strings.HasPrefix(text, "friend."):
		return "username"
	case rustUUID.MatchString(text):
		return "uuid"
	case !rustRandomText.MatchString(text):
		return ""
	case len(text) == 22:
		return "id"
	case len(text) == 43:
		return "token"
	case len(text) == 64:
		return "hash"
	}
	return ""
}

func (names *rustNames) add(kind string, text string) string {
	names.counts[kind]++
	name := fmt.Sprintf("{%v %v}", kind, names.counts[kind])
	names.values[text] = name
	return name
}

func (names *rustNames) replace(text string, isNew func(kind string, text string) string) string {
	return rustNamedTexts.ReplaceAllStringFunc(text, func(each string) string {
		if name, ok := names.values[each]; ok {
			return name
		}
		switch {
		case rustTime.MatchString(each):
			if strings.HasPrefix(each, "0001") {
				return each
			}
			return "{time}"
		case strings.HasPrefix(each, rustNewCSRFToken):
			return "{csrf token}"
		case rustTSOfNow.MatchString(each):
			return "{now}"
		case rustSecondsLeft.MatchString(each):
			return "86400"
		}
		if kind := rustKind(each); kind != "" {
			return isNew(kind, each)
		}
		return each
	})
}

func (names *rustNames) hide(text string) string {
	// It is in the errors of MongoDB.
	text = strings.ReplaceAll(text, os.Getenv("PTTBBS_TEST_MONGO_DBNAME"), "{db}")
	return names.replace(text, names.add)
}

// hideLines names the new texts in the order of the lines without them.
func (names *rustNames) hideLines(lines []string) (hidden []string) {
	sorted := slices.Clone(lines)
	key := func(line string) string {
		return names.replace(line, func(kind string, _ string) string { return "{" + kind + " ?}" })
	}
	slices.SortStableFunc(sorted, func(a, b string) int { return strings.Compare(key(a), key(b)) })
	for _, line := range sorted {
		hidden = append(hidden, names.hide(line))
	}
	return hidden
}

func (names *rustNames) expand(text string) string {
	for value, name := range names.values {
		text = strings.ReplaceAll(text, name, value)
	}
	return text
}

// rustMailServer accepts every mail, or none.
type rustMailServer struct {
	listener  net.Listener
	isRefused bool
	mails     []string
}

func (server *rustMailServer) serve() {
	for {
		conn, err := server.listener.Accept()
		if err != nil {
			return
		}
		server.session(conn)
		_ = conn.Close()
	}
}

func (server *rustMailServer) session(conn net.Conn) {
	reader := bufio.NewReader(conn)
	fmt.Fprint(conn, "220 fake\r\n")
	recipients := []string{}
	for {
		line, err := reader.ReadString('\n')
		if err != nil {
			return
		}
		command := strings.TrimSpace(line)
		switch {
		case command == "DATA":
			fmt.Fprint(conn, "354 go\r\n")
			subject, content, isContent := "", "", false
			for {
				line, err := reader.ReadString('\n')
				if err != nil {
					return
				}
				line = strings.TrimSpace(line)
				if line == "." {
					break
				}
				if isContent {
					content += line
				}
				isContent = isContent || line == ""
				if value, ok := strings.CutPrefix(line, "Subject: "); ok {
					subject = value
				}
			}
			decoded, _ := base64.StdEncoding.DecodeString(content)
			server.mails = append(server.mails, fmt.Sprintf("%v %v\n%s", strings.Join(recipients, " "), subject, decoded))
			fmt.Fprint(conn, "250 queued\r\n")
		case command == "QUIT":
			fmt.Fprint(conn, "221 bye\r\n")
			return
		case strings.HasPrefix(command, "RCPT") && server.isRefused:
			fmt.Fprint(conn, "550 no\r\n")
		case strings.HasPrefix(command, "RCPT"):
			recipients = append(recipients, command)
			fmt.Fprint(conn, "250 ok\r\n")
		default:
			fmt.Fprint(conn, "250 ok\r\n")
		}
	}
}

// rustService has what surrounds the handlers.
type rustService struct {
	t        *testing.T
	names    *rustNames
	answers  map[string]rustUpstreamAnswer
	requests []string
	mail     *rustMailServer
	log      bytes.Buffer
	state    []string
}

// ServeHTTP answers for go-pttbbs.
func (service *rustService) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	body, _ := io.ReadAll(r.Body)
	text := r.Method + " " + r.RequestURI
	for _, name := range []string{"Authorization", "Content-Type", "Cookie", "X-Forwarded-For"} {
		if value := r.Header.Get(name); value != "" {
			text += "\n" + name + ": " + value
		}
	}
	service.requests = append(service.requests, text+"\n"+string(body))
	answer, ok := service.answers[r.URL.Path]
	if !ok {
		answer = rustUpstreamAnswer{Status: 404, Body: `{"Msg":"no answer"}`}
	}
	w.WriteHeader(answer.Status)
	_, _ = io.WriteString(w, answer.Body)
}

type rustMessages struct{}

func (rustMessages) Format(entry *logrus.Entry) ([]byte, error) {
	return []byte(entry.Message + "\n"), nil
}

func (service *rustService) lines() (lines []string) {
	documents, err := schema.RustDocuments()
	require.NoError(service.t, err)
	for name, each := range documents {
		for _, document := range each {
			lines = append(lines, name+" "+document)
		}
	}
	redis, err := schema.RustRedis()
	require.NoError(service.t, err)
	return append(lines, redis...)
}

// without returns the lines that the others do not have.
func rustWithout(lines []string, others []string) (left []string) {
	others = slices.Clone(others)
	for _, line := range lines {
		if idx := slices.Index(others, line); idx >= 0 {
			others = slices.Delete(others, idx, idx+1)
			continue
		}
		left = append(left, line)
	}
	return left
}

// change does the steps that are not requests. The result is the body of the response.
func (service *rustService) change(step *rustStep) string {
	t, args := service.t, step.Args
	switch step.Do {
	case "tokens":
		accessToken, refreshToken, _, err := genAccessAndRefreshTokens(context.Background(), args[0], args[1], "")
		require.NoError(t, err)
		return accessToken + " " + refreshToken
	case "auth request":
		authRequest := schema.NewAuthRequest(&oidc.AuthRequest{ClientID: types.WEB_CLIENT_ID}, "")
		authRequest.ID = args[0]
		require.NoError(t, schema.SaveAuthRequest(authRequest))
	case "refresh token":
		expiration := time.Now().Add(time.Hour)
		if args[2] == "expired" {
			expiration = time.Now().Add(-time.Second)
		}
		require.NoError(t, schema.SetOIDCRefreshToken(&schema.OIDCRefreshToken{ID: args[0], Token: args[0], ApplicationID: args[1], Subject: "SYSOP", Expiration: expiration}))
	case "remove page":
		require.NoError(t, os.Remove(filepath.Join(types.STATIC_DIR, args[0])))
	default:
		t.Fatalf("unknown step: %v", step.Do)
	}
	return ""
}

func (service *rustService) run(step *rustStep) {
	service.answers, service.requests = step.Answers, nil
	service.mail.isRefused, service.mail.mails = step.IsMailRefused, nil
	service.log.Reset()
	names := service.names

	handler, ok := rustAccountHandlers[step.Do]
	if ok {
		step.Route, step.Method = handler.route, handler.method
		if step.Mode == "" {
			step.Mode = string(types.PRODUCTION)
		}
		if step.ClientIP == "" {
			step.ClientIP = "127.0.0.1"
		}
		if step.Target == "" {
			step.Target = handler.route
		}
		types.SERVICE_MODE = types.ServiceMode(step.Mode)
		router := gin.New()
		router.Handle(step.Method, step.Route, handler.wrapper)
		request := httptest.NewRequest(step.Method, names.expand(step.Target), strings.NewReader(names.expand(step.Body)))
		request.RemoteAddr = net.JoinHostPort(step.ClientIP, "1234")
		for _, header := range step.Headers {
			request.Header.Add(header[0], names.expand(header[1]))
		}
		recorder := httptest.NewRecorder()
		router.ServeHTTP(recorder, request)

		step.Status = recorder.Code
		for _, header := range rustSortedHeaders(recorder.Result().Header) {
			step.ResponseHeaders = append(step.ResponseHeaders, [2]string{header[0], names.hide(header[1])})
		}
		step.ResponseBody = names.hide(recorder.Body.String())
	} else {
		step.ResponseBody = names.hide(service.change(step))
	}

	for _, each := range service.requests {
		step.Requests = append(step.Requests, names.hide(each))
	}
	lines := service.lines()
	for _, each := range lines {
		if code := rustLoginCode.FindStringSubmatch(each); code != nil && names.values[code[1]] == "" {
			names.add("code", code[1])
		}
	}
	for _, each := range service.mail.mails {
		step.Mails = append(step.Mails, names.hide(each))
	}
	state := names.hideLines(lines)
	step.Added, step.Removed = rustWithout(state, service.state), rustWithout(service.state, state)
	service.state = state

	log := service.log.String()
	// The digits of a time may be those of a code.
	logWithoutTimes := rustTime.ReplaceAllString(log, "")
	secrets := maps.Clone(names.values)
	for _, each := range rustSecrets {
		secrets[each] = each
	}
	for value, name := range secrets {
		if strings.Contains(logWithoutTimes, value) {
			step.Logged = append(step.Logged, name)
		}
	}
	slices.Sort(step.Logged)
	for _, line := range strings.Split(log, "\n") {
		if strings.HasPrefix(line, "ID: ") {
			step.LoginLog += names.hide(strings.TrimSpace(line))
		}
	}
}

type rustAccounts struct {
	// Seed has the documents of each collection that every scenario starts with.
	Seed      map[string][]string `json:"seed"`
	Pages     map[string]string   `json:"pages"`
	Secrets   []string            `json:"secrets"`
	Scenarios []*rustScenario     `json:"scenarios"`
}

// TestRustAccounts writes what the account handlers answer, send and store.
func TestRustAccounts(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)
	_, err := oidcop.NewProvider()
	require.NoError(t, err)

	listener, err := net.Listen("tcp", "127.0.0.1:0")
	require.NoError(t, err)
	defer func() { _ = listener.Close() }()
	service := &rustService{t: t, mail: &rustMailServer{listener: listener}}
	go service.mail.serve()
	backend := httptest.NewServer(service)
	defer backend.Close()

	emailServer, prefix, staticDir := types.EMAIL_SERVER, types.GO_PTTBBS_PREFIX, types.STATIC_DIR
	defer func() { types.EMAIL_SERVER, types.GO_PTTBBS_PREFIX, types.STATIC_DIR = emailServer, prefix, staticDir }()
	types.EMAIL_SERVER = listener.Addr().String()
	types.GO_PTTBBS_PREFIX = backend.URL
	logrus.SetFormatter(rustMessages{})
	logrus.SetOutput(&service.log)
	defer logrus.SetOutput(os.Stderr)

	accounts := &rustAccounts{Pages: map[string]string{}, Secrets: rustSecrets, Scenarios: rustScenarios()}
	for _, name := range rustPages {
		accounts.Pages[name] = "<a>" + name + " __CSRFTOKEN__</a>"
	}
	for _, scenario := range accounts.Scenarios {
		require.NoError(t, schema.RustEmptyDatabases())
		rustSeed(t)
		types.STATIC_DIR = t.TempDir()
		for name, content := range accounts.Pages {
			require.NoError(t, os.WriteFile(filepath.Join(types.STATIC_DIR, name), []byte(content), 0o600))
		}
		service.names = &rustNames{values: map[string]string{}, counts: map[string]int{}}
		service.state = service.names.hideLines(service.lines())
		if accounts.Seed == nil {
			accounts.Seed, err = schema.RustDocuments()
			require.NoError(t, err)
			for _, documents := range accounts.Seed {
				slices.Sort(documents)
				for idx, each := range documents {
					documents[idx] = service.names.hide(each)
				}
			}
		}
		for _, step := range scenario.Steps {
			service.run(step)
		}
	}
	raw, err := json.MarshalIndent(accounts, "", " ")
	require.NoError(t, err)
	writeRustFile(t, "accounts.json", append(raw, '\n'))
}
