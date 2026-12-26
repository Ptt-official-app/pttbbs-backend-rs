package runner

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
)

// Skipped is a step that did not run, because a difference took away what it needs.
type Skipped struct {
	Case   string
	Step   string
	Reason string
}

func (s Skipped) String() string { return fmt.Sprintf("%s/%s: %s", s.Case, s.Step, s.Reason) }

// needs returns the names of the saved values that the step uses.
func (s *Step) needs() ([]string, error) {
	text, err := json.Marshal(s)
	if err != nil {
		return nil, err
	}
	var names []string
	for _, match := range variable.FindAllSubmatch(text, -1) {
		names = append(names, string(match[1]))
	}
	saves := map[string]bool{}
	for _, save := range s.Save {
		if save.From == "token" && !saves[save.Key] {
			names = append(names, save.Key)
		}
		saves[save.Name] = true
	}
	names = slices.DeleteFunc(names, func(name string) bool {
		return slices.ContainsFunc(s.Mint, func(token Token) bool { return token.Name == name })
	})
	slices.Sort(names)
	return slices.Compact(names), nil
}

// skipWithoutValues skips a step that needs a value that only side a had.
func (r *Runner) skipWithoutValues(c *Case, step *Step) (bool, error) {
	names, err := step.needs()
	if err != nil {
		return false, err
	}
	names = slices.DeleteFunc(names, func(name string) bool { return !r.lost[name] })
	if len(names) > 0 {
		r.skip(c, step, "needs "+strings.Join(names, ", "))
	}
	return len(names) > 0, nil
}

func (r *Runner) skip(c *Case, step *Step, reason string) {
	skipped := Skipped{c.Name, step.Name, reason}
	r.Skipped = append(r.Skipped, skipped)
	fmt.Fprintln(r.differences, "skipped:", skipped)
	fmt.Fprintf(r.progress, "%s/%s: skipped, %s\n", c.Name, step.Name, reason)
	for _, token := range step.Mint {
		r.lose(token.Name)
	}
	for _, save := range step.Save {
		r.lose(save.Name)
	}
}

// lose keeps the later steps from using a value, or an older one of the same name.
func (r *Runner) lose(name string) {
	r.lost[name] = true
	for i := range r.values {
		delete(r.values[i], name)
	}
}

// keep saves a value of both sides. Without one on side a the case itself is wrong, unless a step
// was skipped before: then side a is not in the state that the case expects either.
func (r *Runner) keep(c *Case, step *Step, name string, found [2]string, ok [2]bool) error {
	if ok[0] && ok[1] {
		for i := range found {
			r.values[i][name] = found[i]
		}
		delete(r.lost, name)
		return nil
	}
	if !ok[0] && len(r.Skipped) == 0 {
		return fmt.Errorf("side a has no value for %s", name)
	}
	r.lose(name)
	r.report(c.Name, step.Name, []diff.Difference{{
		Path: "save." + name, A: orMissing(found[0], ok[0]), B: orMissing(found[1], ok[1]), Note: "no value to save",
	}})
	return nil
}

func orMissing(value string, ok bool) string {
	if !ok {
		return diff.Missing
	}
	return value
}

// prepared looks at whether the two sides found what the step wants to change, and reports whether the step can run.
func (r *Runner) prepared(c *Case, step *Step, failed [2]error) (bool, error) {
	if failed[0] == nil && failed[1] == nil {
		return true, nil
	}
	for i, err := range failed {
		if err != nil && (!errors.Is(err, env.ErrNothingToChange) || i == 0 && len(r.Skipped) == 0) {
			return false, fmt.Errorf("side %s: %w", []string{"a", "b"}[i], err)
		}
	}
	texts := [2]string{"(found)", "(found)"}
	for i, err := range failed {
		if err != nil {
			texts[i] = err.Error()
		}
	}
	r.report(c.Name, step.Name, []diff.Difference{{Path: "prepare", A: texts[0], B: texts[1], Note: "nothing to change"}})
	r.skip(c, step, "nothing to change before it")
	return false, nil
}
