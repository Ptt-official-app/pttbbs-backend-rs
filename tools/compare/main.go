// Command compare runs two backends side by side, sends both the same requests, and compares
// everything that can be seen from the outside. README.md says how to use it.
package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"os"
	"os/signal"
	"path/filepath"
	"slices"
	"syscall"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/agent"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/runner"
)

const usage = `usage:
  scripts/compare run [--a <backend>] [--b <backend>] [--mode core|full|guest|all] [--show] [--keep]
  scripts/compare exchange [--b <backend>] [--show] [--keep]
  scripts/compare self-test [--keep]
  scripts/compare routes
  scripts/compare clean <run>
`

const (
	exitDifferent = 1
	exitFailed    = 2
)

var (
	errDifferent = errors.New("the two sides are different")
	errUncovered = errors.New("some endpoints lack a case")
)

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM, syscall.SIGHUP)
	defer stop()
	err := command(ctx, os.Args[1:])
	switch {
	case errors.Is(err, errDifferent), errors.Is(err, errUncovered):
		fmt.Fprintln(os.Stderr, err)
		os.Exit(exitDifferent)
	case err != nil:
		fmt.Fprintln(os.Stderr, "compare:", err)
		os.Exit(exitFailed)
	}
}

func command(ctx context.Context, args []string) error {
	name := ""
	if len(args) > 0 {
		name, args = args[0], args[1:]
	}
	switch name {
	case "run":
		return run(ctx, args)
	case "exchange":
		return exchange(ctx, args)
	case "self-test":
		return selfTest(ctx, args)
	case "routes":
		return routes()
	case "clean":
		if len(args) == 1 {
			return clean(args[0])
		}
	case "agent":
		return agent.Run(os.Stdin, os.Stdout, agent.Options{
			Keep: slices.Contains(args, "keep"), Outsider: slices.Contains(args, "outsider"),
		})
	}
	fmt.Fprint(os.Stderr, usage)
	return errors.New("unknown command")
}

// paths come from scripts/compare.
func paths() (env.Paths, error) {
	var missing error
	get := func(name string) string {
		value := os.Getenv(name)
		if value == "" {
			missing = fmt.Errorf("%s is not set; use scripts/compare", name)
		}
		return value
	}
	p := env.Paths{
		Tool:      get("COMPARE_TOOL_DIR"),
		Cache:     get("COMPARE_CACHE_DIR"),
		GoBackend: get("GO_BACKEND_DIR"),
		GoPttbbs:  get("GO_PTTBBS_DIR"),
		Go:        get("GO"),
	}
	return p, missing
}

func clean(id string) error {
	p, err := paths()
	if err != nil {
		return err
	}
	return p.Clean(id)
}

type settings struct {
	paths    env.Paths
	backends [2][]string
	data     runner.Data
	keep     bool
	show     bool
}

func load() (*settings, error) {
	p, err := paths()
	if err != nil {
		return nil, err
	}
	s := &settings{paths: p, backends: [2][]string{{env.GoBackend}, {env.GoBackend}}}
	if s.data.Cases, err = runner.LoadCases(filepath.Join(p.Tool, "cases")); err != nil {
		return nil, err
	}
	if s.data.Rules, err = diff.LoadRules(filepath.Join(p.Tool, "rules.json")); err != nil {
		return nil, err
	}
	if s.data.Minimum, err = runner.LoadMinimum(filepath.Join(p.Tool, "minimum.json")); err != nil {
		return nil, err
	}
	s.data.Pairs, err = runner.LoadPairs(filepath.Join(p.Tool, "exchange.json"), s.data.Cases)
	return s, err
}

func run(ctx context.Context, args []string) error {
	s, err := load()
	if err != nil {
		return err
	}
	flags := flag.NewFlagSet("run", flag.ContinueOnError)
	flags.StringVar(&s.backends[0][0], "a", env.GoBackend, "side a: go, or the path of a pttbbs-backend executable")
	flags.StringVar(&s.backends[1][0], "b", env.GoBackend, "side b: go, or the path of a pttbbs-backend executable")
	mode := flags.String("mode", "all", "core, full, guest or all")
	flags.BoolVar(&s.keep, "keep", false, "leave the containers running for a look inside")
	flags.BoolVar(&s.show, "show", false, "print what side a answers and sends")
	if err := flags.Parse(args); err != nil {
		return err
	}
	if err := s.loadAllowed(s.backends[0][0], s.backends[1][0]); err != nil {
		return err
	}
	modes, err := modesOf(*mode)
	if err != nil {
		return err
	}
	different := false
	for _, mode := range modes {
		found, err := s.compare(ctx, env.Options{Mode: mode}, nil)
		found.print()
		if err != nil {
			return err
		}
		fmt.Printf("%s: %d steps, %d differences, %d steps skipped\n", mode, found.steps, len(found.findings), len(found.skipped))
		different = different || found.different()
	}
	for _, entry := range s.data.Allowed {
		if !entry.Used && *mode == "all" {
			fmt.Printf("allowed.json: %s %s does not happen any more\n", entry.Case, entry.Path)
			different = true
		}
	}
	if different {
		return errDifferent
	}
	return nil
}

// loadAllowed leaves the list empty when a backend is compared with itself, which must not differ.
func (s *settings) loadAllowed(a, b string) (err error) {
	if a != b {
		s.data.Allowed, err = diff.LoadAllowed(filepath.Join(s.paths.Tool, "allowed.json"))
	}
	return err
}

func modesOf(name string) ([]env.Mode, error) {
	if name == "all" {
		return env.Modes, nil
	}
	if !slices.Contains(env.Modes, env.Mode(name)) {
		return nil, fmt.Errorf("unknown mode %q", name)
	}
	return []env.Mode{env.Mode(name)}, nil
}

// exchange has two backends share the databases of each side and take turns with the steps: two Go
// versions on side a, and the Go version and another executable on side b. It runs twice, so that
// each of the two reads what the other one wrote.
func exchange(ctx context.Context, args []string) error {
	s, err := load()
	if err != nil {
		return err
	}
	flags := flag.NewFlagSet("exchange", flag.ContinueOnError)
	other := flags.String("b", env.GoBackend, "go, or the path of a pttbbs-backend executable")
	flags.BoolVar(&s.keep, "keep", false, "leave the containers running for a look inside")
	flags.BoolVar(&s.show, "show", false, "print what side a answers and sends")
	if err := flags.Parse(args); err != nil {
		return err
	}
	if err := s.loadAllowed(env.GoBackend, *other); err != nil {
		return err
	}
	different := false
	for _, b := range [][]string{{env.GoBackend, *other}, {*other, env.GoBackend}} {
		s.backends = [2][]string{{env.GoBackend, env.GoBackend}, b}
		// The other modes have less to exchange, and in full the background jobs of the two
		// backends would overwrite what the cases prepare at different times.
		found, err := s.compare(ctx, env.Options{Mode: env.Core}, nil)
		found.print()
		if err != nil {
			return err
		}
		fmt.Printf("%s first: %d steps, %d differences, %d steps skipped, %d of %d things exchanged\n", b[0],
			found.steps, len(found.findings), len(found.skipped), found.exchanged, found.exchanges)
		different = different || found.different() || found.exchanged < found.exchanges
	}
	if different {
		return errDifferent
	}
	return nil
}

// outcome is what came of a run.
type outcome struct {
	findings []runner.Finding
	skipped  []runner.Skipped
	steps    int
	// exchanged of the exchanges took place.
	exchanged, exchanges int
}

func (o outcome) different() bool { return len(o.findings)+len(o.skipped) > 0 }

func (o outcome) print() {
	for _, finding := range o.findings {
		finding.Print(os.Stdout)
	}
	for _, step := range o.skipped {
		fmt.Println("skipped:", step)
	}
}

func (s *settings) compare(ctx context.Context, options env.Options, tampers []*runner.Tamper) (found outcome, err error) {
	options.Backends, options.Keep = s.backends, s.keep
	environment, err := env.Prepare(s.paths, options)
	if err != nil {
		return found, err
	}
	fmt.Fprintf(os.Stderr, "run %s, %s, in %s\n", environment.ID, options.Mode, environment.Directory)
	defer func() {
		if s.keep {
			fmt.Fprintf(os.Stderr, "the containers are called %s%s-*; remove them with: scripts/compare clean %s\n",
				env.Prefix, environment.ID, environment.ID)
			err = errors.Join(err, environment.Release())
			return
		}
		unexpected := err != nil && !(errors.Is(err, runner.ErrIdle) && options.Settings != nil)
		keepLogs := unexpected && ctx.Err() == nil || found.different() && tampers == nil && options.Settings == nil
		if keepLogs {
			fmt.Fprintf(os.Stderr, "logs: %s\n", environment.Directory)
		}
		err = errors.Join(err, environment.Remove(keepLogs))
	}()
	differences, err := os.Create(filepath.Join(environment.Directory, "differences.txt"))
	if err != nil {
		return found, err
	}
	defer differences.Close()
	r := runner.New(environment, s.data, tampers, os.Stderr, differences)
	r.Show = s.show
	found.findings, err = r.Run(ctx)
	found.skipped, found.steps, found.exchanges = r.Skipped, r.Steps, len(r.Exchanges)
	for _, exchange := range r.Exchanges {
		if exchange.Print(os.Stdout, environment.Sides[1]) {
			found.exchanged++
		}
	}
	return found, err
}

// selfTest changes things on one side of two equal ones, and checks that exactly these are found. Then
// it breaks both sides in the same way, which has to fail too.
func selfTest(ctx context.Context, args []string) error {
	s, err := load()
	if err != nil {
		return err
	}
	flags := flag.NewFlagSet("self-test", flag.ContinueOnError)
	flags.BoolVar(&s.keep, "keep", false, "leave the containers running for a look inside")
	if err := flags.Parse(args); err != nil {
		return err
	}
	tampers, err := runner.LoadTampers(filepath.Join(s.paths.Tool, "selftest.json"), s.data.Cases)
	if err != nil {
		return err
	}
	var problems []string
	for _, mode := range env.Modes {
		ofMode := slices.DeleteFunc(slices.Clone(tampers), func(t *runner.Tamper) bool { return t.Mode != mode })
		if len(ofMode) == 0 {
			continue
		}
		found, err := s.compare(ctx, env.Options{Mode: mode}, ofMode)
		found.print()
		if err != nil {
			return err
		}
		problems = append(problems, runner.CheckTampers(ofMode, found.findings, found.skipped)...)
	}
	// Both sides are equally broken here, so there is no difference to find.
	_, err = s.compare(ctx, env.Options{Mode: env.Guest, Settings: unreachable}, nil)
	switch {
	case err == nil:
		problems = append(problems, "a run without go-pttbbs passed")
	case !errors.Is(err, runner.ErrIdle):
		return err
	default:
		fmt.Println("without go-pttbbs:", err)
	}
	for _, problem := range problems {
		fmt.Println("PROBLEM:", problem)
	}
	fmt.Printf("self-test: %d changes, %d problems\n", len(tampers)+1, len(problems))
	if len(problems) > 0 {
		return errDifferent
	}
	return nil
}

// unreachable has the backends look for go-pttbbs where nothing listens.
var unreachable = map[string]string{"GO_PTTBBS_PREFIX": "http://go-pttbbs:3459/v1"}

func routes() error {
	s, err := load()
	if err != nil {
		return err
	}
	uncovered, err := runner.LoadUncovered(filepath.Join(s.paths.Tool, "uncovered.json"))
	if err != nil {
		return err
	}
	complete := true
	for _, allGuest := range []bool{false, true} {
		all, err := s.paths.Routes(allGuest)
		if err != nil {
			return err
		}
		coverage := runner.Cover(all, s.data.Cases, allGuest)
		total := len(coverage.All)
		fmt.Printf("IS_ALL_GUEST = %t: %d endpoints, %d with a case that succeeds, %d with one that fails\n",
			allGuest, total, total-len(coverage.WithoutSuccess), total-len(coverage.WithoutFailure))
		withoutSuccess, withoutFailure := coverage.Unexplained(uncovered)
		printEndpoints("no case that succeeds, and no reason", withoutSuccess)
		printEndpoints("no case that fails, and no reason", withoutFailure)
		complete = complete && len(withoutSuccess)+len(withoutFailure) == 0
	}
	for _, entry := range uncovered {
		for _, name := range entry.Outdated() {
			fmt.Printf("uncovered.json: %s does not lack a case with %s\n", name, entry.Missing)
			complete = false
		}
	}
	if !complete {
		return errUncovered
	}
	return nil
}

func printEndpoints(title string, endpoints []runner.Endpoint) {
	fmt.Printf("  %s: %d\n", title, len(endpoints))
	for _, endpoint := range endpoints {
		fmt.Printf("    %s %s\n", endpoint.Method, endpoint)
	}
}
