package diff

import (
	"maps"
	"slices"
	"strconv"
	"strings"
)

// minimumSearched keeps short values, which also turn up by chance, from being looked for in the
// text that no rule covers.
const minimumSearched = 6

// bindings pairs the random values of the two sides.
type bindings struct {
	pairs []pair
	byA   map[string]int
	byB   map[string]int
	// met are the values that stood in the same place, for the hashes of them. Unlike pairs they
	// may repeat on one side: two tokens of the same second can be equal.
	met map[pair]bool
}

type pair struct{ a, b string }

func newBindings() *bindings {
	return &bindings{byA: map[string]int{}, byB: map[string]int{}, met: map[pair]bool{}}
}

func (b *bindings) clone() *bindings {
	return &bindings{pairs: slices.Clone(b.pairs), byA: maps.Clone(b.byA), byB: maps.Clone(b.byB), met: maps.Clone(b.met)}
}

// bind reports whether a and b are partners, and makes them so when both are new.
func (b *bindings) bind(valueA, valueB string) bool {
	if valueA == "" || valueB == "" {
		return valueA == valueB
	}
	indexA, knownA := b.byA[valueA]
	indexB, knownB := b.byB[valueB]
	if knownA || knownB {
		return knownA && knownB && indexA == indexB
	}
	b.byA[valueA], b.byB[valueB] = len(b.pairs), len(b.pairs)
	b.pairs = append(b.pairs, pair{valueA, valueB})
	return true
}

// hashed reports whether a and b are the hashes of two values that belong together.
func (b *bindings) hashed(hash func(string) string, valueA, valueB string) bool {
	for met := range b.met {
		if hash(met.a) == valueA && hash(met.b) == valueB {
			return true
		}
	}
	return false
}

type side int

const (
	sideA side = iota
	sideB
)

func placeholder(index int) string { return "\x00" + strconv.Itoa(index) + "\x00" }

// mask replaces the known random values in text by a placeholder that is the same on both sides.
func (b *bindings) mask(which side, text string) string {
	for index, pair := range b.pairs {
		value := pair.a
		if which == sideB {
			value = pair.b
		}
		if len(value) >= minimumSearched && strings.Contains(text, value) {
			text = replaceWhole(text, value, placeholder(index))
		}
	}
	return text
}

// known returns the placeholder of a random value, or "" for a new one.
func (b *bindings) known(which side, value string) string {
	index, ok := b.byA[value]
	if which == sideB {
		index, ok = b.byB[value]
	}
	if !ok {
		return ""
	}
	return placeholder(index)
}

// replaceWhole leaves value alone where it is a part of a longer word.
func replaceWhole(text, value, with string) string {
	var out strings.Builder
	for start := 0; ; {
		found := strings.Index(text[start:], value)
		if found < 0 {
			out.WriteString(text[start:])
			return out.String()
		}
		found += start
		end := found + len(value)
		if (found > 0 && wordByte(text[found-1])) || (end < len(text) && wordByte(text[end])) {
			out.WriteString(text[start : found+1])
			start = found + 1
			continue
		}
		out.WriteString(text[start:found])
		out.WriteString(with)
		start = end
	}
}

func wordByte(c byte) bool {
	return c >= '0' && c <= '9' || c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z'
}
