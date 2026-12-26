package runner

import (
	"bytes"
	"encoding/json"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// listFields are the fields of an answer that hold what the request asked for.
var listFields = []string{"list", "content", "keys"}

// checkLists reports a list of side a that is empty without the case saying so, and one that is
// not although the case says it. Two empty lists are equal, but they show nothing.
func (r *Runner) checkLists(caseName string, step *Step, responses [2]*protocol.Response) {
	if responses[0].Status >= 400 {
		return
	}
	answers := [2]map[string]json.RawMessage{}
	for i := range responses {
		// An answer that is no object has no lists.
		_ = json.Unmarshal(responses[i].Body, &answers[i])
	}
	note, wrong := "the case expects a list that is not empty", []string{}
	hasEmpty := false
	for _, name := range listFields {
		list, there := answers[0][name]
		if there && isEmptyList(list) {
			hasEmpty = true
			wrong = append(wrong, name)
		}
	}
	if step.Empty {
		if hasEmpty {
			return
		}
		note, wrong = "the case expects an empty list", listFields[:1]
	}
	for _, name := range wrong {
		r.add(Finding{caseName, step.Name, diff.Difference{
			Path: "response.body." + name, A: string(answers[0][name]), B: string(answers[1][name]), Note: note,
		}})
	}
}

func isEmptyList(raw json.RawMessage) bool {
	var list []json.RawMessage
	return bytes.Equal(raw, []byte("null")) || json.Unmarshal(raw, &list) == nil && len(list) == 0
}
