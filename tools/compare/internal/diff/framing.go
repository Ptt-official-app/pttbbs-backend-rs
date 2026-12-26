package diff

import (
	"strconv"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// framing is the path, below the one of the answer, for how the client learns where the body ends.
const framing = "#framing"

// Answers compares two answers, which describe turns into items. An answer in chunks and one with
// its length differ in two headers. That becomes one difference, so that no entry of allowed.json
// can cover only half of it. The two stay when the length is not that of the body that has arrived.
func (c *Comparer) Answers(a, b *protocol.Response, describe func(*protocol.Response) Item) []Difference {
	itemA, itemB := describe(a), describe(b)
	length := strconv.Itoa(len(b.Body))
	inChunks := Difference{Path: itemA.Path + ".header.Transfer-Encoding[0]", Item: itemA.Name, A: "chunked", B: Missing}
	withLength := Difference{Path: itemA.Path + ".header.Content-Length[0]", Item: itemA.Name, A: Missing, B: length}

	var others []Difference
	halves := 0
	found := c.Items(itemA, itemB)
	for _, difference := range found {
		if difference == inChunks || difference == withLength {
			halves++
		} else {
			others = append(others, difference)
		}
	}
	if halves != 2 {
		return found
	}
	return append(others, Difference{Path: itemA.Path + framing, Item: itemA.Name, A: "chunked", B: length})
}
