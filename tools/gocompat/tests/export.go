package tests

import (
	"bytes"
	"encoding/hex"
	"encoding/json"
	"math"
	"net/http"
	"net/url"
	"strings"
	"time"
	_ "time/tzdata"

	"github.com/gin-gonic/gin/binding"
	"github.com/golang-jwt/jwt/v5"
	"github.com/google/go-querystring/query"
	"go.mongodb.org/mongo-driver/bson"
)

// Case is one line of tests/fixtures/gocompat/cases.json. Bytes are written as hex.
type Case struct {
	Op    string `json:"op"`
	Type  string `json:"type"`
	Input string `json:"input"`
	// Body is the request body of a form binding.
	Body  string `json:"body,omitempty"`
	Error string `json:"error,omitempty"`
	JSON  string `json:"json,omitempty"`
	BSON  string `json:"bson,omitempty"`
	Query string `json:"query,omitempty"`
	// The errors of json.Marshal and bson.Marshal.
	JSONError string `json:"json_error,omitempty"`
	BSONError string `json:"bson_error,omitempty"`
}

// TokenCase tells whether ParseJwt accepts a token at a certain time.
type TokenCase struct {
	Name    string  `json:"name"`
	Raw     string  `json:"raw"`
	Now     float64 `json:"now"`
	IsValid bool    `json:"is_valid"`
}

type TimeCase struct {
	Layout   string `json:"layout"`
	Value    string `json:"value"`
	Location string `json:"location"`
	Error    string `json:"error,omitempty"`
	Unix     int64  `json:"unix,omitempty"`
	Nano     int64  `json:"nano,omitempty"`
	Format   string `json:"format,omitempty"`
}

type Fixtures struct {
	Cases  []Case      `json:"cases"`
	Times  []TimeCase  `json:"times"`
	Tokens []TokenCase `json:"tokens"`
}

func errorText(err error) string {
	if err == nil {
		return ""
	}
	return err.Error()
}

func hexString(text string) string { return hex.EncodeToString([]byte(text)) }

// describe records every encoding of the value, also after a failed decode, because Go keeps
// the fields that were decoded before the error.
func (c *Case) describe(value any) {
	out, err := json.Marshal(value)
	c.JSONError = errorText(err)
	c.JSON = hex.EncodeToString(out)

	switch c.Type {
	case "Ints", "Any", "String", "Float64", "Float32":
		return
	}
	raw, err := bson.Marshal(value)
	c.BSONError = errorText(err)
	if !hasRandomOrder(value) {
		c.BSON = hex.EncodeToString(raw)
	}

	values, err := query.Values(value)
	if err != nil {
		panic(err)
	}
	c.Query = values.Encode()
}

// The driver writes the keys of a Go map in random order, so such documents cannot be compared.
func hasRandomOrder(value any) bool {
	nested, ok := value.(*Nested)
	if !ok {
		return false
	}
	object, _ := nested.Any.(map[string]any)
	return len(nested.Flags) > 1 || len(nested.Counts) > 1 || len(object) > 1
}

func decodeCase(typeName string, input string) Case {
	c := Case{Op: "json", Type: typeName, Input: hexString(input)}
	value := newValue[typeName]()
	c.Error = errorText(json.Unmarshal([]byte(input), value))
	c.describe(value)
	return c
}

func bindJSONCase(typeName string, body string) Case {
	c := Case{Op: "bind_json", Type: typeName, Input: hexString(body)}
	value := newValue[typeName]()
	request, _ := http.NewRequest("POST", "/", strings.NewReader(body))
	c.Error = errorText(binding.JSON.Bind(request, value))
	c.describe(value)
	return c
}

func bindQueryCase(typeName string, rawQuery string) Case {
	c := Case{Op: "bind_query", Type: typeName, Input: hexString(rawQuery)}
	value := newValue[typeName]()
	request := &http.Request{Method: "GET", URL: &url.URL{Path: "/", RawQuery: rawQuery}}
	c.Error = errorText(binding.Query.Bind(request, value))
	c.describe(value)
	return c
}

func bindFormCase(typeName string, rawQuery string, body string) Case {
	c := Case{Op: "bind_form", Type: typeName, Input: hexString(rawQuery), Body: hexString(body)}
	value := newValue[typeName]()
	request, _ := http.NewRequest("POST", "/", strings.NewReader(body))
	request.URL.RawQuery = rawQuery
	request.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	c.Error = errorText(binding.Form.Bind(request, value))
	c.describe(value)
	return c
}

func bindURICase(typeName string, params map[string][]string) Case {
	input, _ := json.Marshal(params)
	c := Case{Op: "bind_uri", Type: typeName, Input: hexString(string(input))}
	value := newValue[typeName]()
	c.Error = errorText(binding.Uri.BindUri(params, value))
	c.describe(value)
	return c
}

func bsonCase(typeName string, document any) Case {
	raw, err := bson.Marshal(document)
	if err != nil {
		panic(err)
	}
	c := Case{Op: "bson", Type: typeName, Input: hex.EncodeToString(raw)}
	value := newValue[typeName]()
	c.Error = errorText(bson.Unmarshal(raw, value))
	c.describe(value)
	return c
}

func timeCase(layout string, value string, location string) TimeCase {
	c := TimeCase{Layout: layout, Value: value, Location: location}
	loc, err := time.LoadLocation(location)
	if err != nil {
		panic(err)
	}
	parsed, err := time.ParseInLocation(layout, value, loc)
	c.Error = errorText(err)
	if err == nil {
		c.Unix = parsed.Unix()
		c.Nano = parsed.UnixNano()
		c.Format = parsed.Format(time.RFC3339Nano)
	}
	return c
}

const TokenSecret = "secret"

// tokenCase parses like ParseJwt of the backend, only with a clock that stands still.
func tokenCase(name string, method jwt.SigningMethod, secret string, claims jwt.MapClaims, now float64) TokenCase {
	var key any = []byte(secret)
	if method == jwt.SigningMethodNone {
		key = jwt.UnsafeAllowNoneSignatureType
	}
	raw, err := jwt.NewWithClaims(method, claims).SignedString(key)
	if err != nil {
		panic(err)
	}
	seconds, fraction := math.Modf(now)
	clock := func() time.Time { return time.Unix(int64(seconds), int64(fraction*1e9)) }
	_, err = jwt.Parse(raw, func(*jwt.Token) (any, error) { return []byte(TokenSecret), nil }, jwt.WithTimeFunc(clock))
	return TokenCase{Name: name, Raw: raw, Now: now, IsValid: err == nil}
}

func Export() []byte {
	fixtures := Fixtures{Cases: allCases(), Times: allTimes(), Tokens: allTokens()}
	out := &bytes.Buffer{}
	encoder := json.NewEncoder(out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", " ")
	if err := encoder.Encode(fixtures); err != nil {
		panic(err)
	}
	return out.Bytes()
}
