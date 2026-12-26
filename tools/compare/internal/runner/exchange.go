package runner

import (
	"fmt"
	"io"
	"slices"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// Pair is something that one backend writes and the other one reads, when two backends share the
// databases.
type Pair struct {
	What  string `json:"what"`
	Case  string `json:"case"`
	Write string `json:"write"`
	// Writes are the collections (mongo.x) and the kinds of Redis keys (redis.x) that the step has
	// to change. The list is empty for a token that no database knows.
	Writes []string `json:"writes"`
	// Read is a step that cannot answer in the same way without them. ReadCase is its case, when
	// that is another one.
	Read     string `json:"read"`
	ReadCase string `json:"read_case"`
}

func LoadPairs(filename string, cases []*Case) ([]*Pair, error) {
	var pairs []*Pair
	if err := loadJSON(filename, &pairs); err != nil {
		return nil, err
	}
	positions := map[place]int{}
	for _, c := range cases {
		for _, step := range c.Steps {
			positions[place{c.Name, step.Name}] = len(positions)
		}
	}
	for _, pair := range pairs {
		if pair.What == "" || pair.Writes == nil {
			return nil, fmt.Errorf("%s: each entry needs what it is about, and what is written", filename)
		}
		if pair.ReadCase == "" {
			pair.ReadCase = pair.Case
		}
		write, isWritten := positions[pair.writer()]
		read, isRead := positions[pair.reader()]
		if !isWritten || !isRead || read <= write {
			return nil, fmt.Errorf("%s: %s: there has to be a step %s, and %s after it", filename, pair.What, pair.writer(), pair.reader())
		}
	}
	return pairs, nil
}

// place is a step in all cases.
type place struct{ caseName, step string }

func (p place) String() string { return p.caseName + "/" + p.step }

func (p *Pair) writer() place { return place{p.Case, p.Write} }
func (p *Pair) reader() place { return place{p.ReadCase, p.Read} }

// turns tells which of two backends each step is for. They alternate, except that what one writes
// for a pair is for the other one to read.
func turns(cases []*Case, pairs []*Pair) (map[*Step]int, error) {
	turn := map[*Step]int{}
	done := map[place]int{}
	next := 0
	for _, c := range cases {
		for _, step := range c.Steps {
			at := place{c.Name, step.Name}
			fixed := false
			for _, pair := range pairs {
				if pair.reader() != at {
					continue
				}
				reader := 1 - done[pair.writer()]
				if fixed && reader != next {
					return nil, fmt.Errorf("%s would have to be for both backends", at)
				}
				next, fixed = reader, true
			}
			turn[step], done[at] = next, next
			next = 1 - next
		}
	}
	return turn, nil
}

// changed names the collections and the kinds of Redis keys that are not the same any more.
func changed(before, after *protocol.Snapshot) []string {
	var names []string
	for _, name := range bothNames(before.Collections, after.Collections) {
		a, b := before.Collections[name], after.Collections[name]
		if a == nil || b == nil || !a.Equal(b) {
			names = append(names, "mongo."+name)
		}
	}
	for _, key := range bothNames(before.Redis, after.Redis) {
		a, b := before.Redis[key], after.Redis[key]
		if a == nil || b == nil || !slices.Equal(a.Values, b.Values) {
			kind, _, _ := strings.Cut(key, ":")
			names = append(names, "redis."+kind)
		}
	}
	slices.Sort(names)
	return slices.Compact(names)
}

func bothNames[V any](a, b map[string]V) []string {
	var names []string
	for _, values := range []map[string]V{a, b} {
		for name := range values {
			names = append(names, name)
		}
	}
	slices.Sort(names)
	return slices.Compact(names)
}

// Exchange is a pair, and how far it came on side b.
type Exchange struct {
	*Pair
	// Writer and Reader are the numbers of the backends.
	Writer, Reader int
	Wrote, WasRead bool
}

// exchanged notes what a step did for the pairs.
func (r *Runner) exchanged(c *Case, step *Step, before [2]*protocol.Snapshot) {
	var names [2][]string
	for i := range names {
		names[i] = changed(before[i], r.snapshots[i])
	}
	fmt.Fprintf(r.progress, "    backend %d changed %s\n", r.turn+1, strings.Join(names[1], ", "))
	for _, exchange := range r.Exchanges {
		at := place{c.Name, step.Name}
		if exchange.writer() == at {
			exchange.Writer = r.turn
			exchange.Wrote = !slices.ContainsFunc(exchange.Writes, func(name string) bool {
				return !slices.Contains(names[0], name) || !slices.Contains(names[1], name)
			})
		}
		if exchange.reader() == at {
			exchange.Reader, exchange.WasRead = r.turn, exchange.Wrote
		}
	}
}

// Print writes who wrote and who read, and reports whether it happened.
func (e *Exchange) Print(out io.Writer, side *env.Side) bool {
	written := strings.Join(e.Writes, ", ")
	if written == "" {
		written = "a token"
	}
	if !e.WasRead {
		fmt.Fprintf(out, "%s: not exchanged, %s has to write %s and %s has to read it\n", e.What, e.writer(), written, e.reader())
		return false
	}
	fmt.Fprintf(out, "%s: %s wrote %s in %s, %s read it in %s\n",
		e.What, side.Backends[e.Writer], written, e.writer(), side.Backends[e.Reader], e.reader())
	return true
}
