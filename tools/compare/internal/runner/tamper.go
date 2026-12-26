package runner

import (
	"bytes"
	"context"
	"fmt"
	"slices"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// Tamper changes something on side b during a step, and says where the comparison has to notice.
type Tamper struct {
	Mode   env.Mode        `json:"mode"`
	Case   string          `json:"case"`
	Step   string          `json:"step"`
	Change protocol.Tamper `json:"change"`
	Expect []string        `json:"expect"`
	// Later is what the change leads to in other steps of the case.
	Later []Consequence `json:"later"`
}

type Consequence struct {
	Step   string   `json:"step"`
	Expect []string `json:"expect"`
	// Skipped is for a step that cannot run because of the change.
	Skipped bool `json:"skipped"`
}

func (t *Tamper) consequences() []Consequence {
	return append([]Consequence{{Step: t.Step, Expect: t.Expect}}, t.Later...)
}

func LoadTampers(filename string, cases []*Case) ([]*Tamper, error) {
	var tampers []*Tamper
	if err := loadJSON(filename, &tampers); err != nil {
		return nil, err
	}
	for _, tamper := range tampers {
		wrong := slices.ContainsFunc(tamper.consequences(), func(found Consequence) bool {
			return (len(found.Expect) == 0) != found.Skipped || !slices.ContainsFunc(cases, func(c *Case) bool {
				return c.Name == tamper.Case && c.in(tamper.Mode) && slices.ContainsFunc(c.Steps, func(s *Step) bool { return s.Name == found.Step })
			})
		})
		if wrong {
			return nil, fmt.Errorf("%s: the change of %s at %s/%s needs a known step and what to expect",
				filename, tamper.Change.Kind, tamper.Case, tamper.Step)
		}
	}
	return tampers, nil
}

func (r *Runner) tampersOf(caseName, step string) []*Tamper {
	var found []*Tamper
	for _, tamper := range r.tampers {
		if tamper.Case == caseName && tamper.Step == step {
			found = append(found, tamper)
		}
	}
	return found
}

// tamper hands the changes of a step to side b: those of the databases once the backend has
// answered, and the others before the request.
func (r *Runner) tamper(ctx context.Context, tampers []*Tamper, answered bool) error {
	for _, tamper := range tampers {
		if tamper.Change.Databases() != answered || tamper.Change.Kind == protocol.TamperOutput {
			continue
		}
		change := tamper.Change
		var err error
		if change.Target, err = r.values[1].fill(change.Target); err != nil {
			return err
		}
		command := protocol.Command{Name: protocol.CommandTamper, Tamper: &change}
		if _, err := r.run.Sides[1].Do(ctx, command); err != nil {
			return fmt.Errorf("changing the %s: %w", tamper.Change.Kind, err)
		}
	}
	return nil
}

// tamperOutput changes the output of an extra binary, which does not pass through the agent.
func tamperOutput(tampers []*Tamper, output []byte) ([]byte, error) {
	for _, tamper := range tampers {
		if tamper.Change.Kind != protocol.TamperOutput {
			continue
		}
		if !bytes.Contains(output, []byte(tamper.Change.Old)) {
			return nil, fmt.Errorf("the output does not contain %q", tamper.Change.Old)
		}
		output = bytes.Replace(output, []byte(tamper.Change.Old), []byte(tamper.Change.New), 1)
	}
	return output, nil
}

// skippedPath stands for a step that did not run.
const skippedPath = "(skipped)"

// CheckTampers compares what the run found with what it had to find, and returns what is wrong.
func CheckTampers(tampers []*Tamper, findings []Finding, skipped []Skipped) []string {
	left := map[string]int{}
	for _, finding := range findings {
		left[location(finding.Case, finding.Step, finding.Path)]++
	}
	for _, step := range skipped {
		left[location(step.Case, step.Step, skippedPath)]++
	}
	var problems []string
	for _, tamper := range tampers {
		for _, consequence := range tamper.consequences() {
			paths := consequence.Expect
			if consequence.Skipped {
				paths = []string{skippedPath}
			}
			for _, path := range paths {
				where := location(tamper.Case, consequence.Step, path)
				if left[where] == 0 {
					problems = append(problems, fmt.Sprintf("the change of the %s was not found at %s", tamper.Change.Kind, where))
					continue
				}
				left[where]--
			}
		}
	}
	for where, count := range left {
		if count > 0 {
			problems = append(problems, "nothing was changed at "+where+", but something was found")
		}
	}
	slices.Sort(problems)
	return problems
}

// location leaves out which of several documents or requests it is, as that is not for the case to
// say.
func location(caseName, step, path string) string {
	head, tail, found := strings.Cut(path, ".")
	if found && (head == "mongo" || head == "redis") {
		tail = position.ReplaceAllString(tail, "")
		path = head + "." + tail
	}
	return caseName + "/" + step + ": " + path
}
