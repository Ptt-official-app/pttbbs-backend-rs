package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math/rand"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

// rustMatch is what an engine does with the first lines of a request.
type rustMatch struct {
	Mode   string `json:"mode"`
	Line   string `json:"line"`
	Prefix string `json:"prefix,omitempty"`
	// Refused is set where net/http answers with 400 itself.
	Refused  bool        `json:"refused,omitempty"`
	Status   int         `json:"status,omitempty"`
	Location string      `json:"location,omitempty"`
	Body     string      `json:"body,omitempty"`
	Route    string      `json:"route,omitempty"`
	Params   [][2]string `json:"params,omitempty"`
}

// rustRecorder returns an engine with the same routes, whose handlers write down what they get.
func rustRecorder(routes gin.RoutesInfo, match **rustMatch) *gin.Engine {
	router := gin.New()
	handler := func(c *gin.Context) {
		(*match).Route = c.FullPath()
		for _, each := range c.Params {
			(*match).Params = append((*match).Params, [2]string{each.Key, each.Value})
		}
	}
	for _, each := range routes {
		router.Handle(each.Method, each.Path, handler)
	}
	router.NoRoute(handler)
	return router
}

func rustPick(random *rand.Rand, values ...string) string {
	return values[random.Intn(len(values))]
}

func rustRandomPath(random *rand.Rand, routes gin.RoutesInfo) string {
	segments := strings.Split(routes[random.Intn(len(routes))].Path, "/")
	for i, segment := range segments {
		if strings.HasPrefix(segment, "*") {
			segment = rustPick(random, "", "a", "a/b", "a/", "/", "a//b", "a%2Fb", "..", "keys")
		} else if strings.HasPrefix(segment, ":") {
			segment = rustPick(random, "a", "WhoAmI", "me", "popular", "", "a%2Fb", "%2F", "a%20b", "%E4%B8%AD", "%zz", "%", "%00", "a+b", "..", ".", "*x", ":x", "%3Fx", "a;b", "ARTICLES", "1")
		} else if random.Intn(12) == 0 {
			segment = rustPick(random, strings.ToUpper(segment), segment+"x", segment[:len(segment)/2], "", "x", "..", strings.Replace(segment, "o", "%6F", 1), segment+"%2F")
		}
		segments[i] = segment
	}
	path := strings.Join(segments, "/")
	switch random.Intn(9) {
	case 0:
		path += "/"
	case 1:
		path = strings.TrimSuffix(path, "/")
	case 2:
		path = path[:random.Intn(len(path)+1)]
	case 3:
		at := random.Intn(len(path) + 1)
		path = path[:at] + rustPick(random, "/", "x", "%2F", "/.", "/../", "//") + path[at:]
	}
	if path == "" {
		path = "/"
	}
	return path
}

// TestRustMatching writes what random paths match. RUST_CASES is the number for each mode.
func TestRustMatching(t *testing.T) {
	number, err := strconv.Atoi(os.Getenv("RUST_CASES"))
	require.NoError(t, err)
	seed, err := strconv.ParseInt(os.Getenv("RUST_CASES_SEED"), 10, 64)
	require.NoError(t, err)
	rustSetup(t)
	random := rand.New(rand.NewSource(seed))

	file, err := os.Create(filepath.Join(os.Getenv("RUST_FIXTURES_DIR"), "matching.jsonl"))
	require.NoError(t, err)
	defer file.Close()
	out := bufio.NewWriter(file)
	defer out.Flush()
	encoder := json.NewEncoder(out)
	encoder.SetEscapeHTML(false)
	rustEachMode(t, func(mode string, router *gin.Engine) {
		routes := router.Routes()
		var match *rustMatch
		engine := rustRecorder(routes, &match)
		for range number {
			path := rustRandomPath(random, routes)
			method := rustPick(random, "GET", "GET", "GET", "GET", "POST", "POST", "HEAD", "OPTIONS", "PUT")
			query := rustPick(random, "", "", "", "", "?a=b", "?", "?a=/../b", "?//x", "?%zz", "?a?b")
			match = &rustMatch{Mode: mode, Line: method + " " + path + query}
			if random.Intn(8) == 0 {
				match.Prefix = rustPick(random, "/api", "api/", "/a b", "//evil.example", "/", "/../x", "/a//b/", "https://evil.example", "a\\b", ".")
			}
			text := fmt.Sprintf("%s HTTP/1.1\r\nHost: backend.example\r\nX-Forwarded-Prefix: %s\r\n\r\n", match.Line, match.Prefix)
			request, err := http.ReadRequest(bufio.NewReader(strings.NewReader(text)))
			if err != nil {
				match.Refused = true
			} else {
				if match.Prefix == "" {
					request.Header.Del("X-Forwarded-Prefix")
				}
				recorder := httptest.NewRecorder()
				engine.ServeHTTP(recorder, request)
				if match.Location = recorder.Header().Get("Location"); match.Location != "" {
					match.Status = recorder.Code
					match.Body = recorder.Body.String()
				}
			}
			require.NoError(t, encoder.Encode(match))
		}
	})
}
