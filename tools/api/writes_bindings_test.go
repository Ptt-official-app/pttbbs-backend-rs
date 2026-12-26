package api

import (
	"maps"
	"net/http/httptest"
	"net/url"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

// rustBindingCase is what the params of a handler are after a query or a form has been bound to them.
type rustBindingCase struct {
	Params string `json:"params"`
	// Kind is `query`, `form` or `json`.
	Kind  string `json:"kind"`
	Text  string `json:"text"`
	Bound string `json:"bound"`
	Error string `json:"error"`
}

var rustWriteParams = map[string]func() any{
	"CreateArticleParams":  func() any { return &CreateArticleParams{} },
	"EditArticleParams":    func() any { return &EditArticleParams{} },
	"CrossPostParams":      func() any { return &CrossPostParams{} },
	"DeleteArticlesParams": func() any { return &DeleteArticlesParams{} },
	"CreateCommentParams":  func() any { return &CreateCommentParams{} },
	"ReplyCommentsParams":  func() any { return &ReplyCommentsParams{} },
	"DeleteCommentsParams": func() any { return &DeleteCommentsParams{} },
	"CreateRankParams":     func() any { return &CreateRankParams{} },
	"ReplyCommentParams":   func() any { return &apitypes.ReplyCommentParams{} },
	"DeleteCommentParams":  func() any { return &apitypes.DeleteCommentParams{} },
}

var rustBindingKey = regexp.MustCompile("^[A-Za-z]*")

func rustBind(each *rustBindingCase) {
	params := rustWriteParams[each.Params]()
	request := httptest.NewRequest("POST", "/", strings.NewReader(each.Text))
	context, _ := gin.CreateTestContext(httptest.NewRecorder())
	context.Request = request
	var err error
	switch each.Kind {
	case "query":
		request.URL.RawQuery = each.Text
		err = context.ShouldBindQuery(params)
	case "form":
		request.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		err = context.ShouldBind(params)
	default:
		err = context.ShouldBindJSON(params)
	}
	if err != nil {
		each.Error = err.Error()
	}
	each.Bound = rustJSON(params)
}

// TestRustWriteBindings writes how gin reads the params of the handlers that write.
func TestRustWriteBindings(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	item := `{"cid":"c1","reason":"因為","content":[[{"text":"a","color0":{"foreground":31}}],[],null]}`
	values := map[string][]string{
		"list":    {"", "x", "null", "[]", "{}", item, "[" + item + "]", `{"cid":1}`, `{"CID":"c1"}`, item + "x"},
		"aids":    {"", "M.1.A.001", " M.1.A.001 ", "M.1.A.001,M.2.A.002", `["M.1.A.001"]`, "null"},
		"content": {"", "text", "推文 <&>", " a ", "[]", "[[]]", `[{"text":"a"}]`, `[[{"text":"a"}]]`, "null", `{"text":"a"}`},
		"cid":     {"", "c1", " c1 ", "null"}, "reason": {"", "因為", " a "}, "class": {"問卦"}, "title": {"", "標題 <&>", " a "}, "xbid": {"", "other", " other "},
		"type": {"", "1", " 1 ", "-1", "255", "256", "x"},
		"rank": {"", "1", "-1", " 1 ", "2", "9223372036854775808", "1.0", "x"},
	}
	texts := []string{""}
	for key, items := range values {
		for _, item := range items {
			texts = append(texts, url.Values{key: {item}}.Encode())
			if len(items) > 4 {
				texts = append(texts, url.Values{key: {item, items[len(items)-1]}}.Encode(), url.Values{key: {items[len(items)/2], item}}.Encode())
			}
		}
		texts = append(texts, key, key+"[]=1", key+"[0]=1", key+"[0][cid]=c1&"+key+"[0][reason]=a", key+".cid=c1", key+"=%", strings.ToUpper(key)+"=1")
	}
	texts = append(texts, "cid=c1&reason=a&content=%5B%5D", "list[0].cid=c1&list[0].reason=a", "list=%7B%22cid%22%3A%22c1%22%7D&cid=c2", "type=2&content=a&title=b&class=c&rank=1")
	bodies := []string{
		"", "null", "{}", "[]", "1", `{"list":null}`, `{"list":[]}`, `{"list":[null]}`, `{"list":[` + item + `]}`, `{"list":` + item + `}`, `{"list":["c1"]}`, `{"LIST":[{"Cid":"c1"}]}`, item,
		`{"cid":null,"reason":null,"content":null}`, `{"cid":1}`, `{"content":"a"}`, `{"content":["a"]}`, `{"content":[[null]]}`,
		`{"aids":["M.1.A.001",""]}`, `{"aids":[]}`, `{"aids":null}`, `{"aids":"a"}`, `{"aids":[1]}`, `{"xbid":"other","type":2,"rank":-1,"title":"a","class":"b"}`,
		`{"type":255}`, `{"type":256}`, `{"rank":9223372036854775808}`, `{"rank":1.0}`, `{"rank":"1"}`, `{"rank":1} x`, `{"rank":1}{"rank":0}`,
	}
	cases := []*rustBindingCase{}
	for _, name := range slices.Sorted(maps.Keys(rustWriteParams)) {
		fields := rustJSON(rustWriteParams[name]())
		for _, text := range slices.Compact(slices.Sorted(slices.Values(texts))) {
			key := strings.ToLower(rustBindingKey.FindString(text))
			if text != "" && !strings.Contains(fields, `"`+key+`"`) {
				continue
			}
			for _, kind := range []string{"query", "form"} {
				cases = append(cases, &rustBindingCase{Params: name, Kind: kind, Text: text})
			}
		}
		for _, body := range bodies {
			cases = append(cases, &rustBindingCase{Params: name, Kind: "json", Text: body})
		}
	}
	for _, each := range cases {
		rustBind(each)
	}
	require.NotEmpty(t, cases)
	writeRustJSON(t, "writes_bindings.json", cases)
}
