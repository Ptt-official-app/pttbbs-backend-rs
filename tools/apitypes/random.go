package main

import (
	"math"
	"math/rand/v2"
	"reflect"
	"slices"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
)

type random struct {
	*rand.Rand
}

func pick[T any](r random, items ...T) T {
	return items[r.IntN(len(items))]
}

func (r random) text() string {
	return pick(r,
		"", "", "abcd", "SYSOP", "[問題] 然後呢？～", "<a href=\"x\">&'\\/</a>", "\u2028\u2029\u007f\u0000\u0001\b\f\n\r\t",
		"😀\ufffd", "R: 測試\r", "#^@:",
	)
}

// bytes is the value of a field that is cut out of the bytes of an article. The other texts are
// always UTF-8.
func (r random) bytes() string {
	return pick(r, r.text(), "a\xa4\xa4 \xff中\xe4\xb8", "\xed\xa0\x80\xf4\x90\x80\x80\xc0\xaf")
}

var bytesFields = map[reflect.Type][]string{
	reflect.TypeFor[schema.Comment]():        {"Owner", "IP", "Host", "TheDate"},
	reflect.TypeFor[schema.CommentSummary](): {"Owner"},
	reflect.TypeFor[types.Rune]():            {"Utf8", "DBCSStr"},
}

// convertible is a text that both versions convert to the same Big5, see docs/differences.md.
func (r random) convertible() string {
	return pick(r, "", "abcd", "誤植", " 然後呢？～", "\u2603é\u3000", "(\x1b[1m)\n", "\r", "R: 測試\r")
}

// convertibleBytes may also have the start of a character before an ASCII one.
func (r random) convertibleBytes() string {
	return pick(r, r.convertible(), "\xe4\xb8  ", "\xc3  ")
}

func (r random) integer() int64 {
	return pick(r, 0, 0, 1, -1, 7, 200, -999999999, 1000000000, 1234567890123456789, math.MaxInt32, math.MinInt64, math.MaxInt64, r.Int64())
}

func (r random) boardID() bbs.BBoardID {
	return pick(r, bbs.BBoardID("1_board"), "10_WhoAmI", "10_WhoAmI", "20000_a_b", "3_", "10_name_of_a_long_board", "5_看板看板", "0_x", "board", "x_board", "")
}

func (r random) articleID() bbs.ArticleID {
	return pick(r, bbs.ArticleID("1VrooM21"), "19bWBI4Z", "19bWBI4ZSYSOP", "00000000", "________", "中文中文", "1VrooM2", "")
}

func (r random) userID() bbs.UUserID {
	return pick(r, bbs.UUserID("SYSOP"), "teemocogs", "", "a<b")
}

// fill sets every field to a random value. Runes may be nil and slices may be nil or empty.
func (r random) fill(value reflect.Value) {
	switch value.Interface().(type) {
	case bbs.BBoardID:
		value.SetString(string(r.boardID()))
		return
	case bbs.ArticleID:
		value.SetString(string(r.articleID()))
		return
	case ptttype.CommentType:
		value.SetUint(uint64(r.IntN(10)))
		return
	}
	switch value.Kind() {
	case reflect.String:
		value.SetString(r.text())
	case reflect.Bool:
		value.SetBool(r.IntN(2) == 0)
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		value.Set(reflect.ValueOf(r.integer()).Convert(value.Type()))
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		value.Set(reflect.ValueOf(r.integer()).Convert(value.Type()))
	case reflect.Struct:
		for idx := range value.NumField() {
			if slices.Contains(bytesFields[value.Type()], value.Type().Field(idx).Name) {
				value.Field(idx).SetString(r.bytes())
				continue
			}
			r.fill(value.Field(idx))
		}
	case reflect.Slice:
		if r.IntN(4) == 0 {
			value.SetZero()
			return
		}
		value.Set(reflect.MakeSlice(value.Type(), r.IntN(3), 3))
		for idx := range value.Len() {
			r.fill(value.Index(idx))
		}
	case reflect.Pointer:
		if value.Type() == reflect.TypeFor[*types.Rune]() && r.IntN(16) == 0 {
			return
		}
		value.Set(reflect.New(value.Type().Elem()))
		r.fill(value.Elem())
	default:
		panic("unable to fill " + value.Type().String())
	}
}

func filled[T any](r random) *T {
	value := new(T)
	r.fill(reflect.ValueOf(value).Elem())
	return value
}
