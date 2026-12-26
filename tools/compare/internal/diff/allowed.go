package diff

import (
	"fmt"
	"regexp"
	"strings"
)

// Allowed is a difference that is meant to be there. It gives the two values, or patterns for
// values that are not the same in each run.
type Allowed struct {
	// Case is the name of a case, in which `*` stands for anything.
	Case string `json:"case"`
	// Step limits the entry to one step. It is not for the databases: a later step finds the same
	// difference there again.
	Step string `json:"step"`
	Path string `json:"path"`

	A string `json:"a"`
	B string `json:"b"`

	PatternA string `json:"pattern_a"`
	PatternB string `json:"pattern_b"`
	// Note is the one of the difference. With patterns it has to be the same, so that an entry
	// about, for example, the time zone does not cover a time that is an hour off.
	Note string `json:"note"`

	Reason string `json:"reason"`

	caseName, path, patternA, patternB *regexp.Regexp
	// Used is set by the run, to find the entries that are no longer needed.
	Used bool `json:"-"`
}

func LoadAllowed(filename string) ([]*Allowed, error) {
	var allowed []*Allowed
	if err := loadJSON(filename, &allowed); err != nil {
		return nil, err
	}
	for _, entry := range allowed {
		if err := entry.compile(); err != nil {
			return nil, fmt.Errorf("%s: the entry for %s %s: %w", filename, entry.Case, entry.Path, err)
		}
	}
	return allowed, nil
}

func (e *Allowed) compile() (err error) {
	if e.Reason == "" || e.Case == "" || e.Path == "" {
		return fmt.Errorf("it needs a case, a path and a reason")
	}
	if e.Step != "" && (strings.HasPrefix(e.Path, "mongo.") || strings.HasPrefix(e.Path, "redis.")) {
		return fmt.Errorf("a difference in the databases is not one of a step")
	}
	values, patterns := e.A != "" || e.B != "", e.PatternA != "" && e.PatternB != ""
	if values == patterns || !patterns && (e.PatternA != "" || e.PatternB != "" || e.Note != "") {
		return fmt.Errorf("it needs either the two values, or two patterns and the note of the difference, if it has one")
	}
	if e.path, err = compilePath(e.Path); err != nil {
		return err
	}
	name := strings.ReplaceAll(regexp.QuoteMeta(e.Case), `\*`, `.*`)
	if e.caseName, err = regexp.Compile("^" + name + "$"); err != nil || !patterns {
		return err
	}
	if e.patternA, err = regexp.Compile(`(?s)^(?:` + e.PatternA + `)$`); err != nil {
		return err
	}
	e.patternB, err = regexp.Compile(`(?s)^(?:` + e.PatternB + `)$`)
	return err
}

// Covers reports whether the entry is about this difference.
func (e *Allowed) Covers(caseName, step string, difference Difference) bool {
	if e.Step != "" && e.Step != step || !e.caseName.MatchString(caseName) || !e.path.MatchString(difference.Path) {
		return false
	}
	if e.patternA == nil {
		return e.A == difference.A && e.B == difference.B
	}
	return e.Note == difference.Note && e.patternA.MatchString(difference.A) && e.patternB.MatchString(difference.B)
}
