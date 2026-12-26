package tests

import (
	"fmt"
	"math"
	"strings"
	"time"

	"github.com/golang-jwt/jwt/v5"
	"go.mongodb.org/mongo-driver/bson"
	"go.mongodb.org/mongo-driver/bson/primitive"
)

const fullScalars = `{"bool":true,"int":-5,"int8":-128,"int16":32767,"int32":2147483647,"int64":-9223372036854775808,
"uint":7,"uint8":255,"uint16":65535,"uint32":4294967295,"uint64":9223372036854775807,"float32":1.5,"float64":-2.25,
"string":"a<b>&c \u2028\u2029 \u0007\u007f\b\f\n\r\t\"\\/ \u6279 \ud83d\ude00","number":9007199254740993,"name":"SYSOP","status":3}`

const fullNested = `{"items":[{"a":1,"b":"x"},null,{}],"values":[{"a":2}],"matrix":[[{"a":3}],[],null],"inner":{"a":4,"b":""},
"inner_ptr":{"a":5},"names":["b","a"],"statuses":[1,null,2],"flags":{"\u6279":true},"counts":{"10":1},
"bytes":"AP/+","time":"2020-12-06T05:03:57.123456789+08:00","duration":1500000000,"any":{"b":[1,2.5,"x",null,true]}}`

func jsonInputs() map[string][]string {
	return map[string][]string{
		"Scalars": {
			`{}`, `null`, fullScalars, ``, ` `, `[]`, `"x"`, `1`, `true`, `{`, `{"int"`, `{"int":`, `{"int":1`, `{"int":1,`, `{"int":1}x`,
			`{"int":1} {"int":2}`, `{"int":1,}`, `{int:1}`, `{"int" 1}`, `{"int":01}`, `{"int":-}`, `{"int":1.}`, `{"int":1e}`, `{"int":tru}`,
			`{"int":nul}`, `{"string":"a` + "\n" + `"}`, `{"string":"\x"}`, `{"string":"\u12g4"}`, `{"string":"abc`, "{\"string\":\"\x01\"}",
			`{"INT":1,"iNt8":2,"STRING":"x","ſtring":"long s"}`, `{"int":1,"int":2}`, `{"int":"1"}`, `{"int":1.5}`, `{"int":1.0}`, `{"int":1e2}`,
			`{"int":null,"string":null,"bool":null}`, `{"int8":128}`, `{"int8":-129}`, `{"uint8":256}`, `{"uint8":-1}`, `{"int32":2147483648}`,
			`{"int64":9223372036854775808}`, `{"uint64":18446744073709551616}`, `{"uint":-1}`, `{"bool":1}`, `{"bool":"true"}`, `{"string":1}`,
			`{"string":{}}`, `{"string":[]}`, `{"string":true}`, `{"int":{"a":[1,2]},"string":"kept"}`, `{"int":[1],"int8":"x","string":"kept"}`,
			`{"float32":1e40}`, `{"float32":3.4028235e38}`, `{"float32":0.1}`, `{"float32":16777216}`, `{"float32":1e21}`, `{"float32":1e-7}`,
			`{"float64":1e400}`, `{"float64":"1"}`, `{"float64":0.1}`, `{"float64":1e20}`, `{"float64":1e21}`, `{"float64":1e-6}`, `{"float64":1e-7}`,
			`{"float64":123456789.125}`, `{"float64":-0.0}`, `{"float64":5e-324}`, `{"float64":1.7976931348623157e308}`,
			`{"number":"x"}`, `{"name":5}`, `{"status":300}`, `{"status":"x"}`, `{"unknown":{"a":[1,{"b":2}]},"int":3}`,
			"{\"string\":\"a\xffb\xe6\x89\"}", "{\"\xff\":1,\"int\":2}", `{"string":"\ud83d"}`, `{"string":"\ud83dx"}`, `{"string":"\ude00\ud83d\ude00"}`,
			"\ufeff{}", "\t\r\n {\"int\" : 1 } \n",
		},
		"Optional": {
			`{}`, `{"bool":true,"int":1,"uint8":2,"float64":0.5,"string":"s","name":"n","items":[1,2],"bytes":"YWJj","pointer":0,"inner":{"a":1},"inner_ptr":{},"time":"2020-01-02T03:04:05Z","flags":{"a":false},"any":0}`,
			`{"items":[],"bytes":"","flags":{},"any":null,"inner_ptr":null}`, `{"any":""}`, `{"any":false}`, `{"any":[]}`, `{"any":12345678901}`, `{"any":1.5}`,
			`{"time":"0001-01-01T00:00:00Z"}`,
		},
		"Nested": {
			`{}`, fullNested, `{"flags":{"z":true,"a":false,"\u6279":true},"counts":{"10":1,"9":2},"any":{"b":1,"a":{}}}`, `{"items":{}}`, `{"items":[1]}`, `{"items":[{"a":"x"}]}`, `{"values":[{"b":1}]}`, `{"matrix":[[{"a":[]}]]}`, `{"inner":[]}`,
			`{"inner":{"a":"x","b":"kept"}}`, `{"inner_ptr":5}`, `{"inner_ptr":{"a":true}}`, `{"names":[1]}`, `{"names":"x"}`, `{"statuses":["x"]}`,
			`{"flags":[]}`, `{"flags":{"a":1}}`, `{"counts":{"a":"x","b":2}}`, `{"counts":null,"items":null,"bytes":null,"time":null,"any":null}`,
			`{"bytes":"@@"}`, `{"bytes":"YQ"}`, `{"bytes":"YQ==\n"}`, `{"bytes":5}`, `{"bytes":[1,2,255]}`, `{"bytes":[256]}`, `{"bytes":{}}`,
			`{"time":"x"}`, `{"time":5}`, `{"time":"2020-13-01T00:00:00Z"}`, `{"time":"2020-02-30T00:00:00Z"}`, `{"time":"2020-01-01T00:00:00"}`, `{"time":"2020-01-01T00:00:00.5-03:30"}`,
			`{"time":""}`, `{"duration":"1s"}`, `{"any":"<&>"}`, `{"any":1e30}`, `{"any":[[],{},"\ud800"]}`,
			`{"items":[{"a":1,"b":"x"},{"a":2}],"items":[{"b":"y"}]}`, `{"counts":{"a":1},"counts":{"b":2}}`,
		},
		"NoTags": {
			`{"ClientID":"a","Hidden":"h","-":"d","Kk":1,"Ss":2,"NanoTS":3}`, `{"clientid":"a","\u212aK":1,"\u017fs":2,"nanots":3}`, `{"CLIENTID":5}`,
		},
		"Ints":    {`[1,2,3]`, `[1,"x",3]`, `null`, `[]`, `{}`, `[1,2`, `[1 2]`, `[1,]`, `]`},
		"Any":     {`null`, `true`, `"x"`, `1`, `-1.50`, `123456789012345678901234567890`, `[1,[2,{"b":1,"a":2}]]`, `{"z":1,"a":"<"}`, `nope`, `1e999`},
		"String":  {`"x"`, `5`, `null`, `"\u0000\u001f"`},
		"Float64": {`0`, `1`, `-1`, `100000000000000000000`, `1000000000000000000000`, `0.000001`, `0.0000001`, `123.456`, `3.0`},
		"Float32": {`0`, `0.1`, `3.1415927`, `1e10`, `1e-10`},
	}
}

func queryInputs() map[string][]string {
	scalar := func(name string, values ...string) []string {
		inputs := []string{}
		for _, value := range values {
			inputs = append(inputs, name+"="+value)
		}
		return inputs
	}
	scalars := []string{"", "string=a+b%20c%26&name=%E6%89%B9", "string=a&string=b", "string", "string=%zz", "string=%4", "string=%", "a;b=1&int=3", "&&int=3&", "=x&int=4", "INT=5", "int=1&bool=x&int8=y"}
	scalars = append(scalars, scalar("bool", "", "1", "t", "TRUE", "yes", "false")...)
	scalars = append(scalars, scalar("int", "", "-5", "%2B5", "1_000", "0x10", "010", "1.5", "x", "9223372036854775808")...)
	scalars = append(scalars, scalar("int8", "127", "128", "-129")...)
	scalars = append(scalars, scalar("int32", "2147483648")...)
	scalars = append(scalars, scalar("uint8", "", "255", "256", "-1", "x")...)
	scalars = append(scalars, scalar("uint64", "9223372036854775807", "18446744073709551616")...)
	scalars = append(scalars, scalar("float32", "", "1.5", "1e40", "x")...)
	scalars = append(scalars, scalar("float64", "", "1e5", "1e400", "inf", "x", "1_0")...)
	scalars = append(scalars, scalar("number", "12", "x")...)
	scalars = append(scalars, scalar("status", "3", "x")...)
	return map[string][]string{
		"Scalars":  scalars,
		"Defaults": {"", "limit=", "limit=5&desc=false", "limit=x", "desc=", "names=", "names=x&names=y", "numbers=1&numbers=2", "numbers=1&numbers=x", "numbers=", "pointer=", "pointer=4", "pointer=x", "Plain=p", "plain=p", "a=3", "a=3&b=x", "b=x", "a=x", "start_idx=abc", "Time=2020-01-02T03:04:05Z", "Time=", "Time=x", "inner={}", "Inner={\"a\":5}", "Ptr={\"a\":6}", "Inner=x"},
		"Required": {"", "client_id=a", "client_id=&bid=0", "client_id=a&bid=1&pointer=false&names=x", "client_id=a&bid=1&pointer=false&names=", "bid=x"},
		"NoTags":   {"ClientID=a&Hidden=h&dash=d&Kk=1&NanoTS=2"},
	}
}

func bsonInputs() []Case {
	id, _ := primitive.ObjectIDFromHex("5f9f1b9b9b9b9b9b9b9b9b9b")
	when := time.Date(2020, 1, 2, 3, 4, 5, 678900000, time.UTC)
	values := []any{
		nil, true, false, int32(5), int32(-1), int32(300), int64(5), int64(1) << 40, 2.0, 2.5, 0.1, 1e300, math.NaN(), "x", "", "a\xffb", []byte("bin"), primitive.Binary{Subtype: 2, Data: []byte("old")},
		primitive.Binary{Subtype: 5, Data: []byte("md5")}, when, primitive.Timestamp{T: 5, I: 6}, id, bson.A{int32(1)}, bson.D{{Key: "a", Value: int32(1)}}, primitive.Undefined{}, primitive.Symbol("sym"),
		primitive.Regex{Pattern: "a", Options: "i"}, primitive.MinKey{},
	}
	cases := []Case{}
	for _, field := range []string{"bool", "int", "int8", "int64", "uint8", "uint32", "uint64", "float32", "float64", "string", "number", "status"} {
		for _, value := range values {
			cases = append(cases, bsonCase("Scalars", bson.D{{Key: field, Value: value}}))
		}
	}
	for _, field := range []string{"items", "values", "inner", "inner_ptr", "names", "flags", "counts", "bytes", "time", "duration"} {
		for _, value := range values {
			// The error message would quote the raw byte, which the port prints as U+FFFD.
			if field == "time" && value == "a\xffb" {
				continue
			}
			cases = append(cases, bsonCase("Nested", bson.D{{Key: field, Value: value}}))
		}
	}
	return append(cases,
		bsonCase("Nested", bson.D{{Key: "items", Value: bson.A{bson.D{{Key: "a", Value: "x"}}}}}),
		bsonCase("Nested", bson.D{{Key: "items", Value: bson.A{nil, bson.D{{Key: "a", Value: int32(1)}, {Key: "b", Value: "y"}}}}}),
		bsonCase("Nested", bson.D{{Key: "matrix", Value: bson.A{bson.A{bson.D{{Key: "a", Value: int64(1)}}}, bson.A{}, nil}}}),
		bsonCase("Nested", bson.D{{Key: "flags", Value: bson.D{{Key: "x", Value: true}, {Key: "a", Value: false}}}}),
		bsonCase("Nested", bson.D{{Key: "inner", Value: bson.D{{Key: "b", Value: int32(5)}}}}),
		bsonCase("Nested", bson.D{{Key: "ITEMS", Value: bson.A{}}, {Key: "unknown", Value: 1}}),
		bsonCase("NoTags", bson.D{{Key: "clientid", Value: "a"}, {Key: "nanots", Value: int64(3)}, {Key: "Kk", Value: int32(1)}, {Key: "hidden", Value: "h"}, {Key: "dash", Value: "d"}}),
		bsonCase("Optional", bson.D{{Key: "any", Value: int32(5)}}),
		bsonCase("Optional", bson.D{{Key: "any", Value: "x"}, {Key: "items", Value: bson.A{int32(1)}}}),
		bsonCase("Optional", bson.D{}),
	)
}

func allCases() []Case {
	cases := []Case{}
	inputs := jsonInputs()
	for _, typeName := range []string{"Scalars", "Optional", "Nested", "NoTags", "Ints", "Any", "String", "Float64", "Float32"} {
		for _, input := range inputs[typeName] {
			cases = append(cases, decodeCase(typeName, input))
		}
	}

	bodies := map[string][]string{
		"Scalars":       {``, ` `, `{}`, `{"int":1} trailing`, `{"int":"x"}`, `{`, `nope`, `null`},
		"Required":      {`{}`, `{"client_id":"","bid":0,"pointer":null,"names":null}`, `{"client_id":"a","bid":1,"pointer":false,"names":[]}`, `{"client_id":"a"}`, `{"client_id":5}`},
		"RequiredOuter": {`{}`, `{"inner":{"client_id":"a"},"ptr":{}}`, `{"inner":{"client_id":"a","bid":1,"pointer":true,"names":["x"]},"ptr":null}`},
	}
	for _, typeName := range []string{"Scalars", "Required", "RequiredOuter"} {
		for _, body := range bodies[typeName] {
			cases = append(cases, bindJSONCase(typeName, body))
		}
	}

	queries := queryInputs()
	for _, typeName := range []string{"Scalars", "Defaults", "Required", "NoTags"} {
		for _, rawQuery := range queries[typeName] {
			cases = append(cases, bindQueryCase(typeName, rawQuery))
		}
	}
	for _, form := range [][2]string{{"", ""}, {"string=q", ""}, {"string=q", "string=b"}, {"int=1", "string=b"}, {"int=%zz", ""}, {"", "int=%zz"}, {"a;b", "int=%zz"}, {"int=5", "x;y"}, {"", `{"int":5}`}} {
		cases = append(cases, bindFormCase("Scalars", form[0], form[1]))
	}
	for _, params := range []map[string][]string{{}, {"client_id": {"a"}, "bid": {"3"}, "pointer": {"true"}, "names": {"x"}}, {"client_id": {"a"}, "bid": {"x"}}, {"client_id": {""}}} {
		cases = append(cases, bindURICase("Required", params))
	}
	cases = append(cases, bindURICase("Scalars", map[string][]string{"int": {"5"}, "string": {"a/b c"}, "uint32": {"4294967296"}}))

	for _, input := range oidcInputs() {
		cases = append(cases, decodeCase("Oidc", input))
	}
	cases = append(cases,
		bsonCase("Oidc", bson.D{{Key: "app", Value: 2}, {Key: "token", Value: 1}, {Key: "apps", Value: bson.A{0, 1, 2, 3}}}),
		bsonCase("Oidc", bson.D{{Key: "challenges", Value: bson.D{{Key: "challenge", Value: "c"}, {Key: "method", Value: "S256"}}}, {Key: "grants", Value: bson.A{"implicit"}}}),
		bsonCase("Oidc", bson.D{{Key: "locale", Value: bson.D{}}, {Key: "locales", Value: bson.A{bson.D{}}}}),
		bsonCase("Oidc", bson.D{{Key: "locale", Value: nil}}),
		bsonCase("Oidc", bson.D{{Key: "locale", Value: "en"}}),
	)
	cases = append(cases, unencodableCases()...)
	cases = append(cases, truncatedCases()...)
	return append(cases, bsonInputs()...)
}

// unencodableCases are values that Go reads but cannot write as JSON, as BSON, or both.
func unencodableCases() []Case {
	cases := []Case{}
	for _, number := range []string{"nan", "NaN", "-nan", "%2Bnan", "inf", "-inf", "%2BInf", "infinity", "-Infinity", "infinit", "nanx", "-", ""} {
		cases = append(cases, bindQueryCase("Scalars", "float64="+number), bindFormCase("Scalars", "", "float32="+number))
	}
	for _, number := range []string{"9223372036854775807", "9223372036854775808", "18446744073709551615"} {
		cases = append(cases, decodeCase("Scalars", `{"uint64":`+number+`}`), decodeCase("Scalars", `{"uint":`+number+`}`))
	}
	for _, input := range []string{
		`{"flags":{"a\u0000b":true}}`, `{"counts":{"\u0000":1}}`, `{"any":{"a\u0000":1}}`, `{"any":[{"b":{"\u0000":null}}]}`,
		`{"any":{"$oid":"5f9f1b9b9b9b9b9b9b9b9b9b"}}`, `{"any":{"$numberLong":"x"}}`, `{"any":{"$numberDouble":"NaN"}}`,
	} {
		cases = append(cases, decodeCase("Nested", input))
	}
	for _, zone := range []string{"+23:59", "+24:00", "-24:00", "+23:60", "-23:60", "+24:60", "+24:59", "-00:00", "+00:60"} {
		cases = append(cases, decodeCase("Nested", `{"time":"2020-01-02T03:04:05`+zone+`"}`))
	}
	for _, millis := range []int64{
		-1, 253402300799999, 253402300800000, -62135596800000, -62167219200000, -62167219200001, 8210266876799999, 8210266876800000,
		-8334601228800001, 9223372036854775, math.MaxInt64, math.MinInt64,
	} {
		cases = append(cases, bsonCase("Nested", bson.D{{Key: "time", Value: primitive.DateTime(millis)}}), bsonCase("Nested", bson.D{{Key: "time", Value: millis}}))
	}
	return cases
}

func truncatedCases() []Case {
	const scalars = `{"int":-1,"int8":1.5e+3,"bool":true,"x":[null,false,{}],"string":"a\u00e9\n"}`
	cases := []Case{}
	for end := range scalars {
		cases = append(cases, decodeCase("Scalars", scalars[:end]), bindJSONCase("Scalars", scalars[:end]))
	}
	for _, input := range []string{"-", "1.", "1e", "1e+", "tru", "n", `"`, `"\`, `"\u1`, "[", "[1", "[1,", "12", "1.5 "} {
		cases = append(cases, decodeCase("Any", input), bindJSONCase("Any", input))
	}
	return cases
}

func allTokens() []TokenCase {
	const now = 1_600_000_000
	hs256 := jwt.SigningMethodHS256
	cases := []TokenCase{}
	for _, seconds := range []float64{-1, -0.5, 0, 0.5, 0.75, 1, 1.5, 2} {
		cases = append(cases,
			tokenCase(fmt.Sprintf("expires after %v seconds", seconds), hs256, TokenSecret, jwt.MapClaims{"exp": now + seconds}, now),
			tokenCase(fmt.Sprintf("expires after %v seconds, read between two seconds", seconds), hs256, TokenSecret, jwt.MapClaims{"exp": now + seconds}, now+0.25),
			tokenCase(fmt.Sprintf("starts after %v seconds", seconds), hs256, TokenSecret, jwt.MapClaims{"nbf": now + seconds}, now),
		)
	}
	return append(cases,
		tokenCase("no claims", hs256, TokenSecret, jwt.MapClaims{}, now),
		tokenCase("other claims", hs256, TokenSecret, jwt.MapClaims{"iat": now + 5, "aud": 5, "iss": 5, "sub": 5}, now),
		tokenCase("exp is a string", hs256, TokenSecret, jwt.MapClaims{"exp": "1600000005"}, now),
		tokenCase("exp is null", hs256, TokenSecret, jwt.MapClaims{"exp": nil}, now),
		tokenCase("nbf is a string", hs256, TokenSecret, jwt.MapClaims{"nbf": "1"}, now),
		tokenCase("negative exp", hs256, TokenSecret, jwt.MapClaims{"exp": -5}, now),
		tokenCase("HS384", jwt.SigningMethodHS384, TokenSecret, jwt.MapClaims{"exp": now + 5}, now),
		tokenCase("HS512", jwt.SigningMethodHS512, TokenSecret, jwt.MapClaims{"exp": now + 5}, now),
		tokenCase("no signature", jwt.SigningMethodNone, "", jwt.MapClaims{"exp": now + 5}, now),
		tokenCase("another secret", hs256, "another", jwt.MapClaims{"exp": now + 5}, now),
	)
}

func oidcInputs() []string {
	inputs := []string{
		`{}`,
		`{"challenges":{"Challenge":"abc","Method":"S256"},"mode":"query","type":"id_token token","grants":["authorization_code"]}`,
		`{"locales":["zh-TW","en"]}`, `{"locales":null,"locale":null}`, `{"locale":1}`, `{"locale":["en"]}`,
	}
	for _, tag := range []string{"en", "EN", "en-us", "en_US", "zh-tw", "zh-hant-tw", "ZH-HANT-HK", "ja-JP", "und", "", "e", "english-us-toolongsubtag", "en us", "1n", "zh TW", "\u4e2d\u6587"} {
		inputs = append(inputs, `{"locale":"`+tag+`"}`)
	}
	return inputs
}

func allTimes() []TimeCase {
	const (
		date     = "2006/01/02"
		dateMin  = "2006/01/02 15:04"
		yearTime = "01/02/2006 15:04:05"
	)
	inputs := map[string][]string{
		date:     {"2020/01/02", "2020/1/2", "2020/02/30", "2019/02/29", "2020/02/29", "", "x", "2020/13/01", "2020/00/01", "2020/01/00", "2020/01/02 ", "2020-01-02", "0000/01/01", "2020/01/02x", "20200102", "1975/04/01", "1975/10/01", "1945/09/21"},
		dateMin:  {"2020/01/02 03:04", "2020/01/02 3:04", "2020/01/02  03:04", "2020/01/02 24:00", "2020/01/02 23:60", "2020/01/02 03:4", "2020/01/02", "2020/01/0203:04", "1979/07/01 00:30", "1979/09/30 23:30"},
		yearTime: {"01/02/2020 03:04:05", "01/02/2020 03:04:05.123", "01/02/2020 03:04:05,5", "01/02/2020 03:04:05.", "01/02/2020 03:04:60", "13/02/2020 03:04:05", "01/02/20 03:04:05", "01/02/2020 03:04", "01/02/2020 03:04:05 PM", "02/29/2021 00:00:00", "01/02/2020 03:04:\u6279"},
		time.RFC3339: {
			"2020-01-02T03:04:05Z", "2020-01-02T03:04:05+08:00", "2020-01-02T03:04:05-0800", "2020-01-02T03:04:05+25:00", "2020-01-02T03:04:05+08:61",
			"2020-01-02T03:04:05+24:00", "2020-01-02T03:04:05-24:00", "2020-01-02T03:04:05+23:60", "2020-01-02T03:04:05-24:60", "2020-01-02T03:04:05+24:61", "2020-01-02T03:04:05", "2020-01-02T03:04:05.123456789123Z", "2020-01-02t03:04:05z", "9999-12-31T23:59:59Z", strings.Repeat("1", 40), "\"",
		},
	}
	cases := []TimeCase{}
	for _, layout := range []string{date, dateMin, yearTime, time.RFC3339} {
		for _, value := range inputs[layout] {
			for _, location := range []string{"Asia/Taipei", "UTC"} {
				if layout == time.RFC3339 && !strings.HasPrefix(value, "2020-01-02T03:04:05") && location == "UTC" {
					continue
				}
				cases = append(cases, timeCase(layout, value, location))
			}
		}
	}
	// Local times that a daylight saving change skips or repeats.
	for _, value := range []string{"2021/03/14 01:59", "2021/03/14 02:30", "2021/03/14 03:00", "2021/11/07 00:59", "2021/11/07 01:30", "2021/11/07 02:00"} {
		cases = append(cases, timeCase(dateMin, value, "America/New_York"))
	}
	return cases
}
