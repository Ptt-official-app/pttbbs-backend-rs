package runner

import (
	"errors"
	"fmt"
	"slices"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// ErrIdle is for a run whose background jobs did too little to compare anything. Two sides that
// both cannot reach go-pttbbs are equal.
var ErrIdle = errors.New("the background jobs did not do their work")

// Minimum is what each side has to have done before the first case.
type Minimum struct {
	// Documents is how many each collection has to hold.
	Documents map[string]int `json:"documents"`
	// Requests is how many each server has to have answered without an error.
	Requests map[string]int `json:"requests"`
}

func LoadMinimum(filename string) (map[env.Mode]Minimum, error) {
	var all map[env.Mode]Minimum
	if err := loadJSON(filename, &all); err != nil {
		return nil, err
	}
	for _, mode := range env.Modes {
		if len(all[mode].Documents) == 0 || len(all[mode].Requests) == 0 {
			return nil, fmt.Errorf("%s: the mode %s needs documents and requests", filename, mode)
		}
	}
	if len(all) != len(env.Modes) {
		return nil, fmt.Errorf("%s: there is an unknown mode", filename)
	}
	return all, nil
}

func (m Minimum) problems(snapshot *protocol.Snapshot, records []protocol.Record) []string {
	var problems []string
	for name, want := range m.Documents {
		got := 0
		if collection := snapshot.Collections[name]; collection != nil {
			got = len(collection.Documents)
		}
		if got < want {
			problems = append(problems, fmt.Sprintf("%d documents in %s and not %d", got, name, want))
		}
	}
	answered := map[string]int{}
	for _, record := range records {
		switch {
		case record.HTTP != nil && record.HTTP.Status < 400:
			answered[record.HTTP.Server]++
		case record.GRPC != nil && record.GRPC.Code == "OK":
			answered[record.GRPC.Server]++
		}
	}
	for server, want := range m.Requests {
		if answered[server] < want {
			problems = append(problems, fmt.Sprintf("%d good answers from %s and not %d", answered[server], server, want))
		}
	}
	slices.Sort(problems)
	return problems
}
