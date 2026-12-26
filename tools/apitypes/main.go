// Command apitypes writes what the functions of the apitypes package return, for random arguments
// and for those at a boundary, as a sequence of BSON documents. src/apitypes/go_cases_test.rs makes
// the same calls.
//
//	apitypes <number of random cases of each function> <seed>
package main

import (
	"bufio"
	"encoding/json"
	"math/rand/v2"
	"os"
	"strconv"

	pttbbstypes "github.com/Ptt-official-app/go-pttbbs/types"
	"github.com/Ptt-official-app/pttbbs-backend/apitypes"
	"github.com/Ptt-official-app/pttbbs-backend/mock"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"go.mongodb.org/mongo-driver/bson"
)

// jsonText is a result that is compared as JSON, byte by byte.
type jsonText string

func toJSON(value any) jsonText {
	text, err := json.Marshal(value)
	must(err)
	return jsonText(text)
}

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func errorText(err error) string {
	if err == nil {
		return ""
	}
	return err.Error()
}

type settings struct {
	IsAllGuest       bool              `bson:"is_all_guest"`
	ServiceMode      types.ServiceMode `bson:"service_mode"`
	IsCarriageReturn bool              `bson:"is_carriage_return"`
}

var defaultSettings = settings{ServiceMode: types.TEST, IsCarriageReturn: true}

func (s settings) use() {
	pttbbstypes.IS_ALL_GUEST = s.IsAllGuest
	types.SERVICE_MODE = s.ServiceMode
	types.IS_CARRIAGE_RETURN = s.IsCarriageReturn
}

// results returns nil if the function panics.
func (f function) results(args []any) (results []any) {
	defer func() {
		if recover() != nil {
			results = nil
		}
	}()
	return f.call(args)
}

func writeCase(out *bufio.Writer, f function, settings settings, args []any) {
	settings.use()
	// A function may change its arguments, so they are encoded before the call.
	arguments, err := bson.Marshal(bson.D{{Key: "args", Value: args}})
	must(err)
	encoded, err := bson.Marshal(bson.D{
		{Key: "function", Value: f.name},
		{Key: "settings", Value: settings},
		{Key: "args", Value: bson.Raw(arguments).Lookup("args")},
		{Key: "results", Value: f.results(args)},
	})
	must(err)
	_, err = out.Write(encoded)
	must(err)
}

func main() {
	n, err := strconv.Atoi(os.Args[1])
	must(err)
	seed, err := strconv.ParseUint(os.Args[2], 10, 64)
	must(err)
	types.SetIsTest("apitypes")
	out := bufio.NewWriter(os.Stdout)

	for idx, each := range functions {
		r := random{rand.New(rand.NewPCG(seed, uint64(idx)))}
		for range n {
			settings := defaultSettings
			settings.IsAllGuest = r.IntN(4) == 0
			settings.IsCarriageReturn = r.IntN(4) != 0
			settings.ServiceMode = pick(r, types.TEST, types.PRODUCTION, types.DEV)
			writeCase(out, each, settings, each.args(r))
		}
		for _, args := range each.edges {
			writeCase(out, each, defaultSettings, args)
		}
	}

	for _, each := range []function{
		{name: "BOARD_DETAIL_FIELD_MAP", call: func([]any) []any { return []any{toJSON(apitypes.BOARD_DETAIL_FIELD_MAP)} }},
		{name: "mock.ArticleListResult", call: func([]any) []any { return []any{toJSON(mock.ArticleListResult)} }},
		{name: "mock.BoardListResult", call: func([]any) []any { return []any{toJSON(mock.BoardListResult)} }},
		{name: "mock.CommentListResult", call: func([]any) []any { return []any{toJSON(mock.CommentListResult)} }},
	} {
		writeCase(out, each, defaultSettings, []any{})
	}
	must(out.Flush())
}
