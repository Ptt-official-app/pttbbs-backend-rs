// Package diff compares what the two sides did. Everything is turned into facts, a path and a
// value each. Two facts are equal when their text is, except where a rule says how the value
// may differ.
package diff

import (
	"bytes"
	"encoding/json"
	"strconv"
	"strings"
)

type Fact struct {
	Path  string
	Value string
}

// LayoutSuffix marks the fact that holds the key order and the whitespace of a JSON text.
const LayoutSuffix = "#layout"

// flattenJSON returns a fact for each value in raw, with the text it has there, so that `1.0` and
// `1`, or `<` and `\u003c`, are different values. It returns false when raw is not JSON.
func flattenJSON(path string, raw []byte) ([]Fact, bool) {
	if !json.Valid(raw) {
		return nil, false
	}
	scan := scanner{raw: raw}
	scan.value(path)
	scan.space()
	return append(scan.facts, Fact{path + LayoutSuffix, scan.layout.String()}), true
}

// scanner reads JSON that is known to be valid.
type scanner struct {
	raw    []byte
	pos    int
	facts  []Fact
	layout strings.Builder
}

func (s *scanner) space() {
	start := s.pos
	for s.pos < len(s.raw) && strings.IndexByte(" \t\r\n", s.raw[s.pos]) >= 0 {
		s.pos++
	}
	s.layout.Write(s.raw[start:s.pos])
}

func (s *scanner) punctuation() {
	s.layout.WriteByte(s.raw[s.pos])
	s.pos++
}

func (s *scanner) value(path string) {
	s.space()
	switch s.raw[s.pos] {
	case '{':
		if end, ok := s.extendedJSON(); ok {
			s.leaf(path, end)
			return
		}
		s.container(path, '}')
	case '[':
		s.container(path, ']')
	default:
		s.leaf(path, s.scalarEnd())
	}
}

func (s *scanner) container(path string, closing byte) {
	s.punctuation()
	s.space()
	if s.raw[s.pos] == closing {
		// Without it, an empty list and a missing one would only differ in the layout.
		s.facts = append(s.facts, Fact{path, map[byte]string{'}': "{}", ']': "[]"}[closing]})
		s.punctuation()
		return
	}
	for index := 0; ; index++ {
		child := path + "[" + strconv.Itoa(index) + "]"
		if closing == '}' {
			s.space()
			end := s.scalarEnd()
			key := string(s.raw[s.pos+1 : end-1])
			s.layout.WriteString(key)
			s.pos = end
			s.space()
			s.punctuation()
			child = path + "." + key
		}
		s.value(child)
		s.space()
		done := s.raw[s.pos] == closing
		s.punctuation()
		if done {
			return
		}
	}
}

func (s *scanner) leaf(path string, end int) {
	s.facts = append(s.facts, Fact{path, string(s.raw[s.pos:end])})
	s.layout.WriteByte('_')
	s.pos = end
}

func (s *scanner) scalarEnd() int {
	if s.raw[s.pos] != '"' {
		end := bytes.IndexAny(s.raw[s.pos:], ",]} \t\r\n")
		if end < 0 {
			return len(s.raw)
		}
		return s.pos + end
	}
	for end := s.pos + 1; ; end++ {
		switch s.raw[end] {
		case '\\':
			end++
		case '"':
			return end + 1
		}
	}
}

// extendedJSON finds the end of a value such as {"$numberLong":"1"}, which is one BSON value.
func (s *scanner) extendedJSON() (int, bool) {
	if !bytes.HasPrefix(s.raw[s.pos:], []byte(`{"$`)) {
		return 0, false
	}
	decoder := json.NewDecoder(bytes.NewReader(s.raw[s.pos:]))
	var value json.RawMessage
	if err := decoder.Decode(&value); err != nil {
		return 0, false
	}
	return s.pos + int(decoder.InputOffset()), true
}
