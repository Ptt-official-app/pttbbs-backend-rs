package main

import (
	"bufio"
	"bytes"
	"crypto/sha256"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"sync"
	"testing"
	"unicode/utf8"

	"github.com/Ptt-official-app/pttbbs-backend/api"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

const (
	rustHost = "backend.example:3457"
	// rustToken stands for the access token of a user in a request.
	rustToken = "{token}"
	// rustLongest is the longest body that is written down.
	rustLongest = 600
	// rustLimit is AUTH_RATE_LIMIT_PER_IP while the limit is asked for.
	rustLimit = 2
)

// rustRequest is sent over a connection of its own.
type rustRequest struct {
	// Raw is the whole request. Otherwise it is made of the next three.
	Raw     []byte   `json:"raw,omitempty"`
	Line    string   `json:"line,omitempty"`
	Headers []string `json:"headers,omitempty"`
	Body    string   `json:"body,omitempty"`
	// Ends closes the sending side after the request.
	Ends bool `json:"ends,omitempty"`

	Answer int `json:"answer"`
	// Log is the line of the access log without its time and latency.
	Log string `json:"log,omitempty"`
	// Upstream is what the zk verifier gets.
	Upstream string `json:"upstream,omitempty"`
}

type rustGroup struct {
	Mode     string         `json:"mode"`
	Name     string         `json:"name"`
	Requests []*rustRequest `json:"requests"`
}

func (r *rustRequest) bytes(token string) []byte {
	if r.Raw != nil {
		return r.Raw
	}
	lines := append([]string{r.Line + " HTTP/1.1", "Host: " + rustHost, "Connection: close"}, r.Headers...)
	if r.Body != "" {
		lines = append(lines, fmt.Sprintf("Content-Length: %d", len(r.Body)))
	}
	return []byte(strings.ReplaceAll(strings.Join(lines, "\r\n")+"\r\n\r\n"+r.Body, rustToken, token))
}

func (r *rustRequest) method() string {
	method, _, _ := strings.Cut(string(r.bytes("")), " ")
	return method
}

// rustBuffer is the standard output of gin.
type rustBuffer struct {
	mutex  sync.Mutex
	buffer bytes.Buffer
}

func (b *rustBuffer) Write(line []byte) (int, error) {
	b.mutex.Lock()
	defer b.mutex.Unlock()
	return b.buffer.Write(line)
}

func (b *rustBuffer) take() string {
	b.mutex.Lock()
	defer b.mutex.Unlock()
	text := b.buffer.String()
	b.buffer.Reset()
	return text
}

var (
	rustLogTime  = regexp.MustCompile(`^\[GIN\] \d{4}/\d\d/\d\d - \d\d:\d\d:\d\d \| (\d+) \| .{8,}? \|`)
	rustJwt      = regexp.MustCompile(`eyJ[\w-]+\.[\w-]+\.[\w-]+`)
	rustBoundary = regexp.MustCompile(`[0-9a-f]{60}`)
	rustNow      = regexp.MustCompile(`\b\d{10}(\d{9})?\b`)
)

func rustNormal(text string) string {
	text = rustBoundary.ReplaceAllString(rustJwt.ReplaceAllString(text, "JWT"), "BOUNDARY")
	return rustNow.ReplaceAllString(text, "TIME")
}

// rustSend returns nil if the connection ends without an answer.
func rustSend(t *testing.T, address string, method string, request []byte, ends bool) *rustAnswer {
	connection, err := net.Dial("tcp", address)
	require.NoError(t, err)
	defer connection.Close()
	_, err = connection.Write(request)
	require.NoError(t, err)
	if ends {
		require.NoError(t, connection.(*net.TCPConn).CloseWrite())
	}
	reader := bufio.NewReader(connection)
	response, err := http.ReadResponse(reader, &http.Request{Method: method})
	if err != nil {
		return nil
	}
	answer := rustReadAnswer(t, response)
	// The handler is done when the connection ends.
	_, err = io.Copy(io.Discard, reader)
	require.NoError(t, err)
	return answer
}

func rustReadAnswer(t *testing.T, response *http.Response) *rustAnswer {
	body, err := io.ReadAll(response.Body)
	require.NoError(t, err)
	answer := &rustAnswer{Status: response.StatusCode, Headers: rustHeaders(response.Header)}
	for i := range answer.Headers {
		answer.Headers[i][1] = rustNormal(answer.Headers[i][1])
	}
	answer.Body = string(body)
	if utf8.Valid(body) {
		answer.Body = rustNormal(answer.Body)
	}
	if len(answer.Body) > rustLongest || !utf8.Valid(body) {
		answer.Body = fmt.Sprintf("sha256 %x of %d", sha256.Sum256([]byte(answer.Body)), len(body))
	}
	return answer
}

func rustConcretePath(route string) string {
	values := map[string]string{
		":bid": "WhoAmI", ":aid": "1VtWRel9SYSOP", ":user_id": "SYSOP", ":username": "SYSOP", ":clsid": "1", ":cls": "2", ":challenge": "some-challenge",
		"*path": "authorize/callback", "*filepath": "app.js",
	}
	segments := strings.Split(route, "/")
	for i, segment := range segments {
		if value, ok := values[segment]; ok {
			segments[i] = value
		}
	}
	return strings.Join(segments, "/")
}

// rustCommentedOut are the routes that main.go has commented out.
var rustCommentedOut = []string{
	"GET " + api.GET_USER_VISIT_COUNT_R, "GET " + api.LOAD_GENERAL_BOARDS_BY_CLASS_R, "GET " + api.LOAD_POPULAR_ARTICLES_R, "POST " + api.CREATE_ARTICLE_R,
	"GET " + api.CROSS_POST_R, "POST " + api.EDIT_ARTICLE_R, "POST " + api.REPLY_COMMENTS_R, "POST " + api.DELETE_COMMENTS_R, "POST " + api.DELETE_ARTICLES_R,
	"GET " + api.LOAD_USER_COMMENTS_R, "POST " + api.CREATE_COMMENT_R, "GET " + api.LOAD_MAN_ARTICLES_R, "GET " + api.GET_MAN_ARTICLE_R, "GET " + api.GET_MAN_ARTICLE_BLOCKS_R,
	"GET " + api.LOAD_FAVORITE_BOARDS_R, "GET " + api.LOAD_USER_ARTICLES_R, "POST " + api.CHANGE_PASSWD_R, "POST " + api.ATTEMPT_CHANGE_EMAIL_R, "POST " + api.CHANGE_EMAIL_R,
	"POST " + api.ATTEMPT_SET_ID_EMAIL_R, "POST " + api.SET_ID_EMAIL_R, "POST " + api.ADD_FAVORITE_BOARD_R, "POST " + api.ADD_FAVORITE_FOLDER_R, "POST " + api.ADD_FAVORITE_LINE_R,
	"POST " + api.DELETE_FAVORITE_R, "POST " + api.CREATE_RANK_R,
}

func rustRouteRequests(routes gin.RoutesInfo) (requests []*rustRequest) {
	paths := []string{}
	for _, each := range routes {
		if !strings.HasPrefix(each.Path, "/static") && !strings.HasPrefix(each.Path, "/assets") {
			paths = append(paths, rustConcretePath(each.Path))
		}
	}
	slices.Sort(paths)
	paths = slices.Compact(paths)
	for _, path := range paths {
		for _, method := range []string{"GET", "HEAD", "POST", "PUT", "OPTIONS", "FOO"} {
			request := &rustRequest{Line: method + " " + path}
			if method == "POST" {
				request.Headers = []string{"Content-Type: application/json"}
				request.Body = "{}"
			}
			requests = append(requests, request)
		}
	}
	for _, method := range []string{"PATCH", "DELETE", "TRACE", "get", "PROPFIND"} {
		requests = append(requests, &rustRequest{Line: method + " /api/version"}, &rustRequest{Line: method + " /no/such"})
	}
	for _, each := range rustCommentedOut {
		method, route, _ := strings.Cut(each, " ")
		requests = append(requests, &rustRequest{Line: method + " " + withPrefix(rustConcretePath(route))}, &rustRequest{Line: method + " " + withV1Prefix(rustConcretePath(route))})
	}
	return requests
}

// rustLines makes a request of every line.
func rustLines(lines ...string) (requests []*rustRequest) {
	for _, line := range lines {
		requests = append(requests, &rustRequest{Line: line})
	}
	return requests
}

func rustRaw(texts ...string) (requests []*rustRequest) {
	for _, text := range texts {
		requests = append(requests, &rustRequest{Raw: []byte(text)})
	}
	return requests
}

func rustPathRequests() (requests []*rustRequest) {
	requests = rustLines(
		"GET /api%2Fversion", "GET /api/%76ersion", "GET /api/board/a%2Fb", "GET /api/board/a%2Fsummary", "GET /api/board//summary", "GET /api/board/", "GET /api/board",
		"GET /%zz", "GET /%", "GET /%4", "GET /x?%zz", "GET /API/version", "GET /api/version/", "POST /api/account/login/", "POST /api/account/login/?a=b&c", "HEAD /api/version/", "GET //api/version", "GET /api//version",
		"GET /api/./version", "GET /api/../api/version", "GET /./", "GET /../..", "GET /index.html/", "GET /index.html?", "GET /login?x=%0A%0D&y=1\\2\"", "GET /a%0Ab%00%7F%E4%B8%AD%FF", "GET /static", "GET /static/", "POST /static/app.js",
		"PUT /static/app.js", "GET /robots.txt/", "HEAD /robots.txt", "HEAD /", "HEAD /nothing", "GET /api", "GET /api/v1", "GET /api/v1/", "GET /api/v1/zk", "GET /api/oidc", "GET /api/oidc/", "GET /.well-known", "GET /.well-known/openid-configuration/",
		"GET /user/SYSOP/favorites", "GET /board/SYSOP/articles", "GET /user", "GET /user/", "GET /user/a%2Fb/changeemail", "GET /%2e%2e/%2e%2e/secret.txt", "GET /..%2f..%2fsecret.txt", "GET /?", "GET /a+b%2Bc", "OPTIONS /", "OPTIONS /a%2Fb/%0A", "OPTIONS /no/such/",
	)
	for _, prefix := range []string{"/api", "https://evil.example/", "//evil.example", "a b", "/x/../y", "\\evil"} {
		requests = append(requests, &rustRequest{Line: "GET /version/", Headers: []string{"X-Forwarded-Prefix: " + prefix}}, &rustRequest{Line: "GET /api/version/?q", Headers: []string{"X-Forwarded-Prefix: " + prefix}})
	}
	requests = append(requests, &rustRequest{Raw: []byte("POST /api/account/login HTTP/1.1\r\nHost: a.example\r\nContent-Type: application/json\r\nContent-Length: 20\r\nConnection: close\r\n\r\n{}"), Ends: true})
	return append(requests, rustRaw(
		"GET /api/version HTTP/1.1\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.1\r\nHost: a.example\r\nHost: b.example\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.1\r\nHost: a b\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.1\r\nHost: \r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.0\r\n\r\n",
		"GET /api/version HTTP/1.0\r\nHost: a.example\r\n\r\n",
		"GET http://other.example/api/version HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET /api/board/中?文 HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET http://other.example/api/version/ HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET http://other.example/api/version HTTP/1.1\r\nHost: a.example\r\nOrigin: http://other.example\r\nConnection: close\r\n\r\n",
		"GET http://other.example/api/version HTTP/1.1\r\nHost: a.example\r\nOrigin: http://a.example.x\r\nConnection: close\r\n\r\n",
		"OPTIONS * HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET * HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET api/version HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET  HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/3.0\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.1\r\nHost: a.example\r\nBad Header: x\r\nConnection: close\r\n\r\n",
		"GET /api/version HTTP/1.1\r\nHost: a.example\r\nX: a\x00b\r\nConnection: close\r\n\r\n",
		"POST /api/account/login HTTP/1.1\r\nHost: a.example\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n2\r\n{}\r\n0\r\n\r\n",
		"POST /api/account/login HTTP/1.1\r\nHost: a.example\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n2\r\n{}\r\nzz\r\n\r\n",
		"POST /api/client/register HTTP/1.1\r\nHost: a.example\r\nX-Forwarded-For: \xff\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
		"POST /api/account/login HTTP/1.1\r\nHost: a.example\r\nContent-Length: 2\r\nContent-Length: 3\r\nConnection: close\r\n\r\n{} ",
		"POST /api/account/login HTTP/1.1\r\nHost: a.example\r\nContent-Length: -2\r\nConnection: close\r\n\r\n{} ",
		"CONNECT /api/version HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"CONNECT other.example:443 HTTP/1.1\r\nHost: other.example:443\r\nConnection: close\r\n\r\n",
		"CONNECT /api/version HTTP/1.1\r\nConnection: close\r\n\r\n",
		"CONNECT other.example:443 HTTP/1.1\r\nConnection: close\r\n\r\n",
		"CONNECT /api/version HTTP/1.1\r\nOrigin: http://evil.example\r\nConnection: close\r\n\r\n",
		"GET http://user:pass@other.example/api/version HTTP/1.1\r\nHost: a.example\r\nOrigin: http://other.example\r\nConnection: close\r\n\r\n",
		"GET http://user:pass@other.example/api/version HTTP/1.1\r\nHost: a.example\r\nOrigin: http://user:pass@other.example\r\nConnection: close\r\n\r\n",
		"GET http://user:pass@other.example/api/version HTTP/1.1\r\nHost: a.example\r\nOrigin: http://a.example.x\r\nConnection: close\r\n\r\n",
		"GET http://user:pass@other.example/api/version/ HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
		"GET http://user:pass@other.example/api/version?a=b HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\n\r\n",
	)...)
}

// rustEncodingRequests have a Transfer-Encoding.
func rustEncodingRequests() (requests []*rustRequest) {
	for _, lines := range [][]string{
		{"chunked"}, {"CHUNKED"}, {" Chunked\t"}, {"gzip, chunked"}, {"chunked, chunked"}, {"identity, chunked"}, {"chunked,chunked"}, {",chunked"}, {"chunked", "chunked"}, {"gzip", "chunked"},
		{"identity"}, {""}, {"gzip"}, {"xchunked"}, {"chunked;q=1"}, {"chunked, gzip"}, {"chunked,"}, {"chunked", "identity"},
	} {
		head := "POST /api/client/register%s HTTP/1.1\r\n%sContent-Type: application/json\r\nConnection: close\r\n"
		for _, line := range lines {
			head += "Transfer-Encoding: " + line + "\r\n"
		}
		body := "\r\n2\r\n{}\r\n0\r\n\r\n"
		requests = append(
			requests,
			rustRaw(
				fmt.Sprintf(head, "", "Host: a.example\r\n")+body,
				fmt.Sprintf(head, "", "")+body,
				fmt.Sprintf(head, "", "Host: a.example\r\nHost: a.example\r\n")+body,
				fmt.Sprintf(head, "%zz", "Host: a.example\r\n")+body,
				fmt.Sprintf(head, "", "Host: a.example\r\n")+"Content-Length: 2\r\n"+body,
			)...,
		)
	}
	return append(requests, rustRaw("OPTIONS * HTTP/1.1\r\nHost: a.example\r\nTransfer-Encoding: gzip, chunked\r\nConnection: close\r\n\r\n0\r\n\r\n")...)
}

func rustOriginRequests() (requests []*rustRequest) {
	lines := []string{
		"GET /api/version", "GET /", "GET /no/such", "GET /api/version/", "POST /api/account/login", "OPTIONS /api/account/login", "OPTIONS /no/such", "GET /static/app.js", "GET /static/nothing",
		"GET /.well-known/openid-configuration", "GET /api/oidc/userinfo", "GET /api/oidc/authorize/callback?id=x", "POST /api/oidc/oauth/token", "OPTIONS /api/oidc/oauth/token", "OPTIONS /.well-known/openid-configuration", "GET /api/v1/zk/smt-root/status",
	}
	for _, line := range lines {
		for _, headers := range [][]string{
			{"Origin: http://a.example"}, {"Origin: https://b.example:8443"}, {"Origin: https://B.example:8443"}, {"Origin: http://evil.example"}, {"Origin: null"}, {"Origin: http://" + rustHost}, {"Origin: http://" + rustHost + ".evil"}, {"Origin: http://" + rustHost + "0"}, {"Origin: http://" + rustHost + "@evil"}, {"Origin: "},
			{"Origin: http://a.example", "Access-Control-Request-Method: POST", "Access-Control-Request-Headers: content-type"},
			{"Origin: http://evil.example", "Access-Control-Request-Method: POST"},
			{"Access-Control-Request-Method: POST"},
			{"Origin: http://a.example", "Origin: http://evil.example"},
		} {
			requests = append(requests, &rustRequest{Line: line, Headers: headers})
		}
	}
	return requests
}

// rustProxyRequests register a client, which only a local client may do.
func rustProxyRequests() (requests []*rustRequest) {
	for _, headers := range [][]string{
		{}, {"X-Forwarded-For: 203.0.113.8"}, {"X-Forwarded-For: 127.0.0.1"}, {"X-Forwarded-For: 127.0.0.1, 203.0.113.8"}, {"X-Forwarded-For: 203.0.113.8, 127.0.0.1"}, {"X-Forwarded-For: localhost"}, {"X-Forwarded-For: ::ffff:127.0.0.1"},
		{"X-Forwarded-For: 127.0.0.1", "X-Forwarded-For: 203.0.113.8"}, {"X-Forwarded-For: 203.0.113.8", "X-Forwarded-For: 127.0.0.1"}, {"X-Real-IP: 203.0.113.8"}, {"X-Real-IP: 127.0.0.1"}, {"X-Real-Ip: 203.0.113.8", "X-Forwarded-For: x"},
		{"x-forwarded-for: 203.0.113.8"}, {"X-Forwarded-For: 2001:DB8::1"}, {"Forwarded: for=203.0.113.8"}, {"X-Forwarded-For: 203.0.113.8 \t"},
	} {
		headers = append(headers, "Content-Type: application/json")
		requests = append(requests, &rustRequest{Line: "POST /api/client/register", Headers: headers, Body: `{"client_id":"test-proxies","client_type":"app"}`})
	}
	return requests
}

// rustLimitedRequests use up the limit of an ip with every route, and ask the others next.
func rustLimitedRequests() (requests []*rustRequest) {
	n := 0
	post := func(ip string, path string) *rustRequest {
		method, _, _ := strings.Cut(path, " ")
		request := &rustRequest{Line: path, Headers: []string{"X-Forwarded-For: " + ip}}
		if method == "POST" {
			request.Headers = append(request.Headers, "Content-Type: application/json")
			request.Body = "{}"
		}
		return request
	}
	for _, prefix := range []string{withPrefix(""), withV1Prefix("")} {
		limited := []string{"POST " + prefix + api.ATTEMPT_REGISTER_USER_R, "GET " + prefix + api.REGISTER_USER_R, "POST " + prefix + api.ATTEMPT_LOGIN_R, "POST " + prefix + api.LOGIN_R}
		others := []string{"POST " + prefix + api.REGISTER_CLIENT_R, "POST " + prefix + api.LOGOUT_R, "POST " + prefix + api.REFRESH_R, "HEAD " + prefix + api.REGISTER_USER_R, "GET " + prefix + api.LOGIN_R, "OPTIONS " + prefix + api.LOGIN_R}
		for i, path := range limited {
			n++
			ip := fmt.Sprintf("198.51.100.%d", n)
			for range rustLimit + 1 {
				requests = append(requests, post(ip, path))
			}
			requests = append(requests, post(ip, limited[(i+1)%len(limited)]), post("1.1.1.1, "+ip, path), post("203.0.113.1", path))
			for _, other := range others {
				requests = append(requests, post(ip, other))
			}
		}
	}
	return requests
}

func rustZkRequests() (requests []*rustRequest) {
	for _, prefix := range []string{"", withV1ZKPrefix("")} {
		for _, line := range []string{"POST /challenge", "GET /challenge/some%2Fchallenge", "GET /challenge/x?a=b", "GET /smt-root/status", "GET /issuer-cert/status", "POST /link-verify"} {
			method, path, _ := strings.Cut(line, " ")
			request := &rustRequest{Line: method + " " + prefix + path}
			if method == "POST" {
				request.Headers = []string{"Content-Type: application/json"}
				request.Body = `{"a":1}`
			}
			withToken, withOrigin, withBadToken := *request, *request, *request
			withToken.Headers = append([]string{"Authorization: Bearer " + rustToken, "X-Forwarded-For: 203.0.113.8"}, request.Headers...)
			withOrigin.Headers = append([]string{"Authorization: Bearer " + rustToken, "Origin: http://a.example"}, request.Headers...)
			withBadToken.Headers = append([]string{"Authorization: Bearer x"}, request.Headers...)
			requests = append(requests, request, &withToken, &withOrigin, &withBadToken)
		}
	}
	return requests
}

// rustUserRequests ask what a user gets, unlike a guest.
func rustUserRequests(routes gin.RoutesInfo) (requests []*rustRequest) {
	for _, each := range routes {
		if each.Method == "GET" && strings.HasPrefix(each.Path, "/api/") && !strings.HasPrefix(each.Path, "/api/oidc") && !strings.Contains(each.Path, "/zk/") {
			requests = append(requests, &rustRequest{Line: "GET " + rustConcretePath(each.Path), Headers: []string{"Authorization: Bearer " + rustToken}})
		}
	}
	slices.SortFunc(requests, func(a, b *rustRequest) int { return strings.Compare(a.Line, b.Line) })
	return requests
}

// rustByteRequests have every byte in the path and in the query.
func rustByteRequests() (requests []*rustRequest) {
	for _, format := range []string{"/x%cy", "/x?%cy"} {
		format = strings.Replace(format, "%c", "%s", 1)
		for i := range 256 {
			target := fmt.Sprintf(format, string([]byte{byte(i)}))
			requests = append(requests, &rustRequest{Raw: []byte("GET " + target + " HTTP/1.1\r\nHost: " + rustHost + "\r\nConnection: close\r\n\r\n")})
		}
	}
	return requests
}

// TestRustRequests writes what the routers answer over TCP.
func TestRustRequests(t *testing.T) {
	rustSetup(t)
	output := &rustBuffer{}
	originWriter := gin.DefaultWriter
	gin.DefaultWriter = output
	defer func() { gin.DefaultWriter = originWriter }()

	directory, err := filepath.EvalSymlinks(t.TempDir())
	require.NoError(t, err)
	types.STATIC_DIR = filepath.Join(directory, "www", "site")
	files := rustTree()
	rustMakeTree(t, directory, files)
	defer rustOpenTree(directory, files)

	upstream := ""
	verifier := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		upstream = fmt.Sprintf("%s %s user=%s for=%s authorization=%q %s", r.Method, r.URL, r.Header.Get(types.ZK_USER_ID_KEY), r.Header.Get("X-Forwarded-For"), r.Header.Get("Authorization"), body)
		w.Header().Set("X-Frame-Options", "DENY")
		w.Header().Set("Vary", "Accept")
		w.Header().Set("X-Verifier", "yes")
		w.Header().Set("Access-Control-Allow-Origin", "http://verifier.example")
		w.Header().Set("Content-Type", "application/json")
		_, _ = io.WriteString(w, `{"verified":false}`)
	}))
	defer verifier.Close()
	types.ZK_PREFIX = verifier.URL

	answers := rustAnswers{}
	groups := []*rustGroup{}
	rustEachMode(t, func(mode string, router *gin.Engine) {
		require.NoError(t, schema.RustEmptyDatabases())
		token := ""
		add := func(name string, requests []*rustRequest) {
			groups = append(groups, &rustGroup{mode, name, requests})
		}
		start := len(groups)
		add("routes", rustRouteRequests(router.Routes()))
		add("paths", rustPathRequests())
		add("encodings", rustEncodingRequests())
		add("origins", rustOriginRequests())
		add("proxies", rustProxyRequests())
		add("static", rustStaticRequests())
		if mode == rustCore {
			token, err = api.RustLogIn()
			require.NoError(t, err)
			add("zk", rustZkRequests())
			add("user", rustUserRequests(router.Routes()))
			add("limits", rustLimitedRequests())
			add("bytes", rustByteRequests())
		}
		server := httptest.NewServer(router)
		defer server.Close()
		for _, group := range groups[start:] {
			limit := types.AUTH_RATE_LIMIT_PER_IP
			if group.Name == "limits" {
				types.AUTH_RATE_LIMIT_PER_IP = rustLimit
			}
			output.take()
			for _, each := range group.Requests {
				upstream = ""
				answer := rustSend(t, strings.TrimPrefix(server.URL, "http://"), each.method(), each.bytes(token), each.Ends)
				if answer == nil {
					each.Answer = -1
				} else {
					each.Answer = answers.index(answer)
				}
				each.Log = rustLogTime.ReplaceAllString(output.take(), "$1 |")
				each.Upstream = upstream
			}
			types.AUTH_RATE_LIMIT_PER_IP = limit
		}
	})
	rustWrite(t, "requests.json", map[string]any{"files": files, "answers": answers, "groups": groups})
}
