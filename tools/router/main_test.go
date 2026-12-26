package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend/api"
	"github.com/Ptt-official-app/pttbbs-backend/boardd"
	"github.com/Ptt-official-app/pttbbs-backend/mand"
	"github.com/Ptt-official-app/pttbbs-backend/mockhttp"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/Ptt-official-app/pttbbs-backend/utils"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

const (
	rustCore     = "core"
	rustAllGuest = "all guest"
)

func rustWrite(t *testing.T, name string, value any) {
	file, err := os.Create(filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), name))
	require.NoError(t, err)
	defer file.Close()
	encoder := json.NewEncoder(file)
	encoder.SetEscapeHTML(false)
	require.NoError(t, encoder.Encode(value))
}

// rustSetup has the mocks of the Go tests. Unlike in those, cookies are set and remote addresses
// are checked.
func rustSetup(t *testing.T) {
	gin.SetMode(gin.ReleaseMode)
	types.SetIsTest("api")
	types.SERVICE_MODE = types.PRODUCTION
	mockhttp.SetIsTest()
	utils.SetIsTest()
	boardd.SetIsTest()
	mand.SetIsTest()
	require.NoError(t, schema.ConnectRustSlot())
	require.NoError(t, schema.RustEmptyDatabases())
	types.AUTH_RATE_LIMIT_PER_IP = 1000000
	// Nobody listens there.
	types.EMAIL_SERVER = "127.0.0.1:1"
	t.Cleanup(func() {
		require.NoError(t, schema.RustEmptyDatabases())
		mand.UnsetIsTest()
		boardd.UnsetIsTest()
		utils.UnsetIsTest()
		mockhttp.UnsetIsTest()
		types.UnsetIsTest("api")
	})
}

// rustEachMode builds the router of every mode in turn.
func rustEachMode(t *testing.T, body func(mode string, router *gin.Engine)) {
	for _, mode := range []string{rustCore, rustAllGuest} {
		api.RustSetAllGuest(mode == rustAllGuest)
		types.ALLOW_ORIGINS = []string{"*"}
		if mode == rustCore {
			types.ALLOW_ORIGINS = []string{"http://a.example", "https://B.example:8443"}
		}
		router, err := initGin()
		require.NoError(t, err)
		body(mode, router)
	}
	api.RustSetAllGuest(false)
}

type rustRoute struct {
	Method  string `json:"method"`
	Path    string `json:"path"`
	Handler string `json:"handler"`
}

// TestRustRoutes writes the routes of both modes, sorted.
func TestRustRoutes(t *testing.T) {
	rustSetup(t)
	routes := map[string][]rustRoute{}
	rustEachMode(t, func(mode string, router *gin.Engine) {
		for _, each := range router.Routes() {
			routes[mode] = append(routes[mode], rustRoute{each.Method, each.Path, filepath.Base(each.Handler)})
		}
		slices.SortFunc(routes[mode], func(a, b rustRoute) int {
			return strings.Compare(a.Path+" "+a.Method, b.Path+" "+b.Method)
		})
	})
	rustWrite(t, "routes.json", routes)
}

type rustAddresses struct {
	TrustedProxies []string `json:"trusted_proxies"`
	RemoteAddr     string   `json:"remote_addr"`
	// ClientIPs has one for each of the headers.
	ClientIPs []string `json:"client_ips"`
}

// TestRustClientIPs writes the client ip for lists of proxies, peers and headers, and which lists
// are refused.
func TestRustClientIPs(t *testing.T) {
	rustSetup(t)
	origin := types.TRUSTED_PROXIES
	defer func() { types.TRUSTED_PROXIES = origin }()

	lists := [][]string{
		{"127.0.0.1", "::1"},
		{},
		{""},
		{" 127.0.0.1 ", "", " "},
		{"0.0.0.0/0"},
		{"::/0"},
		{"0.0.0.0/0", "::/0"},
		{"10.0.0.0/8", "127.0.0.1/32", "2001:db8::/32"},
		{"10.1.2.3/8"},
		{"::ffff:127.0.0.1"},
		{"::ffff:10.0.0.0/104"},
		{"::ffff:0:0/96"},
		{"::ffff:0:0/90"},
		{"10.0.0.0/08"},
	}
	peers := []string{
		"127.0.0.1:1234", "[::1]:1234", "[::ffff:127.0.0.1]:1234", "[::ffff:10.0.0.9]:1", "10.0.0.9:1", "203.0.113.7:1234",
		"[2001:db8::1]:1", "[2001:DB8:0:0:1::1]:1", "[fe80::1%5]:1", "[::127.0.0.1]:1", "[1:0:0:2:0:0:0:3]:1",
	}
	forwarded := func(values ...string) (headers [][2]string) {
		headers = [][2]string{}
		for _, each := range values {
			headers = append(headers, [2]string{"X-Forwarded-For", each})
		}
		return headers
	}
	headers := [][][2]string{
		forwarded(),
		forwarded("203.0.113.8"),
		forwarded("198.51.100.1, 203.0.113.8"),
		forwarded("203.0.113.8, 127.0.0.1"),
		forwarded("198.51.100.1, 203.0.113.8, 10.0.0.1, 127.0.0.1"),
		forwarded("127.0.0.1"),
		forwarded("10.0.0.1, 127.0.0.1"),
		forwarded("127.0.0.1, 203.0.113.8"),
		forwarded("localhost"),
		forwarded("203.0.113.8:80"),
		forwarded("203.0.113.8, x"),
		forwarded("x, 203.0.113.8"),
		forwarded("x, 127.0.0.1"),
		forwarded("203.0.113.8,"),
		forwarded(",203.0.113.8"),
		forwarded(", 127.0.0.1"),
		forwarded(""),
		forwarded(" "),
		forwarded("  203.0.113.8\t"),
		forwarded("\u00a0203.0.113.8\u3000"),
		forwarded("203.0.113.08"),
		forwarded("203.0.113"),
		forwarded("0x7f.0.0.1"),
		forwarded("256.0.0.1"),
		forwarded("::ffff:127.0.0.1"),
		forwarded("1.1.1.1, ::ffff:127.0.0.1"),
		forwarded("1.1.1.1, ::ffff:7f00:1, ::1"),
		forwarded("::FFFF:203.0.113.8"),
		forwarded("::ffff:cb00:7108"),
		forwarded("2001:DB8::0001"),
		forwarded("2001:db8:1::1, 2001:db8::2"),
		forwarded("[2001:db8::1]"),
		forwarded("fe80::1%eth0"),
		forwarded("1:2:3:4:5:6:7::"),
		forwarded("::2:3:4:5:6:7:8"),
		forwarded("1:2:3:4:5:6:7:8:9"),
		forwarded("1:2:3:4:5:6:1.2.3.4"),
		forwarded("12345::1"),
		forwarded("::1"),
		forwarded("203.0.113.8", "198.51.100.1"),
		forwarded("203.0.113.8", "127.0.0.1"),
		forwarded("127.0.0.1", "x"),
		forwarded("203.0.113.8", ""),
		forwarded("", "203.0.113.8"),
		{{"X-Real-IP", "203.0.113.9"}},
		{{"X-Real-IP", "203.0.113.9, 127.0.0.1"}},
		{{"X-Real-IP", "203.0.113.9"}, {"X-Real-IP", "198.51.100.1"}},
		{{"X-Real-IP", "x"}},
		{{"X-Forwarded-For", "x"}, {"X-Real-IP", "203.0.113.9"}},
		{{"X-Forwarded-For", "203.0.113.8"}, {"X-Real-IP", "203.0.113.9"}},
		{{"X-Real-IP", "203.0.113.9"}, {"X-Forwarded-For", "127.0.0.1"}},
		{{"X-Forwarded-For", ""}, {"X-Real-IP", "127.0.0.1"}},
		{{"Forwarded", "for=203.0.113.8"}},
		{{"CF-Connecting-IP", "203.0.113.8"}, {"True-Client-IP", "203.0.113.8"}, {"X-Appengine-Remote-Addr", "203.0.113.8"}},
	}
	addresses := []*rustAddresses{}
	for _, list := range lists {
		types.TRUSTED_PROXIES = list
		router, err := newGinEngine()
		require.NoError(t, err, list)
		clientIP := ""
		router.GET("/ip", func(c *gin.Context) { clientIP = c.ClientIP() })
		for _, peer := range peers {
			answers := &rustAddresses{list, peer, []string{}}
			addresses = append(addresses, answers)
			for _, header := range headers {
				request := httptest.NewRequest(http.MethodGet, "/ip", nil)
				request.RemoteAddr = peer
				for _, each := range header {
					request.Header.Add(each[0], each[1])
				}
				router.ServeHTTP(httptest.NewRecorder(), request)
				answers.ClientIPs = append(answers.ClientIPs, clientIP)
			}
		}
	}

	refused := map[string]string{}
	accepted := []string{}
	for _, each := range []string{
		"not-an-ip", "127.0.0.1:80", "127.0.0.01", "127.0.0", "localhost", "10.0.0.0/33", "10.0.0.0/", "10.0.0.0/-1", "10.0.0.0/+8", "10.0.0.0/8 ", "10.0.0.0/8/8", "/8",
		"10.0.0/8", "::/129", "::1%eth0", "fe80::%eth0/64", "[::1]", "10.0.0.0/ 8", "10.0.0.0/255.0.0.0", "10.0.0.0/99999999999999999999", "*", "::ffff:1.2.3.4/129", "10.0.0.0/008", "::/0", "::ffff:1.2.3.4/128",
	} {
		types.TRUSTED_PROXIES = []string{"127.0.0.1", each}
		if _, err := newGinEngine(); err != nil {
			refused[each] = err.Error()
		} else {
			accepted = append(accepted, each)
		}
	}
	rustWrite(t, "client_ips.json", map[string]any{"headers": headers, "addresses": addresses, "refused": refused, "accepted": accepted})
}

type rustAnswer struct {
	Status  int         `json:"status"`
	Headers [][2]string `json:"headers"`
	Body    string      `json:"body"`
}

// rustAnswers has every answer once.
type rustAnswers []*rustAnswer

func (answers *rustAnswers) index(answer *rustAnswer) int {
	index := slices.IndexFunc(*answers, func(each *rustAnswer) bool { return reflect.DeepEqual(each, answer) })
	if index == -1 {
		index = len(*answers)
		*answers = append(*answers, answer)
	}
	return index
}

type rustOrigin struct {
	Method string `json:"method"`
	Host   string `json:"host"`
	Target string `json:"target"`
	// Origins has the values of the header.
	Origins []string `json:"origins"`
}

type rustCORS struct {
	AllowOrigins []string `json:"allow_origins"`
	Panic        string   `json:"panic"`
	// Answers has the index of one for each of the requests.
	Answers []int `json:"answers"`
}

// TestRustCORS writes the answers of an engine with one route, for values of ALLOW_ORIGINS.
func TestRustCORS(t *testing.T) {
	rustSetup(t)
	origin := types.ALLOW_ORIGINS
	defer func() { types.ALLOW_ORIGINS = origin }()

	requests := []*rustOrigin{}
	for _, method := range []string{"GET", "POST", "OPTIONS", "HEAD", "PUT"} {
		for _, origins := range [][]string{
			{}, {""}, {"http://a.example"}, {"https://a.example"}, {"http://b.example"}, {"http://A.example"}, {"null"}, {"*"}, {"http://x.a.example"}, {"http://*.a.example"}, {"http://a.example/"},
			{"http://a.example", "http://b.example"}, {"http://b.example", "http://a.example"}, {"http://backend.example:3457"}, {"https://backend.example:3457"}, {"http://backend.example"}, {"http://backend.example:3457.evil"}, {"http://backend.example:34570"}, {"http://backend.example:3457@evil"}, {"http://12.example"}, {"http://١٢.example"}, {"http://k.example"}, {"http://K.example"}, {"http://é.example"}, {"http://a.example.evil.example"},
		} {
			requests = append(requests, &rustOrigin{Method: method, Host: "backend.example:3457", Target: "/x", Origins: origins})
		}
	}
	requests = append(
		requests,
		&rustOrigin{Method: "GET", Host: "a.example", Target: "http://b.example/x", Origins: []string{"http://b.example"}},
		&rustOrigin{Method: "GET", Host: "b.example", Target: "http://c.example/x", Origins: []string{"http://b.example"}},
		&rustOrigin{Method: "GET", Host: "a.example", Target: "http://user:pass@b.example/x", Origins: []string{"http://b.example"}},
		&rustOrigin{Method: "GET", Host: "", Target: "/x", Origins: []string{"http://"}},
		&rustOrigin{Method: "GET", Host: "a.example", Target: "/x/", Origins: []string{"http://b.example"}},
	)

	answers := rustAnswers{}
	all := []*rustCORS{}
	for _, list := range [][]string{
		{}, {"*"}, {"http://a.example"}, {"http://a.example", "https://b.example"}, {"http://a.example", "*"}, {"*", "*"},
		{" HTTP://A.Example "}, {"http://*.a.example"}, {"*.a.example"}, {"http://a.example/"}, {"http://"}, {"http://a.example", "http://a.example"},
		{""}, {"a.example"}, {"*", "a.example"}, {"http://a.example", "null"}, {"ftp://a.example"}, {"file://"}, {"chrome-extension://x"},
		{`/^https?://a\.example$/`}, {`/http://a.example/i`}, {`/https://[a-c]\.example/x`}, {`/a.example/`}, {`/http://(/`}, {"http://b.example", `/http://(/`}, {`/^http://A\.example/`}, {"//"}, {"/http://a.example"}, {`/http://\d+\.example$/`}, {`/^http://\w+\.example$/`}, {`/^http://.\.example$/`}, {`/^http://[^a]\.example$/`}, {`/^http://\W\.example$/`}, {`/^http://(?i:k)\.example$/`}, {`/^http://\pL\.example$/`}, {`/^http://\b.*\b\.example$/`}, {`/^http://[[:alpha:]]\.example$/`}, {`/^http://é\.example$/`}, {`/^http://\s*k\s*\.example$/`},
	} {
		types.ALLOW_ORIGINS = list
		cors := &rustCORS{AllowOrigins: list, Answers: []int{}}
		all = append(all, cors)
		router, err := newGinEngine()
		require.NoError(t, err)
		func() {
			defer func() {
				if reason := recover(); reason != nil {
					cors.Panic = reason.(string)
				}
			}()
			initGinCORS(router)
		}()
		if cors.Panic != "" {
			continue
		}
		router.GET("/x", func(c *gin.Context) { c.String(200, "ok") })
		router.POST("/x", func(c *gin.Context) { panic("a test") })
		router.OPTIONS("/*path", func(c *gin.Context) { c.String(200, "options") })
		router.NoRoute(func(c *gin.Context) { c.String(200, "no route") })
		for _, each := range requests {
			request := httptest.NewRequest(each.Method, each.Target, nil)
			if strings.HasPrefix(each.Target, "/") {
				request.Host = each.Host
			}
			request.Header["Origin"] = each.Origins
			recorder := httptest.NewRecorder()
			router.ServeHTTP(recorder, request)
			response := recorder.Result()
			answer := &rustAnswer{response.StatusCode, rustHeaders(response.Header), recorder.Body.String()}
			cors.Answers = append(cors.Answers, answers.index(answer))
		}
	}
	rustWrite(t, "cors.json", map[string]any{"requests": requests, "answers": answers, "lists": all})
}

// rustHeaders leaves out what belongs to the connection.
func rustHeaders(header http.Header) (headers [][2]string) {
	headers = [][2]string{}
	for name, values := range header {
		if name == "Date" || name == "Connection" {
			continue
		}
		for _, value := range values {
			headers = append(headers, [2]string{strings.ToLower(name), value})
		}
	}
	slices.SortStableFunc(headers, func(a, b [2]string) int { return strings.Compare(a[0], b[0]) })
	return headers
}
