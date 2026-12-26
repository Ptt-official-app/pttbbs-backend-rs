package api

import (
	"fmt"
	"maps"
	"net/url"
	"reflect"
	"slices"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

type rustAccountHandler struct {
	route   string
	method  string
	wrapper gin.HandlerFunc
}

var rustAccountHandlers = map[string]rustAccountHandler{
	"login":                {LOGIN_R, "POST", LoginWrapper},
	"attempt login":        {ATTEMPT_LOGIN_R, "POST", AttemptLoginWrapper},
	"logout":               {LOGOUT_R, "POST", LogoutWrapper},
	"refresh":              {REFRESH_R, "POST", RefreshWrapper},
	"attempt register":     {ATTEMPT_REGISTER_USER_R, "POST", AttemptRegisterUserWrapper},
	"register":             {REGISTER_USER_R, "GET", RegisterUserWrapper},
	"register client":      {REGISTER_CLIENT_R, "POST", RegisterClientWrapper},
	"exists user":          {CHECK_EXISTS_USER_R, "POST", CheckExistsUserWrapper},
	"change passwd":        {CHANGE_PASSWD_R, "POST", ChangePasswdWrapper},
	"attempt change email": {ATTEMPT_CHANGE_EMAIL_R, "POST", AttemptChangeEmailWrapper},
	"change email":         {CHANGE_EMAIL_R, "POST", ChangeEmailWrapper},
	"attempt set id email": {ATTEMPT_SET_ID_EMAIL_R, "POST", AttemptSetIDEmailWrapper},
	"set id email":         {SET_ID_EMAIL_R, "POST", SetIDEmailWrapper},
	"my info":              {GET_MY_USER_INFO_R, "GET", GetMyUserInfoWrapper},
	"info":                 {GET_USER_INFO_R, "GET", GetUserInfoWrapper},
	"user id":              {GET_USER_ID_R, "GET", GetUserIDWrapper},
	"user id all guest":    {GET_USER_ID_R, "GET", GetUserIDAllGuestWrapper},
	"username":             {GET_USERNAME_R, "GET", GetUsernameWrapper},
	"visit count":          {GET_USER_VISIT_COUNT_R, "GET", GetUserVisitCountWrapper},

	"page index":                {INDEX_HTML_R, "GET", IndexHTMLWrapper},
	"page root":                 {ROOT_HTML_R, "GET", IndexHTMLWrapper},
	"page class boards":         {CLS_BOARDS_HTML_R, "GET", AllHTMLWrapper},
	"page boards":               {BOARDS_HTML_R, "GET", AllHTMLWrapper},
	"page popular boards":       {BOARDS_POPULAR_HTML_R, "GET", AllHTMLWrapper},
	"page favorites":            {BOARDS_FAVORITES_HTML_R, "GET", AllHTMLWrapper},
	"page articles":             {ARTICLES_HTML_R, "GET", AllHTMLWrapper},
	"page article":              {ARTICLE_HTML_R, "GET", AllHTMLWrapper},
	"page create article":       {CREATE_ARTICLE_HTML_R, "GET", AllHTMLWrapper},
	"page login":                {LOGIN_HTML_R, "GET", LoginHTMLWrapper},
	"page register":             {REGISTER_HTML_R, "GET", RegisterHTMLWrapper},
	"page init":                 {INIT_HTML_R, "GET", InitHTMLWrapper},
	"page error":                {ERR_HTML_R, "GET", ErrorHTMLWrapper},
	"page user":                 {USER_HTML_R, "GET", UserHTMLWrapper},
	"page change passwd":        {USER_CHANGE_PASSWD_HTML_R, "GET", UserChangePasswdHTMLWrapper},
	"page attempt change email": {USER_ATTEMPT_CHANGE_EMAIL_HTML_R, "GET", UserAttemptChangeEmailHTMLWrapper},
	"page change email":         {USER_CHANGE_EMAIL_HTML_R, "GET", UserChangeEmailHTMLWrapper},
	"page attempt set id email": {USER_ATTEMPT_SET_ID_EMAIL_HTML_R, "GET", UserAttemptSetIDEmailHTMLWrapper},
	"page set id email":         {USER_SET_ID_EMAIL_HTML_R, "GET", UserSetIDEmailHTMLWrapper},
}

// The files of the pages above, in the same order.
var rustPages = []string{
	"home.html", "all.html", "login.html", "register.html", "init.html", "error.html", "user-info.html", "change-passwd.html",
	"attempt-change-email.html", "change-email.html", "attempt-set-id-email.html", "set-id-email.html",
}

// rustSecrets has the passwords, e-mails and tokens of the requests.
var rustSecrets = []string{
	"the old password", "the new password", "the client secret", "an email token",
	"root@localhost.dev", "nobody@localhost.dev", "new@ptt.test", "full@ptt.test", "idfull@ptt.test", "recent@ptt.test", "old@ptt.test", "other@ptt.test",
}

const (
	rustOldNanoTS = types.NanoTS(1234567890000000000)
	rustApp       = `"client_id":"an app","client_secret":"the client secret"`
)

// rustFullUser has a different value in every field.
func rustFullUser() *schema.UserDetail {
	user := &schema.UserDetail{}
	value := reflect.ValueOf(user).Elem()
	for idx := range value.NumField() {
		field := value.Field(idx)
		switch field.Kind() {
		case reflect.String:
			field.SetString("its " + value.Type().Field(idx).Name)
		case reflect.Bool:
			field.SetBool(true)
		case reflect.Int, reflect.Int32:
			field.SetInt(int64(100 + idx))
		case reflect.Int64:
			field.SetInt(int64(rustOldNanoTS) + int64(idx)*1000000000)
		default:
			field.SetUint(uint64(100 + idx))
		}
	}
	user.UserID, user.Username, user.IsDeleted = "full", "full.ab12", false
	// PERM_BASIC and some more, which are not those of an admin.
	user.Userlevel = 0o37
	return user
}

func rustSeed(t *testing.T) {
	now := types.NowNanoTS()
	_, err := DeserializeUserDetailAndUpdateDBForTest(testUserSYSOP_b, rustOldNanoTS)
	require.NoError(t, err)
	_, err = DeserializeUserDetailAndUpdateDBForTest(testUserChhsiao123_b, rustOldNanoTS)
	require.NoError(t, err)
	require.NoError(t, schema.UpdateUserDetail(rustFullUser()))
	require.NoError(t, schema.RustStoreAvatar("full.ab12", []byte{0, 1, 0xff}, rustOldNanoTS))
	for userID, perm := range map[string]ptttype.PERM{"accounts": ptttype.PERM_ACCOUNTS, "acctreg": ptttype.PERM_ACCTREG, "bm": ptttype.PERM_BM} {
		require.NoError(t, schema.UpdateUserDetail(&schema.UserDetail{UserID: bbs.UUserID(userID), Username: userID, Userlevel: perm, UpdateNanoTS: rustOldNanoTS}))
	}

	require.NoError(t, schema.CreateUserEmail("SYSOP", "root@localhost.dev", false, rustOldNanoTS))
	require.NoError(t, schema.CreateUserEmail("full", "full@ptt.test", true, rustOldNanoTS))
	require.NoError(t, schema.CreateUserIDEmail("full", "idfull@ptt.test", rustOldNanoTS))
	require.NoError(t, schema.UpdateUserIDEmailIsSet("full", "idfull@ptt.test", true, rustOldNanoTS+1))
	require.NoError(t, schema.CreateUserIDEmail("chhsiao123", "old@ptt.test", rustOldNanoTS))
	require.NoError(t, schema.CreateUserIDEmail("accounts", "recent@ptt.test", now))

	for _, clientID := range []string{types.WEB_CLIENT_ID, "an app"} {
		require.NoError(t, schema.UpdateClient(schema.NewClient(clientID, types.CLIENT_TYPE_APP, nil, "localhost")))
	}
}

func rustRequest(do string, body string, headers ...string) *rustStep {
	step := &rustStep{Do: do, Body: body}
	if body != "" {
		step.Headers = rustHeaders("Content-Type", "application/json")
	}
	step.Headers = append(step.Headers, rustHeaders(headers...)...)
	return step
}

func rustChange(do string, args ...string) *rustStep {
	return &rustStep{Do: do, Args: args}
}

func (step *rustStep) as(token string) *rustStep {
	step.Headers = append(step.Headers, rustHeaders("Authorization", "Bearer "+token, "X-CSRFToken", rustCSRFToken, "Cookie", types.CSRF_TOKEN+"="+rustCSRFToken)...)
	return step
}

func (step *rustStep) at(target string) *rustStep {
	step.Target = target
	return step
}

func (step *rustStep) from(clientIP string) *rustStep {
	step.ClientIP = clientIP
	return step
}

func (step *rustStep) refuseMail() *rustStep {
	step.IsMailRefused = true
	return step
}

// answer adds an answer of go-pttbbs.
func (step *rustStep) answer(path string, status int, body string) *rustStep {
	step.Answers = maps.Clone(step.Answers)
	if step.Answers == nil {
		step.Answers = map[string]rustUpstreamAnswer{}
	}
	step.Answers[path] = rustUpstreamAnswer{Status: status, Body: body}
	return step
}

func rustLogin(input string, code string, oidcID string) *rustStep {
	return rustRequest("login", fmt.Sprintf(`{"client_id":"a client","client_secret":"the client secret","input":%q,"verify_code":%q,"oidc_id":%q}`, input, code, oidcID))
}

func rustAttemptLogin(input string) *rustStep {
	return rustRequest("attempt login", fmt.Sprintf(`{"input":%q}`, input))
}

func rustScenarios() (scenarios []*rustScenario) {
	add := func(name string, steps ...*rustStep) {
		scenarios = append(scenarios, &rustScenario{Name: name, Steps: steps})
	}
	rustLoginScenarios(add)
	rustTokenScenarios(add)
	rustRegisterScenarios(add)
	rustChangeScenarios(add)
	rustInfoScenarios(add)
	rustPageScenarios(add)
	return scenarios
}

type rustAdd func(name string, steps ...*rustStep)

func rustLoginScenarios(add rustAdd) {
	inputs := []string{"SYSOP", "full.ab12", "root@localhost.dev", "no_such_user", "nobody@localhost.dev", "sysop", "full", "chhsiao123", "", "@", "guest"}
	for _, input := range inputs {
		steps := []*rustStep{rustLogin(input, "", ""), rustLogin(input, "000000", ""), rustLogin(input, "1", "no such request")}
		for range 5 {
			steps = append(steps, rustLogin(input, "000000", ""))
		}
		add(fmt.Sprintf("login of %q without a code", input), steps...)
		add(fmt.Sprintf("login of %q with a code", input),
			rustAttemptLogin(input), rustLogin(input, "", ""), rustLogin(input, " {code 1}", ""), rustLogin(input, "{code 1}", ""), rustLogin(input, "{code 1}", ""))
		steps = []*rustStep{rustAttemptLogin(input)}
		for range 5 {
			steps = append(steps, rustLogin(input, "x", ""))
		}
		steps = append(steps, rustLogin(input, "{code 1}", ""), rustLogin(input, "{code 1}", ""), rustAttemptLogin(input), rustLogin(input, "{code 2}", ""))
		add(fmt.Sprintf("too many logins of %q", input), steps...)
	}
	add("only the last code can be used", rustAttemptLogin("SYSOP"), rustAttemptLogin("root@localhost.dev"), rustLogin("SYSOP", "{code 1}", ""), rustLogin("SYSOP", "{code 2}", ""))
	add("the code of somebody else", rustAttemptLogin("SYSOP"), rustAttemptLogin("full@ptt.test"), rustLogin("full.ab12", "{code 1}", ""), rustLogin("SYSOP", "{code 2}", ""), rustLogin("full@ptt.test", "{code 2}", ""))
	add("a login of an auth request",
		rustChange("auth request", "request-1"), rustAttemptLogin("SYSOP"),
		rustLogin("SYSOP", "x", "request-1"), rustLogin("SYSOP", "{code 1}", "no such request"), rustLogin("SYSOP", "{code 1}", "request-1"), rustLogin("SYSOP", "{code 1}", "request-1"),
		rustAttemptLogin("full.ab12"), rustLogin("full.ab12", "{code 2}", "request-1"), rustLogin("full.ab12", "{code 2}", ""))
	add("the mail of the code is refused", rustAttemptLogin("SYSOP").refuseMail(), rustAttemptLogin("nobody@localhost.dev").refuseMail())
	form := rustRequest("login", "")
	form.Headers, form.Body = rustHeaders("Content-Type", rustForm), "input=SYSOP&verify_code={code 1}&client_id=x&client_secret=y&oidc_id="
	attempt := rustRequest("attempt login", "")
	attempt.Headers, attempt.Body = rustHeaders("Content-Type", rustForm), "input=SYSOP"
	add("a login with forms", attempt, form)
	add("invalid logins", rustRequest("login", "{"), rustRequest("login", `{"input":1}`), rustRequest("login", "{").at("/account/login?input=%zz"), rustRequest("attempt login", "["), rustRequest("attempt login", "{}"))
	add("logins from other places", rustAttemptLogin("SYSOP").from("203.0.113.1"), rustLogin("SYSOP", "{code 1}", "").from("::1"))
}

func rustTokenScenarios(add rustAdd) {
	tokens := rustChange("tokens", "SYSOP", types.WEB_CLIENT_ID)
	info := func() *rustStep { return rustRequest("user id", "").as("{jwt 1}") }
	refresh := func(token string, clientID string) *rustStep {
		return rustRequest("refresh", fmt.Sprintf(`{"client_id":%q,"client_secret":"the client secret","refresh_token":%q}`, clientID, token))
	}
	clone := func(step *rustStep) *rustStep { copied := *step; return &copied }
	logouts := map[string][]string{
		"a header":                   {"Authorization", "Bearer {jwt 1}"},
		"a cookie":                   {"Cookie", types.ACCESS_TOKEN_NAME + "={jwt 1}"},
		"both cookies":               {"Cookie", types.ACCESS_TOKEN_NAME + "={jwt 1}; " + types.REFRESH_TOKEN_NAME + "={uuid 1}"},
		"the refresh token":          {"Cookie", types.REFRESH_TOKEN_NAME + "={uuid 1}"},
		"an unknown refresh token":   {"Cookie", types.REFRESH_TOKEN_NAME + "=x"},
		"nothing":                    nil,
		"another scheme":             {"Authorization", "bearer {jwt 1}"},
		"an invalid token":           {"Authorization", "Bearer x"},
		"a changed token":            {"Authorization", "Bearer {jwt 1}x"},
		"only a valid refresh token": {"Cookie", types.ACCESS_TOKEN_NAME + "=x; " + types.REFRESH_TOKEN_NAME + "={uuid 1}"},
	}
	for _, name := range slices.Sorted(maps.Keys(logouts)) {
		add("logout with "+name, clone(tokens), rustChange("tokens", "full.ab12", types.WEB_CLIENT_ID), info(), rustRequest("logout", "", logouts[name]...), info(), refresh("{uuid 1}", ""), rustRequest("user id", "").as("{jwt 2}"))
	}
	add("a second logout", clone(tokens), rustRequest("logout", "").as("{jwt 1}"), rustRequest("logout", "").as("{jwt 1}"))
	add("logout without a user", rustChange("tokens", "nobody", types.WEB_CLIENT_ID), rustRequest("logout", "").as("{jwt 1}").at("/account/logout?a=b"))

	add("refresh", clone(tokens), refresh("", ""), refresh("{uuid 1}x", ""), refresh("{uuid 1}", "an app"), info(), refresh("{uuid 1}", types.WEB_CLIENT_ID), info(),
		refresh("{uuid 1}", ""), refresh("{uuid 1}", types.WEB_CLIENT_ID), refresh("{uuid 3}", ""), refresh("{uuid 4}", ""), refresh("{uuid 5}", ""))
	add("refresh of an app", rustChange("tokens", "SYSOP", "an app"), refresh("{uuid 1}", types.WEB_CLIENT_ID), refresh("{uuid 1}", ""))
	add("refresh with an expired token", rustChange("refresh token", "expired token", types.WEB_CLIENT_ID, "expired"), refresh("expired token", "an app"), refresh("expired token", ""), refresh("expired token", ""))
	add("refresh with a token of an unknown client", rustChange("refresh token", "some token", "an unknown client", "valid"), refresh("some token", ""), refresh("some token", ""))
	add("refresh without an access token", rustChange("refresh token", "some token", types.WEB_CLIENT_ID, "valid"), refresh("some token", ""), refresh("some token", ""))
	add("invalid refreshes", rustRequest("refresh", "{"), rustRequest("refresh", ""), refresh("*", ""))
}

func rustRegisterScenarios(add rustAdd) {
	attempt := func(email string) *rustStep {
		return rustRequest("attempt register", fmt.Sprintf(`{"email":%q}`, email))
	}
	register := func(token string) *rustStep {
		return rustRequest("register", "").at(REGISTER_USER_R + "?token=" + url.QueryEscape(token))
	}
	verified := func(number int) *rustStep {
		return rustRequest("register", "").at(fmt.Sprintf("%v?token={token %v}", REGISTER_USER_R, number))
	}
	add("register", attempt("new@ptt.test"), verified(1), verified(1), rustRequest("user id", "").as("{jwt 1}"), rustRequest("username", "").as("{jwt 1}"), rustAttemptLogin("new@ptt.test"), rustLogin("new@ptt.test", "{code 1}", ""))
	add("register an address that is taken", attempt("root@localhost.dev"), verified(1))
	add("register two addresses", attempt("new@ptt.test"), attempt("other@ptt.test"), attempt("new@ptt.test"), verified(1), verified(2), verified(3))
	add("register without a valid token", register(""), register("x"), rustRequest("register", ""), register("a b&c"))
	add("register without a mail", attempt("new@ptt.test").refuseMail(), attempt(""), attempt("not an address"), rustRequest("attempt register", "{"))
	add("register with forged lines", attempt("new@ptt.test\r\nBcc: other@ptt.test"), attempt("new@ptt.test\nother@ptt.test"))

	client := func(clientID string, clientType string, redirectURIs string) *rustStep {
		return rustRequest("register client", fmt.Sprintf(`{"client_id":%q,"client_type":%q,"redirect_uris":%v}`, clientID, clientType, redirectURIs))
	}
	add("register clients", client("one", "app", `["https://a.test/cb"]`), client("one", "web", `["https://b.test/cb"]`), client("two", "web", `null`), client("three", "", `[]`), client("four", "x", `["a","b"]`), client("", "app", `[]`), rustRequest("register client", "{"))
	steps := []*rustStep{rustChange("tokens", "full.ab12", types.WEB_CLIENT_ID)}
	for _, mode := range []types.ServiceMode{types.PRODUCTION, types.STAGING, types.DEV} {
		for idx, clientIP := range []string{"127.0.0.1", "::1", "127.0.0.2", "203.0.113.1", "10.0.0.1"} {
			step := client(fmt.Sprintf("%v %v", mode, idx), "app", `["https://a.test/cb"]`).from(clientIP).as("{jwt 1}")
			step.Mode = string(mode)
			steps = append(steps, step)
		}
	}
	add("register clients from other places", steps...)

	exists := func(username string) *rustStep {
		return rustRequest("exists user", fmt.Sprintf(`{%v,"username":%q}`, rustApp, username))
	}
	const path = "/existsuser"
	add("existing users",
		exists("SYSOP").answer(path, 200, `{"is_exists":true}`), exists("a").answer(path, 200, `{"is_exists":false}`), exists(""), exists("a").answer(path, 500, `{"Msg":"broken"}`), exists("a").answer(path, 200, "x"),
		rustRequest("exists user", `{"username":"SYSOP"}`).answer(path, 200, `{"is_exists":true}`), rustRequest("exists user", `{"client_id":"unknown","username":"SYSOP"}`), rustRequest("exists user", "{"))
}

func rustChangeScenarios(add rustAdd) {
	tokens := func() *rustStep { return rustChange("tokens", "SYSOP", types.WEB_CLIENT_ID) }
	request := func(do string, path string, userID string, body string) *rustStep {
		return rustRequest(do, body).as("{jwt 1}").at("/user/" + userID + "/" + path)
	}

	passwd := func(userID string, client string, confirm string) *rustStep {
		return request("change passwd", "updatepasswd", userID, fmt.Sprintf(`{%v,"orig_password":"the old password","password":"the new password","password_confirm":%q}`, client, confirm))
	}
	const passwdPath = "/user/SYSOP/changepasswd"
	add("change the password", tokens(),
		passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 200, `{"user_id":"SYSOP","access_token":"an access token","token_type":"x","refresh_token":"a refresh token","access_expire":1234567890,"refresh_expire":1234567891}`),
		passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 200, `{"user_id":"other","access_token":"an access token"}`),
		passwd("SYSOP", rustApp, "another one"), passwd("SYSOP", `"client_id":"unknown"`, "the new password"), passwd("SYSOP", `"client_secret":"x"`, "the new password"),
		passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 403, `{"Msg":"invalid user"}`), passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 500, `{"Msg":"broken"}`), passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 401, "x"),
		passwd("full", rustApp, "the new password").answer("/user/full/changepasswd", 403, `{"Msg":"invalid user"}`), passwd("a%20b", rustApp, "the new password"),
		request("change passwd", "updatepasswd", "SYSOP", "{"), request("change passwd", "updatepasswd", "SYSOP", "{}"))
	guest := passwd("SYSOP", rustApp, "the new password").answer(passwdPath, 401, `{"Msg":"invalid token"}`)
	guest.Headers = guest.Headers[:1]
	add("change the password as a guest", guest)

	for _, kind := range []struct{ name, path, pathB, takenEmail string }{
		{"change email", "changeemail", "changeemail", "full@ptt.test"},
		{"set id email", "setidemail", "setidemail", "idfull@ptt.test"},
	} {
		attempt := func(userID string, client string, email string) *rustStep {
			return request("attempt "+kind.name, "attempt"+kind.path, userID, fmt.Sprintf(`{%v,"password":"the old password","email":%q}`, client, email))
		}
		attemptPath := "/user/SYSOP/attempt" + kind.pathB
		const answer = `{"user_id":"SYSOP","email_token":"an email token"}`
		add("attempt to "+kind.name, tokens(),
			attempt("SYSOP", rustApp, "new@ptt.test").answer(attemptPath, 200, answer), attempt("SYSOP", rustApp, "new@ptt.test").answer(attemptPath, 200, answer).refuseMail(),
			attempt("SYSOP", rustApp, "new@ptt.test").answer(attemptPath, 200, `{"user_id":"other","email_token":"an email token"}`),
			attempt("SYSOP", rustApp, kind.takenEmail), attempt("SYSOP", rustApp, "root@localhost.dev").answer(attemptPath, 200, answer), attempt("SYSOP", rustApp, "recent@ptt.test").answer(attemptPath, 200, answer), attempt("SYSOP", rustApp, "old@ptt.test").answer(attemptPath, 200, answer),
			attempt("SYSOP", `"client_id":"unknown"`, "new@ptt.test"), attempt("SYSOP", `"client_id":"unknown"`, kind.takenEmail),
			attempt("SYSOP", rustApp, "new@ptt.test").answer(attemptPath, 403, `{"Msg":"invalid user"}`), attempt("SYSOP", rustApp, "new@ptt.test").answer(attemptPath, 500, `{"Msg":"broken"}`),
			attempt("full", rustApp, "new@ptt.test").answer("/user/full/attempt"+kind.pathB, 200, `{"user_id":"full","email_token":"an email token"}`),
			attempt("SYSOP", rustApp, "").answer(attemptPath, 200, answer), request("attempt "+kind.name, "attempt"+kind.path, "SYSOP", "{"))

		change := func(userID string, client string) *rustStep {
			return request(kind.name, kind.path, userID, fmt.Sprintf(`{%v,"token":"an email token"}`, client))
		}
		withInfo := func(step *rustStep, userID string, email string, clientInfo string) *rustStep {
			return step.answer("/emailtoken/info", 200, fmt.Sprintf(`{"user_id":%q,"email":%q,"client_info":%q}`, userID, email, clientInfo))
		}
		const appInfo = `{"c":"an app","t":"app"}`
		changePath := "/user/bm/" + kind.pathB
		changed := fmt.Sprintf(`{"user_id":"bm","email":%q}`, "new@ptt.test")
		add(kind.name, rustChange("tokens", "bm", types.WEB_CLIENT_ID),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", appInfo).answer(changePath, 200, changed),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", appInfo).answer(changePath, 200, changed),
			withInfo(change("bm", rustApp), "bm", "other@ptt.test", appInfo).answer(changePath, 200, `{"user_id":"bm","email":"other@ptt.test"}`),
			withInfo(change("full", rustApp), "full", "other@ptt.test", appInfo).answer("/user/full/"+kind.pathB, 200, `{"user_id":"full","email":"other@ptt.test"}`),
			withInfo(change("accounts", rustApp), "accounts", "nobody@localhost.dev", appInfo).answer("/user/accounts/"+kind.pathB, 200, `{"user_id":"accounts","email":"nobody@localhost.dev"}`))
		add(kind.name+" of somebody else", rustChange("tokens", "bm", types.WEB_CLIENT_ID),
			withInfo(change("full", rustApp), "bm", "new@ptt.test", appInfo), withInfo(change("bm", rustApp), "full", "new@ptt.test", appInfo),
			withInfo(change("chhsiao123", rustApp), "chhsiao123", "new@ptt.test", appInfo).answer("/user/chhsiao123/"+kind.pathB, 200, `{"user_id":"chhsiao123","email":"new@ptt.test"}`),
			withInfo(change("bm", rustApp), "bm", kind.takenEmail, appInfo).answer(changePath, 200, changed))
		add(kind.name+" with another client", rustChange("tokens", "bm", types.WEB_CLIENT_ID),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", `{"c":"web","t":"app"}`), withInfo(change("bm", rustApp), "bm", "new@ptt.test", ""), withInfo(change("full", rustApp), "bm", "new@ptt.test", ""),
			change("bm", `"client_id":"unknown"`), change("bm", `"client_id":""`), request(kind.name, kind.path, "bm", "{"))
		add(kind.name+" with errors of go-pttbbs", rustChange("tokens", "bm", types.WEB_CLIENT_ID),
			change("bm", rustApp).answer("/emailtoken/info", 401, `{"Msg":"invalid token"}`), change("bm", rustApp).answer("/emailtoken/info", 500, "x"),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", appInfo).answer(changePath, 403, `{"Msg":"invalid user"}`),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", appInfo).answer(changePath, 200, changed))
		add(kind.name+" to another address than that of the token", rustChange("tokens", "bm", types.WEB_CLIENT_ID),
			withInfo(change("bm", rustApp), "bm", "new@ptt.test", appInfo).answer(changePath, 200, `{"user_id":"bm","email":"other@ptt.test"}`))
	}
}

func rustInfoScenarios(add rustAdd) {
	usernames := []string{"SYSOP", "chhsiao123", "full.ab12", "full", "sysop", "guest", "nobody", "%20"}
	for _, viewer := range []string{"SYSOP", "chhsiao123", "full.ab12", "accounts", "acctreg", "bm"} {
		steps := []*rustStep{rustChange("tokens", viewer, types.WEB_CLIENT_ID)}
		for _, do := range []string{"my info", "user id", "username"} {
			steps = append(steps, rustRequest(do, "").as("{jwt 1}"))
		}
		for _, username := range usernames {
			steps = append(steps, rustRequest("info", "").as("{jwt 1}").at("/user/"+username+"?fields=a"))
		}
		add("what "+viewer+" sees", steps...)
	}
	steps := []*rustStep{rustRequest("my info", ""), rustRequest("user id", ""), rustRequest("user id all guest", ""), rustRequest("username", "")}
	for _, username := range usernames {
		steps = append(steps, rustRequest("info", "").at("/user/"+username))
	}
	add("what a guest sees", append(steps, rustRequest("info", "").as("x").at("/user/SYSOP"), rustRequest("my info", "").as("x"), rustRequest("user id", "").as("x"), rustRequest("username", "").as("x"))...)

	const path = "/uservisitcount"
	add("the number of visitors", rustChange("tokens", "SYSOP", types.WEB_CLIENT_ID),
		rustRequest("visit count", "").as("{jwt 1}").answer(path, 200, `{"total":12}`), rustRequest("visit count", "").answer(path, 200, `{"total":12}`), rustRequest("visit count", "").answer(path, 200, `{}`),
		rustRequest("visit count", ""), rustRequest("visit count", "").answer(path, 403, `{"Msg":"x"}`), rustRequest("visit count", "").answer(path, 200, "x"))
}

func rustPageScenarios(add rustAdd) {
	steps, missing := []*rustStep{}, []*rustStep{}
	for _, name := range rustPages {
		missing = append(missing, rustChange("remove page", name))
	}
	for _, do := range slices.Sorted(maps.Keys(rustAccountHandlers)) {
		handler := rustAccountHandlers[do]
		if len(do) < 5 || do[:5] != "page " {
			continue
		}
		targets := []string{handler.route}
		if slices.Contains([]string{"page user", "page articles", "page class boards"}, do) {
			prefix, suffix := map[string]string{"page user": "/user/", "page articles": "/board/", "page class boards": "/cls/"}[do], map[string]string{"page articles": "/articles"}[do]
			for _, value := range []string{"..", "a.js", "%00", "%3Cb%3E"} {
				targets = append(targets, prefix+value+suffix+"?path=/etc/passwd")
			}
		}
		for _, target := range targets {
			steps = append(steps, rustRequest(do, "").at(target))
		}
		steps = append(steps, rustRequest(do, "", "Cookie", types.CSRF_TOKEN+"="+rustCSRFToken))
		missing = append(missing, rustRequest(do, ""))
	}
	add("pages", steps...)
	add("missing pages", missing...)
}
