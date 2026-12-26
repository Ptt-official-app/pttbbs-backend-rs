package api

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/oidcop"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
	"github.com/stretchr/testify/require"
	"go.mongodb.org/mongo-driver/bson"
)

// WrapperParams and WrapperPath are also declared in src/api/go_wrappers_test.rs. Their names are in
// the error texts.
type WrapperParams struct {
	Act  string   `json:"act" form:"act"`
	To   string   `json:"to" form:"to"`
	Max  int      `json:"max" form:"max"`
	Name string   `json:"name" form:"name" binding:"required"`
	IDs  []string `json:"ids" form:"ids"`
}

type WrapperPath struct {
	BID string `uri:"bid" binding:"required"`
	N   int    `uri:"n"`
}

type wrapperResult struct {
	RemoteAddr string         `json:"remote_addr"`
	UserID     bbs.UUserID    `json:"user_id"`
	IsOver18   bool           `json:"over18"`
	Params     *WrapperParams `json:"params"`
	Path       *WrapperPath   `json:"path"`
}

type rustWrapperCase struct {
	Wrapper    string      `json:"wrapper"`
	Route      string      `json:"route"`
	Method     string      `json:"method"`
	Target     string      `json:"target"`
	RemoteAddr string      `json:"remote_addr"`
	Mode       string      `json:"mode"`
	Headers    [][2]string `json:"headers"`
	Body       []byte      `json:"body"`

	Status          int         `json:"status"`
	ResponseHeaders [][2]string `json:"response_headers"`
	ResponseBody    string      `json:"response_body"`
	// Visits has the actions that the request has stored.
	Visits []string `json:"visits"`
}

const (
	rustCSRFToken        = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiIiLCJleHAiOjEwNTk3MjIyMzQwLCJzdWIiOiIifQ.4Wr9FuxAve-kiHgt51-u4ewtI5CIkRk9tQQXbE5C8HU"
	rustExpiredCSRFToken = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiIiLCJleHAiOjk0OTM0MjI4MTIsInN1YiI6IlNZU09QMiJ9.VbixNBxg4h5FCyTmvhtVzBJ4HsE5_va-MPZzR8TLaY8"
)

var errRust = errors.New(`some "error" <&> 中文`)

// rustAct does what the client asks for, so that one handler shows every kind of result.
func rustAct(params *WrapperParams, c *gin.Context, result any) (any, int, error) {
	act, isNil := strings.CutPrefix(params.Act, "nil:")
	switch act {
	case "":
		return result, 200, nil
	case "null":
		return nil, 200, nil
	case "error with 200":
		return nil, 200, errRust
	case "cookies":
		setCookie(c, "token", "a b?&=%中", 90*time.Second, true)
		setCookie(c, "csrftoken", "x", 1500*time.Millisecond, false)
		removeCookie(c, "over18", true)
		return result, 200, nil
	case "cookies and error":
		setCookie(c, "token", "x", 90*time.Second, true)
		return nil, 403, errRust
	}
	statusCode, err := strconv.Atoi(act)
	if err != nil {
		return nil, 400, err
	}
	if isNil {
		return nil, statusCode, nil
	}
	return nil, statusCode, errRust
}

func rustHandler(remoteAddr string, user *UserInfo, params any, c *gin.Context) (any, int, error) {
	return rustPathHandler(remoteAddr, user, params, nil, c)
}

func rustPathHandler(remoteAddr string, user *UserInfo, params any, path any, c *gin.Context) (any, int, error) {
	theParams := params.(*WrapperParams)
	thePath, _ := path.(*WrapperPath)
	return rustAct(theParams, c, &wrapperResult{RemoteAddr: remoteAddr, UserID: user.UserID, IsOver18: user.IsOver18, Params: theParams, Path: thePath})
}

func rustRedirect(remoteAddr string, user *UserInfo, params any, c *gin.Context) (string, int, error) {
	return rustPathRedirect(remoteAddr, user, params, nil, c)
}

func rustPathRedirect(remoteAddr string, user *UserInfo, params any, path any, c *gin.Context) (string, int, error) {
	theParams := params.(*WrapperParams)
	if theParams.Act == "error" {
		return theParams.To, 303, errRust
	}
	_, statusCode, err := rustAct(theParams, c, nil)
	if statusCode == 200 {
		return theParams.To, 303, nil
	}
	return "", statusCode, err
}

func rustWrapper(name string) gin.HandlerFunc {
	return func(c *gin.Context) {
		params := &WrapperParams{Max: 7}
		path := &WrapperPath{}
		switch name {
		case "JSON":
			JSON(rustHandler, params, c)
		case "Form":
			Form(rustHandler, params, c)
		case "FormJSON":
			FormJSON(rustHandler, params, c)
		case "FormLogout":
			FormLogout(rustHandler, params, c)
		case "Query":
			Query(rustHandler, params, c)
		case "PathQuery":
			PathQuery(rustPathHandler, params, path, c)
		case "RedirectQuery":
			RedirectQuery(rustRedirect, params, c)
		case "RedirectFormJSON":
			RedirectFormJSON(rustRedirect, params, c)
		case "LoginRequiredJSON":
			LoginRequiredJSON(rustHandler, params, c)
		case "LoginRequiredQuery":
			LoginRequiredQuery(rustHandler, params, c)
		case "LoginRequiredPathJSON":
			LoginRequiredPathJSON(rustPathHandler, params, path, c)
		case "LoginRequiredPathQuery":
			LoginRequiredPathQuery(rustPathHandler, params, path, c)
		case "LoginRequiredRedirectPathQuery":
			LoginRequiredRedirectPathQuery(rustPathRedirect, params, path, c)
		case "Options":
			OptionsWrapper(c)
		case "Index":
			IndexWrapper(c)
		default:
			panic(name)
		}
	}
}

func rustHeaders(pairs ...string) (headers [][2]string) {
	headers = [][2]string{}
	for idx := 0; idx < len(pairs); idx += 2 {
		headers = append(headers, [2]string{pairs[idx], pairs[idx+1]})
	}
	return headers
}

const (
	rustForm      = "application/x-www-form-urlencoded"
	rustMultipart = "multipart/form-data; boundary=xx"
)

func rustMultipartBody(pairs ...string) (body string) {
	for idx := 0; idx < len(pairs); idx += 2 {
		body += fmt.Sprintf("--xx\r\nContent-Disposition: form-data; name=%q\r\n\r\n%s\r\n", pairs[idx], pairs[idx+1])
	}
	return body + "--xx--\r\n"
}

type rustBody struct {
	contentType string
	body        string
}

func rustBodies() []rustBody {
	long := strings.Repeat("x", 505)
	return []rustBody{
		{"application/json", `{"name":"a","max":3,"ids":["1","2"]}`},
		{"", `{"name":"a"}`},
		{"text/plain", ` {"NAME":"a","unknown":[1,{"a":null}]} {"name":"b"}`},
		{"application/json", `{"name":"a"}x`},
		{"application/json", ""},
		{"application/json", " \n"},
		{"application/json", "null"},
		{"application/json", "{}"},
		{"application/json", "[]"},
		{"application/json", `"a"`},
		{"application/json", `{"name":""}`},
		{"application/json", `{"name":null}`},
		{"application/json", `{"name":1}`},
		{"application/json", `{"name":"a","max":"3"}`},
		{"application/json", `{"name":"a","max":3.5}`},
		{"application/json", `{"name":"a","max":99999999999999999999}`},
		{"application/json", `{"name":"a","ids":{"a":1}}`},
		{"application/json", `{"name":"a","ids":[1,"b"]}`},
		{"application/json", `{"name":"a"`},
		{"application/json", `{"name":"a",}`},
		{"application/json", `{"name":"a` + "\x01" + `"}`},
		{"application/json", `{"name":"<&>\u2028\ud800 中` + "\xff" + `"}`},
		{"application/json", `{"name":"a","act":"404"}`},
		{"application/json", "\ufeff{}"},
		{rustForm, "name=a&max=3&ids=1&ids=2"},
		{rustForm, "act=" + long + "&max=3&name=late"},
		{rustForm, "act=" + long[:499] + "&max=3&name=late&ids=1"},
		{rustForm, "act=" + long + "&max=x&name=late"},
		{rustForm, "act=" + long + "&name=late&a=%zz"},
		{rustForm, "act=" + long + "&name=late;max=3"},
		{rustForm, `{"act":"` + long + long + `","name":}&max=3&name=late` + long + "&max=4&name=later"},
		{rustForm, `{"act":"` + long + `","max":"x"}&max=3&name=late`},
		{rustForm + "; charset=utf-8", "act=" + long + "&max=3&name=late"},
		{"APPLICATION/X-WWW-FORM-URLENCODED", "act=" + long + "&max=3&name=late"},
		{"text/plain", "act=" + long + "&max=3&name=late"},
		{rustForm, "name=a&max=x"},
		{rustForm, "name=%zz"},
		{rustForm, "name=a;b"},
		{rustForm, "name=+%2B%E4%B8%AD&max="},
		{rustMultipart, rustMultipartBody("name", "a", "max", "3", "ids", "1", "ids", "2")},
		{rustMultipart, strings.Repeat("-", 512) + "\r\n" + rustMultipartBody("name", "late", "max", "3")},
		{rustMultipart, rustMultipartBody("name", "")},
	}
}

var rustQueries = []string{
	"", "name=q", "name=q&max=5&ids=a&ids=b", "max=5", "name=", "name=q&max=", "name=q&max=x", "name=q&max=5.0", "name=q&max=99999999999999999999",
	"name=q&max=-3&max=4", "name=q&name=r", "NAME=q", "name=q;max=3", "name=q&a=%zz", "name=%zz", "%6eame=%71+%2b%E4%B8%AD", "name=q&ids=", "name=q&ids[]=1", "name=%00%3C%26", "&&name=q&", "name",
}

var rustActs = []string{
	"400", "401", "403", "404", "409", "413", "416", "418", "422", "429", "499", "500", "502", "503", "599", "303", "302", "201", "204", "304", "0", "999",
	"nil:400", "nil:403", "nil:413", "nil:499", "nil:500", "nil:599", "null", "error with 200", "cookies", "cookies and error",
}

var rustRedirectTargets = []string{
	"http://localhost:5173/init", "/a?b=c", "a/b/", "../x/./y//z?a=../b", "", "//other.test/a", "http://a.test/中文?a=\"<b>'&c", "/中 文", "?a", "#a", "http://[::1", "/a\nb", "mailto:a@b.test", "/a/..",
}

func rustWrapperCases() (cases []*rustWrapperCase) {
	add := func(wrapper string, method string, target string, headers [][2]string, body string, change func(each *rustWrapperCase)) {
		route := "/api/board"
		if strings.Contains(wrapper, "Path") {
			route = "/api/board/:bid/n/:n"
			path, query, hasQuery := strings.Cut(target, "?")
			target = path + "/10_WhoAmI/n/5"
			if hasQuery {
				target += "?" + query
			}
		}
		each := &rustWrapperCase{Wrapper: wrapper, Route: route, Method: method, Target: target, RemoteAddr: "127.0.0.1:1234", Mode: string(types.PRODUCTION), Headers: append([][2]string{}, headers...), Body: []byte(body)}
		if change != nil {
			change(each)
		}
		cases = append(cases, each)
	}
	const path = "/api/board"
	withQuery := func(params ...string) string {
		pairs := []string{}
		for idx := 0; idx < len(params); idx += 2 {
			pairs = append(pairs, params[idx]+"="+strings.NewReplacer("%", "%25", "&", "%26", " ", "%20", "<", "%3C", ">", "%3E", "#", "%23", "\"", "%22", "\n", "%0A").Replace(params[idx+1]))
		}
		return path + "?" + strings.Join(pairs, "&")
	}

	// 1. The binding.
	for _, body := range rustBodies() {
		headers := rustHeaders()
		if body.contentType != "" {
			headers = rustHeaders("Content-Type", body.contentType)
		}
		for _, wrapper := range []string{"JSON", "Form", "FormJSON", "LoginRequiredJSON", "LoginRequiredPathJSON", "RedirectFormJSON"} {
			add(wrapper, "POST", path, headers, body.body, nil)
		}
		add("FormJSON", "POST", path+"?name=q&ids=q", headers, body.body, nil)
		add("Form", "POST", path+"?name=q&ids=q", headers, body.body, nil)
	}
	for _, contentType := range []string{"multipart/form-data", "multipart/form-data; boundary=", "a/b; c", ";", "multipart/mixed; boundary=xx", "Multipart/Form-Data; Boundary=\"xx\""} {
		add("FormJSON", "POST", path+"?name=q", rustHeaders("Content-Type", contentType), "x", nil)
		add("Form", "POST", path+"?name=q", rustHeaders("Content-Type", contentType), rustMultipartBody("name", "a", "max", "3"), nil)
	}
	for _, query := range rustQueries {
		target := path + "?" + query
		for _, wrapper := range []string{"Query", "PathQuery", "RedirectQuery", "LoginRequiredQuery", "LoginRequiredPathQuery", "LoginRequiredRedirectPathQuery"} {
			add(wrapper, "GET", target, nil, "", nil)
		}
		add("FormJSON", "POST", target, nil, "", nil)
		add("RedirectFormJSON", "POST", target, nil, "", nil)
	}
	for _, values := range []string{"10_WhoAmI/n/x", "10_WhoAmI/n/99999999999999999999", "%E4%B8%AD+a%20b/n/-1", "a%2Bb/n/5", "/n/1"} {
		for _, wrapper := range []string{"PathQuery", "LoginRequiredPathQuery", "LoginRequiredRedirectPathQuery"} {
			for _, query := range []string{"name=q", "max=x"} {
				add(wrapper, "GET", path, nil, "", func(each *rustWrapperCase) { each.Target = path + "/" + values + "?" + query })
			}
		}
	}
	add("PathQuery", "GET", path, nil, "", func(each *rustWrapperCase) { each.Route, each.Target = "/api/board/:other", "/api/board/a?name=q" })

	// 2. The results.
	for _, act := range rustActs {
		for _, wrapper := range []string{"Query", "PathQuery", "LoginRequiredQuery", "LoginRequiredPathQuery", "RedirectQuery", "LoginRequiredRedirectPathQuery", "FormLogout"} {
			if strings.Contains(wrapper, "Redirect") && act == "303" {
				continue
			}
			add(wrapper, "GET", withQuery("name", "q", "act", act, "to", "/x"), nil, "", nil)
		}
	}
	for _, to := range rustRedirectTargets {
		for _, act := range []string{"", "error", "cookies"} {
			add("RedirectQuery", "GET", withQuery("name", "q", "act", act, "to", to), nil, "", nil)
		}
		add("LoginRequiredRedirectPathQuery", "GET", withQuery("name", "q", "to", to), nil, "", nil)
	}
	add("RedirectFormJSON", "POST", path, nil, `{"name":"a","to":"/x"}`, nil)
	add("FormLogout", "POST", path, nil, "x", nil)

	// 3. The remote address and the user.
	allWrappers := []string{"JSON", "Form", "FormJSON", "FormLogout", "Query", "PathQuery", "RedirectQuery", "RedirectFormJSON", "LoginRequiredJSON", "LoginRequiredQuery", "LoginRequiredPathJSON", "LoginRequiredPathQuery", "LoginRequiredRedirectPathQuery", "Options", "Index"}
	send := func(wrapper string, headers [][2]string, change func(each *rustWrapperCase)) {
		switch wrapper {
		case "JSON", "Form", "FormJSON", "RedirectFormJSON", "LoginRequiredJSON", "LoginRequiredPathJSON":
			if wrapper == "Form" {
				add(wrapper, "POST", path+"?name=q", headers, "", change)
				return
			}
			add(wrapper, "POST", path, headers, `{"name":"a"}`, change)
		default:
			add(wrapper, "GET", path+"?name=q", headers, "", change)
		}
	}
	for _, wrapper := range allWrappers {
		for _, remoteAddr := range []string{"", "[::1]:80", "203.0.113.7:1"} {
			send(wrapper, nil, func(each *rustWrapperCase) { each.RemoteAddr = remoteAddr })
		}
		send(wrapper, rustHeaders("X-Forwarded-For", "10.0.0.1"), nil)
	}
	for _, query := range []string{"", "in=3", "in=x", "in=0"} {
		add("Index", "GET", path+"?"+query, nil, "", nil)
	}

	valid := []string{"X-CSRFToken", rustCSRFToken, "Cookie", "csrftoken=" + rustCSRFToken}
	logins := [][]string{
		{"Cookie", "over18=1"}, {"Cookie", "over18=0"}, {"Cookie", "a=b; over18=1"}, {"Cookie", `over18="1"`}, {"Cookie", "over18=%31"},
		{"Cookie", "Over18=1"}, {"Cookie", "over18=0; over18=1"}, {"Cookie", "a=b", "Cookie", "over18=1"},
		append([]string{"Authorization", "Bearer {web}", "Cookie", "over18=1"}, valid...),
		append([]string{"Authorization", "Bearer {web}"}, valid...),
		append([]string{"Authorization", "bearer {web}"}, valid...),
		append([]string{"Authorization", "Bearer  {web}"}, valid...),
		append([]string{"Authorization", "Bearer {web} "}, valid...),
		append([]string{"Authorization", "{web}"}, valid...),
		append([]string{"Authorization", "Bearer "}, valid...),
		append([]string{"Authorization", "Bearer x"}, valid...),
		append([]string{"Authorization", "Bearer {child}"}, valid...),
		append([]string{"Authorization", "Bearer {no user}"}, valid...),
		append([]string{"Authorization", "Bearer {revoked}"}, valid...),
		append([]string{"Authorization", "Bearer {other subject}"}, valid...),
		append([]string{"Authorization", "Bearer {null}"}, valid...),
		append([]string{"Authorization", "Bearer {guest}"}, valid...),
		{"Authorization", "Bearer {web}"},
		{"Authorization", "Bearer {app}"},
		{"Authorization", "Bearer {app}", "X-CSRFToken", "x"},
		{"Authorization", "Bearer {web}", "X-CSRFToken", rustCSRFToken},
		{"Authorization", "Bearer {web}", "Cookie", "csrftoken=" + rustCSRFToken},
		{"Authorization", "Bearer {web}", "X-CSRFToken", "", "Cookie", "csrftoken="},
		{"Authorization", "Bearer {web}", "X-CSRFToken", "x", "Cookie", "csrftoken=x"},
		{"Authorization", "Bearer {web}", "X-CSRFToken", rustExpiredCSRFToken, "Cookie", "csrftoken=" + rustExpiredCSRFToken},
		{"Authorization", "Bearer {web}", "X-CSRFToken", rustCSRFToken + "x", "Cookie", "csrftoken=" + rustCSRFToken},
		{"Authorization", "Bearer {web}", "X-CSRFToken", rustCSRFToken, "Cookie", "csrftoken=" + rustCSRFToken + "x"},
		{"Authorization", "Bearer {web}", "X-CSRFToken", rustCSRFToken, "X-CSRFToken", "x", "Cookie", "csrftoken=" + rustCSRFToken},
		{"Authorization", "Bearer {web}", "X-CSRFToken", "x", "X-CSRFToken", rustCSRFToken, "Cookie", "csrftoken=" + rustCSRFToken},
		{"X-CSRFToken", rustCSRFToken, "Cookie", "token={web}; csrftoken=" + rustCSRFToken},
		{"X-CSRFToken", rustCSRFToken, "Cookie", "csrftoken=" + rustCSRFToken, "Cookie", "token={web}"},
		{"Cookie", "token={web}"}, {"Cookie", "token={app}"}, {"Cookie", "token=x"}, {"Cookie", "token="},
		{"Authorization", "Basic x", "X-CSRFToken", rustCSRFToken, "Cookie", "token={web}; csrftoken=" + rustCSRFToken},
		{"Authorization", "", "X-CSRFToken", rustCSRFToken, "Cookie", "token={web}; csrftoken=" + rustCSRFToken},
	}
	for idx, login := range logins {
		for _, wrapper := range allWrappers {
			isLoginRequired := strings.HasPrefix(wrapper, "LoginRequired")
			if !isLoginRequired && idx > 10 || wrapper == "Options" || wrapper == "Index" {
				continue
			}
			send(wrapper, rustHeaders(login...), nil)
			if isLoginRequired && idx >= 22 {
				for _, mode := range []types.ServiceMode{types.DEV, types.STAGING} {
					send(wrapper, rustHeaders(login...), func(each *rustWrapperCase) { each.Mode = string(mode) })
				}
			}
		}
	}
	for _, act := range []string{"403", "500", "null", "303", "cookies"} {
		for _, wrapper := range []string{"LoginRequiredQuery", "LoginRequiredPathQuery", "LoginRequiredRedirectPathQuery"} {
			if act == "303" && wrapper == "LoginRequiredRedirectPathQuery" {
				continue
			}
			add(wrapper, "GET", withQuery("name", "q", "act", act, "to", "/x"), rustHeaders(logins[9]...), "", nil)
		}
	}
	return cases
}

// rustTokens gives the access tokens that the requests name in braces.
func rustTokens(t *testing.T) map[string]string {
	create := func(username string, clientID string) string {
		accessToken, _, _, err := genAccessAndRefreshTokens(context.Background(), username, clientID, "")
		require.NoError(t, err)
		return accessToken
	}
	tokenID := func(accessToken string) string {
		claims := jwt.MapClaims{}
		_, _, err := jwt.NewParser().ParseUnverified(accessToken, claims)
		require.NoError(t, err)
		return claims["jti"].(string)
	}
	tokens := map[string]string{
		"{web}":           create("SYSOP", types.WEB_CLIENT_ID),
		"{app}":           create("SYSOP", "an app"),
		"{child}":         create("child", types.WEB_CLIENT_ID),
		"{no user}":       create("nobody", types.WEB_CLIENT_ID),
		"{revoked}":       create("SYSOP", types.WEB_CLIENT_ID),
		"{other subject}": create("SYSOP", types.WEB_CLIENT_ID),
		"{null}":          create("SYSOP", types.WEB_CLIENT_ID),
		"{guest}":         create("guest", types.WEB_CLIENT_ID),
	}
	require.NoError(t, schema.DeleteOIDCAccessToken(tokenID(tokens["{revoked}"])))
	require.NoError(t, schema.RustChangeAccessTokens(tokenID(tokens["{other subject}"]), tokenID(tokens["{null}"])))
	return tokens
}

func rustSetup(t *testing.T) {
	types.SetIsTest("api")
	types.SERVICE_MODE = types.PRODUCTION
	require.NoError(t, schema.ConnectRustSlot())
	require.NoError(t, schema.RustEmptyDatabases())
	gin.SetMode(gin.ReleaseMode)
}

func rustTeardown(t *testing.T) {
	require.NoError(t, schema.RustEmptyDatabases())
	types.UnsetIsTest("api")
}

// TestRustWrappers writes the responses of every wrapper.
func TestRustWrappers(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	_, err := oidcop.NewProvider()
	require.NoError(t, err)
	for _, user := range []*schema.UserDetail{{UserID: "SYSOP", Username: "SYSOP", Over18: true}, {UserID: "child", Username: "child"}, {UserID: "guest", Username: "guest", Over18: true}} {
		_, err := schema.User_c.Update(bson.M{"user_id": user.UserID}, bson.M{"user_id": user.UserID, "username": user.Username, "over18": user.Over18})
		require.NoError(t, err)
	}
	for _, clientID := range []string{types.WEB_CLIENT_ID, "an app"} {
		require.NoError(t, schema.UpdateClient(schema.NewClient(clientID, types.CLIENT_TYPE_APP, nil, "localhost")))
	}
	tokens := rustTokens(t)

	cases := rustWrapperCases()
	for _, each := range cases {
		types.SERVICE_MODE = types.ServiceMode(each.Mode)
		router := gin.New()
		router.Handle(each.Method, each.Route, rustWrapper(each.Wrapper))
		request := httptest.NewRequest(each.Method, each.Target, bytes.NewReader(each.Body))
		request.RemoteAddr = each.RemoteAddr
		for _, header := range each.Headers {
			value := header[1]
			for name, token := range tokens {
				value = strings.ReplaceAll(value, name, token)
			}
			request.Header.Add(header[0], value)
		}
		recorder := httptest.NewRecorder()
		router.ServeHTTP(recorder, request)

		each.Status = recorder.Code
		each.ResponseHeaders = rustSortedHeaders(recorder.Result().Header)
		each.ResponseBody = recorder.Body.String()
		each.Visits, err = schema.RustTakeUserVisits()
		require.NoError(t, err)
	}
	writeRustJSON(t, "wrappers.json", cases)
}

func rustSortedHeaders(headers http.Header) (sorted [][2]string) {
	sorted = [][2]string{}
	for name, values := range headers {
		for _, value := range values {
			sorted = append(sorted, [2]string{strings.ToLower(name), value})
		}
	}
	slices.SortStableFunc(sorted, func(a, b [2]string) int { return strings.Compare(a[0], b[0]) })
	return sorted
}

type rustContentCase struct {
	Filename string      `json:"filename"`
	Content  string      `json:"content"`
	Cookie   string      `json:"cookie"`
	MaxAge   int         `json:"max_age"`
	Status   int         `json:"status"`
	Headers  [][2]string `json:"headers"`
	Body     string      `json:"body"`
}

// TestRustContent writes the responses with files. A new token is replaced by `{token}`.
func TestRustContent(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	cases := []*rustContentCase{}
	for _, filename := range []string{"a.html", "a.js", "a.js.map", "a.HTML", "a.txt", "a", ".html", "a.b/c", "directory.html/", "missing.html"} {
		for _, cookie := range []string{"", rustCSRFToken, rustExpiredCSRFToken, "x"} {
			for _, content := range []string{"<a>__CSRFTOKEN__ __CSRFTOKEN__ 中</a>", "nothing"} {
				cases = append(cases, &rustContentCase{Filename: filename, Content: content, Cookie: cookie, MaxAge: 60})
			}
		}
	}
	cases = append(cases, &rustContentCase{Filename: "a.js", MaxAge: JS_CACHE_CONTROL_TS})
	for _, each := range cases {
		directory := t.TempDir()
		require.NoError(t, os.MkdirAll(directory+"/a.b", 0o700))
		filename := directory + "/" + each.Filename
		switch {
		case strings.HasSuffix(filename, "/"):
			filename = strings.TrimSuffix(filename, "/")
			require.NoError(t, os.Mkdir(filename, 0o700))
		case each.Filename != "missing.html":
			require.NoError(t, os.WriteFile(filename, []byte(each.Content), 0o600))
		}
		recorder := httptest.NewRecorder()
		c, _ := gin.CreateTestContext(recorder)
		c.Request = httptest.NewRequest("GET", "/", nil)
		if each.Cookie != "" {
			c.Request.Header.Set("Cookie", "csrftoken="+each.Cookie)
		}
		processCSRFContent(filename, each.MaxAge, c)

		token := "no new token"
		for _, cookie := range recorder.Result().Cookies() {
			token = cookie.Value
		}
		each.Status = recorder.Code
		each.Headers = rustSortedHeaders(recorder.Result().Header)
		for idx := range each.Headers {
			each.Headers[idx][1] = strings.ReplaceAll(each.Headers[idx][1], token, "{token}")
		}
		each.Body = strings.ReplaceAll(recorder.Body.String(), token, "{token}")
	}
	writeRustJSON(t, "content.json", cases)
}
