package runner

import (
	"context"
	"crypto/ed25519"
	"errors"
	"fmt"
	"io"
	"maps"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// csrfSecret is the CSRF_SECRET of etc/production.ini.
const csrfSecret = "compare_csrf_secret"

const (
	// idle is how long the background jobs have to be quiet to have finished. They wait up to 10
	// seconds between two boards.
	idle = 13 * time.Second
	// lastJob is when, after the start of the backend, the last of the jobs begins.
	lastJob = 25 * time.Second
	// settle is how long the two sides get to reach the same state. The backends finish some
	// writes after they answered.
	settle       = 10 * time.Second
	pollInterval = 150 * time.Millisecond
)

// Finding is a difference, and where it turned up.
type Finding struct {
	Case string
	Step string
	diff.Difference
}

type Runner struct {
	run      *env.Run
	cases    []*Case
	pairs    []*Pair
	allowed  []*diff.Allowed
	minimum  Minimum
	tampers  []*Tamper
	comparer *diff.Comparer
	progress io.Writer
	// differences gets each finding at once, for a run that does not reach its end.
	differences io.Writer

	values [2]values
	// seen counts the records that were fetched, and jobs are those of the background jobs.
	seen     [2]int
	jobs     [2][]protocol.Record
	reported map[string]bool
	findings []Finding
	// snapshots are the latest ones.
	snapshots [2]*protocol.Snapshot
	stopped   bool
	// turns has the backend for each step, when a side has two.
	turns map[*Step]int
	turn  int
	// Exchanges are what the two write for each other.
	Exchanges []*Exchange
	// Steps counts the ones that ran.
	Steps int
	// Skipped are the ones that did not.
	Skipped []Skipped
	// lost are the values that a step should have saved, and did not on both sides.
	lost map[string]bool
	// Show prints what side a does, which helps when writing cases.
	Show bool
}

// Data is what the files next to the tool say.
type Data struct {
	Rules   []*diff.Rule
	Allowed []*diff.Allowed
	Cases   []*Case
	Minimum map[env.Mode]Minimum
	// Pairs are for two backends that share the databases.
	Pairs []*Pair
}

func New(run *env.Run, data Data, tampers []*Tamper, progress, differences io.Writer) *Runner {
	keys := diff.Keys{
		HMAC:    map[string][]byte{"the CSRF secret": []byte(csrfSecret)},
		Ed25519: map[string]ed25519.PublicKey{"the OIDC key": run.OIDCKey.Public().(ed25519.PublicKey)},
	}
	return &Runner{
		run: run, cases: data.Cases, pairs: data.Pairs, allowed: data.Allowed, minimum: data.Minimum[run.Mode], tampers: tampers, progress: progress, differences: differences,
		comparer: diff.NewComparer(data.Rules, keys),
		values:   [2]values{{}, {}},
		reported: map[string]bool{},
		lost:     map[string]bool{},
	}
}

// Run returns all differences that are not allowed, also those found before an error.
func (r *Runner) Run(ctx context.Context) ([]Finding, error) {
	if err := r.run.Start(ctx); err != nil {
		return nil, err
	}
	if err := r.takeTurns(); err != nil {
		return nil, err
	}
	a, b := r.run.Sides[0].Addresses(), r.run.Sides[1].Addresses()
	for i := range a {
		if err := r.comparer.Bind(a[i], b[i]); err != nil {
			return nil, err
		}
	}
	// The address of the outsider, for the Redis keys that hold it.
	r.values[0]["outsider"], r.values[1]["outsider"] = a[1], b[1]
	if err := r.backgroundJobs(ctx); err != nil {
		return r.findings, err
	}
	number := 0
	for _, c := range r.cases {
		if !c.in(r.run.Mode) {
			continue
		}
		number++
		// The addresses are from a range for documentation.
		client := fmt.Sprintf("198.51.100.%d", number)
		for _, step := range c.Steps {
			ran, err := r.step(ctx, c, step, client)
			if err != nil {
				return r.findings, fmt.Errorf("%s/%s: %w", c.Name, step.Name, err)
			}
			if ran {
				r.Steps++
			}
		}
	}
	r.compareJobs("the end", anyNumber)
	return r.findings, nil
}

func (r *Runner) takeTurns() (err error) {
	if len(r.run.Sides[0].Backends) == 1 {
		return nil
	}
	cases := slices.DeleteFunc(slices.Clone(r.cases), func(c *Case) bool { return !c.in(r.run.Mode) })
	for _, pair := range r.pairs {
		r.Exchanges = append(r.Exchanges, &Exchange{Pair: pair})
	}
	r.turns, err = turns(cases, r.pairs)
	return err
}

// backend is the one whose turn it is.
func (r *Runner) backend(side *env.Side) *env.Backend { return side.Backends[r.turn] }

// backgroundJobs starts the backend until its jobs have nothing new to do. The jobs run next to
// each other and use what another one wrote, so how much a single start gets done is up to
// chance: the archive needs the boards, the details need the articles.
// Two backends that share the databases start one after the other.
func (r *Runner) backgroundJobs(ctx context.Context) error {
	starts := []struct {
		name  string
		start func(*env.Side) error
	}{
		{"first start", func(side *env.Side) error { return side.Backends[0].Start(ctx) }},
		{"second start", func(side *env.Side) error {
			if len(side.Backends) > 1 {
				return side.Backends[1].Start(ctx)
			}
			return side.Backends[0].Restart(ctx)
		}},
		{"third start", func(side *env.Side) error { return side.Backends[0].Restart(ctx) }},
	}
	started := time.Now()
	for _, s := range starts {
		fmt.Fprintf(r.progress, "background jobs, %s\n", s.name)
		if err := r.run.Both(s.start); err != nil {
			return err
		}
		if err := r.untilIdle(ctx); err != nil {
			return err
		}
	}
	r.comparer.JobsRan(started, time.Now())
	r.compareJobs("jobs", jobTolerance)
	r.compareTotals("jobs")
	if err := r.compareState(ctx, "background", "jobs", nil); err != nil {
		return err
	}
	for i, side := range r.run.Sides {
		if problems := r.minimum.problems(r.snapshots[i], r.jobs[i]); len(problems) > 0 {
			return fmt.Errorf("side %s: %w: %s", side.Name, ErrIdle, strings.Join(problems, ", "))
		}
	}
	return nil
}

func (r *Runner) untilIdle(ctx context.Context) error {
	start := time.Now()
	last := start
	for time.Since(last) < idle || time.Since(start) < lastJob+idle {
		if time.Since(start) > 10*time.Minute {
			return errors.New("the background jobs do not end")
		}
		if err := env.Sleep(ctx, time.Second); err != nil {
			return err
		}
		records, err := r.fetch(ctx)
		if err != nil {
			return err
		}
		for side := range records {
			if len(records[side]) > 0 {
				last = time.Now()
			}
			r.jobs[side] = append(r.jobs[side], records[side]...)
		}
	}
	return nil
}

// fetch returns the records since the last call.
func (r *Runner) fetch(ctx context.Context) ([2][]protocol.Record, error) {
	var records [2][]protocol.Record
	err := r.both(func(i int, side *env.Side) error {
		answer, err := side.Do(ctx, protocol.Command{Name: protocol.CommandRecords, From: r.seen[i]})
		if err != nil {
			return err
		}
		records[i] = answer.Records
		r.seen[i] += len(answer.Records)
		return nil
	})
	return records, err
}

func (r *Runner) both(do func(int, *env.Side) error) error {
	return r.run.Both(func(side *env.Side) error {
		if side == r.run.Sides[0] {
			return do(0, side)
		}
		return do(1, side)
	})
}

// step returns whether it ran.
func (r *Runner) step(ctx context.Context, c *Case, step *Step, client string) (bool, error) {
	if skipped, err := r.skipWithoutValues(c, step); err != nil || skipped {
		return false, err
	}
	fmt.Fprintf(r.progress, "%s/%s\n", c.Name, step.Name)
	if ready, err := r.before(ctx, c, step); err != nil || !ready {
		return false, err
	}
	r.turn = r.turns[step]
	before := r.snapshots
	if r.turns != nil && len(step.Prepare) > 0 {
		var err error
		if before, err = r.snapshot(ctx); err != nil {
			return false, err
		}
	}
	if err := r.compareStep(ctx, c, step, client); err != nil {
		return true, err
	}
	if r.turns != nil {
		r.exchanged(c, step, before)
	}
	return true, nil
}

func (r *Runner) compareStep(ctx context.Context, c *Case, step *Step, client string) error {
	tampers := r.tampersOf(c.Name, step.Name)
	if err := r.tamper(ctx, tampers, false); err != nil {
		return err
	}

	var responses [2]*protocol.Response
	var found []diff.Difference
	var statuses [2]int
	statusPath := "response.status"
	switch {
	case step.Restart:
		if r.stopped {
			return errStopped
		}
		if err := r.run.Both(func(side *env.Side) error { return r.backend(side).Restart(ctx) }); err != nil {
			return err
		}
		if err := r.untilIdle(ctx); err != nil {
			return err
		}
	case len(step.Run) > 0:
		if err := r.stopBackends(ctx); err != nil {
			return err
		}
		outputs := [2]diff.Item{}
		if err := r.both(func(i int, side *env.Side) error {
			r.values[i]["config"] = r.backend(side).ExtraConfig()
			var command []string
			for _, argument := range step.Run {
				filled, err := r.values[i].fill(argument)
				if err != nil {
					return err
				}
				command = append(command, filled)
			}
			output, status, err := r.backend(side).Execute(command)
			if err != nil {
				return err
			}
			if i == 1 {
				if output, err = tamperOutput(tampers, output); err != nil {
					return err
				}
			}
			outputs[i] = diff.OutputItem(step.Run[0], output, status)
			statuses[i] = status
			return nil
		}); err != nil {
			return err
		}
		found = r.comparer.Items(outputs[0], outputs[1])
		statusPath = outputs[0].Path + ".exit_status"
		if r.Show {
			fmt.Fprintf(r.progress, "    %s\n", shorten(fmt.Sprint(outputs[0].Facts)))
		}
	default:
		if err := r.both(func(i int, side *env.Side) (err error) {
			responses[i], err = r.send(ctx, i, side, step, client)
			return err
		}); err != nil {
			return err
		}
		describe := diff.ResponseItem
		if step.Metrics {
			describe = diff.MetricsItem
		}
		found = r.comparer.Answers(responses[0], responses[1], describe)
		statuses = [2]int{responses[0].Status, responses[1].Status}
	}
	r.report(c.Name, step.Name, found)
	if step.Status != nil {
		r.checkStatus(c.Name, step, statusPath, statuses)
	}
	if responses[0] != nil && !step.Metrics {
		r.checkLists(c.Name, step, responses)
	}
	if len(step.Upstream) > 0 {
		if err := r.fail(ctx, nil); err != nil {
			return err
		}
	}
	if r.Show && responses[0] != nil {
		fmt.Fprintf(r.progress, "    %d %s\n    %s\n", responses[0].Status, responses[0].Header, shorten(string(responses[0].Body)))
	}

	if err := r.tamper(ctx, tampers, true); err != nil {
		return err
	}
	return r.compareState(ctx, c.Name, step.Name, func(records [2][]protocol.Record) error {
		return r.save(c, step, responses, records)
	})
}

// checkStatus reports a side a without the status of the case. Equal is not good enough, as two
// sides whose servers are down look the same. No entry can allow it: allowed.json is about a side b
// that is not like side a.
func (r *Runner) checkStatus(caseName string, step *Step, path string, statuses [2]int) {
	if statuses[0] == *step.Status {
		return
	}
	r.add(Finding{caseName, step.Name, diff.Difference{
		Path: path, A: strconv.Itoa(statuses[0]), B: strconv.Itoa(statuses[1]), Note: fmt.Sprintf("the case expects %d", *step.Status),
	}})
}

func (r *Runner) send(ctx context.Context, i int, side *env.Side, step *Step, client string) (*protocol.Response, error) {
	if r.stopped {
		return nil, errStopped
	}
	request := &protocol.Request{Method: "GET", URL: env.MetricsURL, Address: r.backend(side).MetricsAddress()}
	var err error
	if !step.Metrics {
		if request, err = r.values[i].request(step, client); err != nil {
			return nil, err
		}
		request.Address = r.backend(side).Address()
	}
	var answer *protocol.Answer
	if step.Outside {
		answer, err = side.SendFromOutside(ctx, request)
	} else {
		answer, err = side.Do(ctx, protocol.Command{Name: protocol.CommandSend, Request: request})
	}
	if err != nil {
		return nil, err
	}
	return answer.Response, nil
}

var errStopped = errors.New("the backend is not running any more after a step with run")

// before does what the step needs before its request, and reports whether the step can run. The
// databases change only when both sides have what is to be changed, so that they stay alike.
func (r *Runner) before(ctx context.Context, c *Case, step *Step) (bool, error) {
	now := time.Now()
	for _, token := range step.Mint {
		for i := range r.values {
			if err := r.values[i].mint(token, r.run.OIDCKey, now); err != nil {
				return false, err
			}
		}
		delete(r.lost, token.Name)
	}
	if len(step.Prepare) > 0 {
		prepare := func(check bool) (failed [2]error) {
			_ = r.both(func(i int, side *env.Side) error {
				changes, err := r.values[i].changes(step)
				if err == nil {
					_, err = side.Do(ctx, protocol.Command{Name: protocol.CommandPrepare, Changes: changes, Check: check})
				}
				failed[i] = err
				return nil
			})
			return failed
		}
		if ready, err := r.prepared(c, step, prepare(true)); err != nil || !ready {
			return false, err
		}
		failed := prepare(false)
		if err := errors.Join(failed[0], failed[1]); err != nil {
			return false, err
		}
	}
	if len(step.Upstream) == 0 {
		return true, nil
	}
	failures := slices.Clone(step.Upstream)
	for i := range failures {
		failures[i].Jobs = step.Restart || len(step.Run) > 0
	}
	return true, r.fail(ctx, failures)
}

// fail replaces the failures of the other servers on both sides.
func (r *Runner) fail(ctx context.Context, failures []protocol.Failure) error {
	return r.both(func(_ int, side *env.Side) error {
		_, err := side.Do(ctx, protocol.Command{Name: protocol.CommandFail, Failures: failures})
		return err
	})
}

// stopBackends keeps the background jobs away from what the extra binaries do.
func (r *Runner) stopBackends(ctx context.Context) error {
	if r.stopped {
		return nil
	}
	r.stopped = true
	if err := r.run.Both((*env.Side).StopBackends); err != nil {
		return err
	}
	records, err := r.fetch(ctx)
	if err != nil {
		return err
	}
	for i := range records {
		r.jobs[i] = append(r.jobs[i], records[i]...)
	}
	return nil
}

// compareState compares what a step sent and left in the databases. It asks again for a while when
// there is a difference, and until two answers in a row are the same on both sides.
func (r *Runner) compareState(ctx context.Context, caseName, step string, done func([2][]protocol.Record) error) error {
	var records [2][]protocol.Record
	before := r.comparer.Bindings()
	var found []diff.Difference
	equal := false
	var last [2]*protocol.Snapshot
	for start := time.Now(); ; {
		fetched, err := r.fetch(ctx)
		if err != nil {
			return err
		}
		for i := range fetched {
			for _, record := range fetched[i] {
				if record.FromJob() && !r.stopped {
					r.jobs[i] = append(r.jobs[i], record)
				} else {
					records[i] = append(records[i], record)
				}
			}
		}
		last = r.snapshots
		if r.snapshots, err = r.snapshot(ctx); err != nil {
			return err
		}
		if equal && len(fetched[0])+len(fetched[1]) == 0 &&
			unchanged(last[0], r.snapshots[0]) && unchanged(last[1], r.snapshots[1]) {
			break
		}
		r.comparer.Restore(before)
		found = r.comparer.Unordered(diff.RecordItems(records[0]), diff.RecordItems(records[1]))
		found = append(found, r.comparer.StateDifferences(r.snapshots[0], r.snapshots[1])...)
		wasEqual := equal
		equal = len(r.open(caseName, step, found)) == 0
		if equal && wasEqual || !equal && time.Since(start) > settle {
			break
		}
		if err := env.Sleep(ctx, pollInterval); err != nil {
			return err
		}
	}
	r.report(caseName, step, found)
	if r.Show {
		for _, item := range diff.RecordItems(records[0]) {
			fmt.Fprintf(r.progress, "    %s: %s\n", item.Path, shorten(item.Name))
		}
	}
	if done == nil {
		return nil
	}
	return done(records)
}

func (r *Runner) snapshot(ctx context.Context) ([2]*protocol.Snapshot, error) {
	var snapshots [2]*protocol.Snapshot
	err := r.both(func(i int, side *env.Side) error {
		answer, err := side.Do(ctx, protocol.Command{Name: protocol.CommandSnapshot})
		if err == nil {
			snapshots[i] = answer.Snapshot
		}
		return err
	})
	return snapshots, err
}

// unchanged leaves out the times to live, which always run down.
func unchanged(a, b *protocol.Snapshot) bool {
	return maps.EqualFunc(a.Collections, b.Collections, (*protocol.Collection).Equal) && maps.EqualFunc(a.Redis, b.Redis, func(a, b *protocol.RedisValue) bool {
		return a.Type == b.Type && slices.Equal(a.Values, b.Values)
	})
}

func (r *Runner) save(c *Case, step *Step, responses [2]*protocol.Response, records [2][]protocol.Record) error {
	for _, save := range step.Save {
		var values [2]string
		var found [2]bool
		for i := range responses {
			var mails []*protocol.Mail
			for _, record := range records[i] {
				if record.Mail != nil {
					mails = append(mails, record.Mail)
				}
			}
			values[i], found[i] = save.find(responses[i], mails, r.values[i])
		}
		if err := r.keep(c, step, save.Name, values, found); err != nil {
			return err
		}
	}
	return nil
}

var position = regexp.MustCompile(`\[\d+\]`)

// key is the same for a difference in the databases that a later step finds again.
func key(difference diff.Difference) (string, bool) {
	if !strings.HasPrefix(difference.Path, "mongo.") && !strings.HasPrefix(difference.Path, "redis.") {
		return "", false
	}
	return position.ReplaceAllString(difference.Path, "[]") + " " + difference.Item, true
}

// open returns the differences that are neither allowed nor reported before. The allowed ones go
// first, so that they explain nothing about the rest.
func (r *Runner) open(caseName, step string, found []diff.Difference) []diff.Difference {
	left := slices.DeleteFunc(slices.Clone(found), func(difference diff.Difference) bool {
		return slices.ContainsFunc(r.allowed, func(entry *diff.Allowed) bool { return entry.Covers(caseName, step, difference) })
	})
	return slices.DeleteFunc(diff.WithoutLayoutEcho(left), func(difference diff.Difference) bool {
		k, ok := key(difference)
		return ok && r.reported[k]
	})
}

func (r *Runner) report(caseName, step string, found []diff.Difference) {
	for _, entry := range r.allowed {
		entry.Used = entry.Used || slices.ContainsFunc(found, func(difference diff.Difference) bool {
			return entry.Covers(caseName, step, difference)
		})
	}
	for _, difference := range r.open(caseName, step, found) {
		if k, ok := key(difference); ok {
			r.reported[k] = true
		}
		r.add(Finding{caseName, step, difference})
	}
}

func (r *Runner) add(finding Finding) {
	r.findings = append(r.findings, finding)
	finding.Print(r.differences)
}

// Print writes a finding for a person to read.
func (f Finding) Print(out io.Writer) {
	a, b := excerpt(f.A, f.B)
	where := ""
	if f.Item != "" {
		where = " in " + shorten(f.Item)
	}
	fmt.Fprintf(out, "%s/%s: %s%s\n    a: %s\n    b: %s\n", f.Case, f.Step, f.Path, where, a, b)
	if f.Note != "" {
		fmt.Fprintf(out, "    %s\n", f.Note)
	}
}

const excerptLength = 300

// excerpt cuts two long texts down to where they begin to differ.
func excerpt(a, b string) (string, string) {
	if len(a) <= excerptLength && len(b) <= excerptLength {
		return strconv.Quote(a), strconv.Quote(b)
	}
	common := 0
	for common < min(len(a), len(b)) && a[common] == b[common] {
		common++
	}
	start := max(0, common-40)
	cut := func(text string) string {
		end := min(len(text), start+excerptLength)
		return fmt.Sprintf("%q (from byte %d of %d)", text[min(start, end):end], start, len(text))
	}
	return cut(a), cut(b)
}

func shorten(text string) string {
	if len(text) > excerptLength {
		return text[:excerptLength] + "..."
	}
	return text
}
