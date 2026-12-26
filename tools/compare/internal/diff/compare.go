package diff

import (
	"fmt"
	"maps"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// Difference is one value that is not the same on both sides.
type Difference struct {
	Path string
	// Item names the document or the Redis key that the path is in.
	Item string
	A, B string
	Note string
}

const (
	Missing      = "(missing)"
	otherPartner = "one side has another random value here than it had before"
	noHash       = "not the hash of what the answers had before"
)

// Item is what belongs together: a response, a document, a request to another server.
type Item struct {
	// Path is the one that the facts are below of.
	Path string
	// Name identifies the item in a report.
	Name  string
	Facts []Fact
}

// Comparer remembers which random values belong together for the whole run.
type Comparer struct {
	rules []*Rule
	// byPath keeps the rules for each path, as the same paths come up after every step.
	byPath   map[string][]*Rule
	keys     Keys
	bindings *bindings
	// compared has the collections as they were at the last comparison. Most of them stay the same
	// from one step to the next, and a second look would say the same.
	compared map[string]comparedCollection
	jobs     window
}

type comparedCollection struct {
	a, b  *protocol.Collection
	found []Difference
}

// JobsRan tells when the background jobs did their work before the first case.
func (c *Comparer) JobsRan(from, to time.Time) {
	c.jobs = window{from, to}
	clear(c.compared)
}

func NewComparer(rules []*Rule, keys Keys) *Comparer {
	return &Comparer{rules: rules, byPath: map[string][]*Rule{}, keys: keys, bindings: newBindings(), compared: map[string]comparedCollection{}}
}

// Bind pairs two values that are known to differ, such as the addresses of the two agents.
func (c *Comparer) Bind(a, b string) error {
	if !c.bindings.bind(a, b) {
		return fmt.Errorf("%q and %q already belong to other values", a, b)
	}
	return nil
}

// Bindings returns the pairs of random values known so far, for Restore.
func (c *Comparer) Bindings() Bindings { return Bindings{c.bindings.clone(), maps.Clone(c.compared)} }

// Restore forgets the pairs that were found since. A comparison that is repeated has to begin with
// the same knowledge each time.
func (c *Comparer) Restore(saved Bindings) {
	c.bindings, c.compared = saved.bindings.clone(), maps.Clone(saved.compared)
}

type Bindings struct {
	bindings *bindings
	compared map[string]comparedCollection
}

// Repeated compares two groups in which the same item may turn up more often on one side. The
// number of times is a difference when it is at least twice that of the other side, and by more
// than tolerance.
func (c *Comparer) Repeated(a, b []Item, tolerance int) []Difference {
	distinctA, keysA, countA := c.distinct(sideA, a)
	distinctB, _, countB := c.distinct(sideB, b)
	found := c.Unordered(distinctA, distinctB)
	for i, item := range distinctA {
		timesA, timesB := countA[keysA[i]], countB[keysA[i]]
		low, high := min(timesA, timesB), max(timesA, timesB)
		if low > 0 && high >= 2*low && high-low > tolerance {
			found = append(found, Difference{
				Path: item.Path + ".times", Item: item.Name, A: strconv.Itoa(timesA), B: strconv.Itoa(timesB),
			})
		}
	}
	return found
}

// distinct returns the first item of each key, their keys, and how often each key is there.
func (c *Comparer) distinct(which side, items []Item) (distinct []Item, keys []string, count map[string]int) {
	count = map[string]int{}
	for _, item := range items {
		key := item.Path + "\n" + c.key(which, item)
		if count[key]++; count[key] == 1 {
			distinct, keys = append(distinct, item), append(keys, key)
		}
	}
	return distinct, keys, count
}

// rule returns the first one for the path whose pattern both values have.
func (c *Comparer) rule(path string, values ...string) *Rule {
	candidates, known := c.byPath[path]
	if !known {
		for _, rule := range c.rules {
			if rule.path.MatchString(path) {
				candidates = append(candidates, rule)
			}
		}
		c.byPath[path] = candidates
	}
	for _, rule := range candidates {
		if !slices.ContainsFunc(values, func(value string) bool { return !rule.pattern.MatchString(value) }) {
			return rule
		}
	}
	return nil
}

// Items compares two things that belong together.
func (c *Comparer) Items(a, b Item) []Difference {
	var found []Difference
	valuesB := index(a.Path, b.Facts)
	seen := map[string]bool{}
	for _, fact := range numbered(a.Path, a.Facts) {
		seen[fact.Path] = true
		valueB, ok := valuesB[fact.Path]
		if !ok {
			found = append(found, Difference{Path: fact.Path, A: fact.Value, B: Missing})
			continue
		}
		found = append(found, c.values(fact.Path, fact.Value, valueB)...)
	}
	for _, fact := range numbered(a.Path, b.Facts) {
		if !seen[fact.Path] {
			found = append(found, Difference{Path: fact.Path, A: Missing, B: fact.Value})
		}
	}
	for i := range found {
		found[i].Item = a.Name
	}
	return found
}

// WithoutLayoutEcho drops the layout of an item where a missing or an additional value of the same
// item already explains it. It is for what is left once the allowed differences are out.
func WithoutLayoutEcho(found []Difference) []Difference {
	var kept []Difference
	for _, difference := range found {
		root, isLayout := strings.CutSuffix(difference.Path, LayoutSuffix)
		explained := isLayout && slices.ContainsFunc(found, func(other Difference) bool {
			return other.Item == difference.Item && other.Path != difference.Path && strings.HasPrefix(other.Path, root) &&
				(other.A == Missing || other.B == Missing)
		})
		if !explained {
			kept = append(kept, difference)
		}
	}
	return kept
}

// numbered puts the paths of the facts below base, and gives the second fact with the same path a
// path of its own.
func numbered(base string, facts []Fact) []Fact {
	out := make([]Fact, 0, len(facts))
	count := map[string]int{}
	for _, fact := range facts {
		fact.Path = base + fact.Path
		count[fact.Path]++
		if n := count[fact.Path]; n > 1 {
			fact.Path = fmt.Sprintf("%s(%d)", fact.Path, n)
		}
		out = append(out, fact)
	}
	return out
}

func index(base string, facts []Fact) map[string]string {
	values := make(map[string]string, len(facts))
	for _, fact := range numbered(base, facts) {
		values[fact.Path] = fact.Value
	}
	return values
}

func (c *Comparer) values(path, a, b string) []Difference {
	rule := c.rule(path, a, b)
	if rule == nil {
		return c.plain(path, a, b)
	}
	groupsA := rule.pattern.FindStringSubmatchIndex(a)
	groupsB := rule.pattern.FindStringSubmatchIndex(b)
	different := func(note string) []Difference {
		return []Difference{{Path: path, A: a, B: b, Note: note}}
	}
	if c.outside(sideA, a, groupsA) != c.outside(sideB, b, groupsB) {
		return different("")
	}
	var found []Difference
	for i, group := range rule.Groups {
		valueA, okA := groupText(a, groupsA, i)
		valueB, okB := groupText(b, groupsB, i)
		if !okA && !okB {
			continue
		}
		switch group.Kind {
		case KindRandom, KindJWT, KindJWE:
			c.bindings.met[pair{valueA, valueB}] = true
		}
		switch group.Kind {
		case KindRandom:
			if !c.bindings.bind(valueA, valueB) {
				return different(otherPartner)
			}
		case KindJWT:
			factsA, tokenA := c.keys.jwtFacts(path, valueA)
			factsB, tokenB := c.keys.jwtFacts(path, valueB)
			if !tokenA || !tokenB {
				found = append(found, c.plain(path, valueA, valueB)...)
				continue
			}
			found = append(found, c.Items(Item{Facts: factsA}, Item{Facts: factsB})...)
		case KindJWE:
			factsA, tokenA := jweFacts(path, valueA)
			factsB, tokenB := jweFacts(path, valueB)
			if !tokenA || !tokenB {
				found = append(found, c.plain(path, valueA, valueB)...)
				continue
			}
			found = append(found, c.Items(Item{Facts: factsA}, Item{Facts: factsB})...)
			if !c.bindings.bind(valueA, valueB) {
				return different(otherPartner)
			}
		case KindHash:
			if !c.bindings.hashed(hashes[group.Of], valueA, valueB) {
				return different(noHash)
			}
		case KindProtoText:
			if singleSpaces(valueA) != singleSpaces(valueB) {
				return different("")
			}
		default:
			note, err := group.compare(valueA, valueB, c.jobs)
			if err != nil {
				found = append(found, c.plain(path, valueA, valueB)...)
			} else if note != "" {
				return different(note)
			}
			if err == nil && group.Bind && !c.bindings.bind(valueA, valueB) {
				return different(otherPartner)
			}
		}
	}
	return found
}

func (c *Comparer) plain(path, a, b string) []Difference {
	if c.bindings.mask(sideA, a) == c.bindings.mask(sideB, b) {
		return nil
	}
	return []Difference{{Path: path, A: a, B: b}}
}

func groupText(text string, groups []int, i int) (string, bool) {
	start, end := groups[2*i+2], groups[2*i+3]
	if start < 0 {
		return "", false
	}
	return text[start:end], true
}

// outside returns the text around the groups, with a mark where each group is.
func (c *Comparer) outside(which side, text string, groups []int) string {
	var out strings.Builder
	last := 0
	for i := 2; i < len(groups); i += 2 {
		if groups[i] < 0 {
			continue
		}
		out.WriteString(c.bindings.mask(which, text[last:groups[i]]))
		fmt.Fprintf(&out, "\x01%d\x01", i/2)
		last = groups[i+1]
	}
	out.WriteString(c.bindings.mask(which, text[last:]))
	return out.String()
}

const newRandom = "\x02new\x02"

// key returns the text by which an item finds its partner, without what may differ.
func (c *Comparer) key(which side, item Item) string {
	var out strings.Builder
	for _, fact := range item.Facts {
		out.WriteString(fact.Path + "=" + c.keyOf(which, item.Path, fact) + "\n")
	}
	return out.String()
}

func (c *Comparer) keyOf(which side, base string, fact Fact) string {
	rule := c.rule(base+fact.Path, fact.Value)
	var groups []int
	if rule != nil {
		groups = rule.pattern.FindStringSubmatchIndex(fact.Value)
	}
	if groups == nil {
		return c.bindings.mask(which, fact.Value)
	}
	text := c.outside(which, fact.Value, groups)
	for i, group := range rule.Groups {
		value, ok := groupText(fact.Value, groups, i)
		if !ok || group.Kind != KindRandom && group.Kind != KindJWE && !group.Bind {
			continue
		}
		known := c.bindings.known(which, value)
		if known == "" && value != "" {
			known = newRandom
		}
		text += "\x01" + known
	}
	return text
}

// Unordered compares two groups whose order says nothing. Each item is compared with the one of
// the other side that is most like it.
func (c *Comparer) Unordered(a, b []Item) []Difference {
	var found []Difference
	restA, restB := pending(a), pending(b)
	for len(restA) > 0 && len(restB) > 0 {
		pairs := c.partners(restA, restB)
		if len(pairs) == 0 {
			break
		}
		for _, p := range pairs {
			found = append(found, c.Items(a[p[0]], b[p[1]])...)
			delete(restA, p[0])
			delete(restB, p[1])
		}
	}
	for _, i := range ordered(restA, len(a)) {
		best, score := -1, 0.0
		for _, j := range ordered(restB, len(b)) {
			if s := c.likeness(a[i], b[j]); s > score {
				best, score = j, s
			}
		}
		if score < 0.5 {
			found = append(found, Difference{Path: a[i].Path, Item: a[i].Name, A: summary(a[i]), B: Missing})
			continue
		}
		found = append(found, c.Items(a[i], b[best])...)
		delete(restB, best)
	}
	for _, j := range ordered(restB, len(b)) {
		found = append(found, Difference{Path: b[j].Path, Item: b[j].Name, A: Missing, B: summary(b[j])})
	}
	return found
}

// partners returns the pairs that are certain. When only ties are left it returns the first pair
// of one, because comparing that pair may tell which random values belong together in the others.
func (c *Comparer) partners(restA, restB map[int]Item) [][2]int {
	groupsB := map[string][]int{}
	for _, j := range ordered(restB, maxIndex(restB)+1) {
		key := c.key(sideB, restB[j])
		groupsB[key] = append(groupsB[key], j)
	}
	groupsA := map[string][]int{}
	var keys []string
	for _, i := range ordered(restA, maxIndex(restA)+1) {
		key := c.key(sideA, restA[i])
		if groupsA[key] == nil {
			keys = append(keys, key)
		}
		groupsA[key] = append(groupsA[key], i)
	}
	var certain [][2]int
	var tie [][2]int
	for _, key := range keys {
		as, bs := groupsA[key], groupsB[key]
		if len(bs) == 0 {
			continue
		}
		if len(as) == 1 && len(bs) == 1 || !strings.Contains(key, newRandom) {
			for n := range min(len(as), len(bs)) {
				certain = append(certain, [2]int{as[n], bs[n]})
			}
			continue
		}
		if tie == nil {
			tie = [][2]int{{as[0], bs[0]}}
		}
	}
	if len(certain) > 0 {
		return certain
	}
	return tie
}

func (c *Comparer) likeness(a, b Item) float64 {
	values := map[string]string{}
	for _, fact := range b.Facts {
		values[fact.Path] = c.keyOf(sideB, b.Path, fact)
	}
	same := 0
	for _, fact := range a.Facts {
		if value, ok := values[fact.Path]; ok && value == c.keyOf(sideA, a.Path, fact) {
			same++
		}
	}
	return float64(same) / float64(max(len(a.Facts), len(b.Facts), 1))
}

func summary(item Item) string {
	var parts []string
	for _, fact := range item.Facts {
		if !strings.HasSuffix(fact.Path, LayoutSuffix) {
			parts = append(parts, strings.TrimPrefix(fact.Path, ".")+"="+fact.Value)
		}
	}
	return strings.Join(parts, " ")
}

func pending(items []Item) map[int]Item {
	rest := make(map[int]Item, len(items))
	for i, item := range items {
		rest[i] = item
	}
	return rest
}

func maxIndex(rest map[int]Item) int {
	highest := -1
	for i := range rest {
		highest = max(highest, i)
	}
	return highest
}

func ordered(rest map[int]Item, length int) []int {
	var indexes []int
	for i := range length {
		if _, ok := rest[i]; ok {
			indexes = append(indexes, i)
		}
	}
	return indexes
}
