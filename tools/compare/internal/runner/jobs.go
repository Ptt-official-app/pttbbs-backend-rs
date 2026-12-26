package runner

import (
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

const (
	// jobTolerance is by how much the two sides may differ in how often a job sent a request.
	jobTolerance = 1
	// anyNumber is for the end of the run, whose time decides how often the jobs ran again.
	anyNumber = math.MaxInt
)

// compareJobs compares which requests the jobs sent, and roughly how often. The jobs of a start
// run next to each other, so chance decides whether one still finds work that another one did.
// Two versions on one side would need an entry in allowed.json for each request, and the jobs have
// nothing to do with their exchange.
func (r *Runner) compareJobs(step string, tolerance int) {
	if r.turns != nil {
		return
	}
	r.report("background", step, r.comparer.Repeated(diff.RecordItems(r.jobs[0]), diff.RecordItems(r.jobs[1]), tolerance))
}

// compareTotals compares how often the jobs sent each sort of request. It finds a job that does
// everything twice, which for a single request may still be chance.
func (r *Runner) compareTotals(step string) {
	var totals [2]map[string]int
	for i := range totals {
		totals[i] = map[string]int{}
		for _, record := range r.jobs[i] {
			totals[i][sortOf(record)]++
		}
	}
	var found []diff.Difference
	for sort, a := range totals[0] {
		b := totals[1][sort]
		if low, high := min(a, b), max(a, b); low > 0 && high >= 2*low && high-low > jobTolerance {
			server, request, _ := strings.Cut(sort, " ")
			found = append(found, diff.Difference{
				Path: "upstream." + server + ".total", Item: request, A: strconv.Itoa(a), B: strconv.Itoa(b),
			})
		}
	}
	slices.SortFunc(found, func(x, y diff.Difference) int { return strings.Compare(x.Path+x.Item, y.Path+y.Item) })
	r.report("background", step, found)
}

// sortOf names the server and the request, without which board or article it is for.
func sortOf(record protocol.Record) string {
	switch {
	case record.GRPC != nil:
		return record.GRPC.Server + " " + record.GRPC.Method
	case record.HTTP != nil:
		path, _, _ := strings.Cut(record.HTTP.Path, "?")
		segments := strings.Split(path, "/")
		for i := 1; i < len(segments); i++ {
			switch segments[i-1] {
			case "board", "article", "bbs", "cls":
				segments[i] = "*"
			}
		}
		return record.HTTP.Server + " " + record.HTTP.Method + " " + strings.Join(segments, "/")
	}
	return "mail"
}
