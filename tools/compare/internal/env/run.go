package env

import (
	"context"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/x509"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
)

// Mode is a choice of settings.
type Mode string

const (
	// Core has the settings of the published example: the backend has IS_ALL_GUEST = false and
	// go-pttbbs has IS_ALL_GUEST = true. The popular boards come from the web.
	Core Mode = "core"
	// Full has IS_ALL_GUEST = false for both. go-pttbbs then has the shared memory of PttBBS, and
	// with it the list of all boards, boardd and mand.
	Full Mode = "full"
	// Guest has IS_ALL_GUEST = true for both.
	Guest Mode = "guest"
)

// Modes are all of them, in the order in which they run.
var Modes = []Mode{Core, Full, Guest}

// AllGuest is the setting of the backend.
func (m Mode) AllGuest() bool { return m == Guest }

func (m Mode) pttbbsAllGuest() bool { return m != Full }

// Run is the two sides, and what they share.
type Run struct {
	ID    string
	Mode  Mode
	Sides [2]*Side
	// OIDCKey is what both backends sign access tokens with.
	OIDCKey ed25519.PrivateKey
	// Directory holds the configuration, and the logs of a run that found something.
	Directory string

	options Options
	paths   Paths
	docker  docker
	// backendConfiguration has a mark in place of the addresses, which only the running containers
	// have.
	backendConfiguration []byte
}

func (p Paths) runDirectory(id string) string { return filepath.Join(p.Cache, "runs", id) }

// Options are what differs from one run to another.
type Options struct {
	Mode Mode
	// Backends are one for each side, or two that share the databases of their side.
	Backends [2][]string
	// Settings replaces values in the configuration of both backends.
	Settings map[string]string
	// Keep has the agents outlive this program.
	Keep bool
}

// Prepare builds what the run needs. It starts nothing.
func Prepare(paths Paths, options Options) (*Run, error) {
	d, err := newDocker()
	if err != nil {
		return nil, err
	}
	random := make([]byte, 4)
	if _, err := rand.Read(random); err != nil {
		return nil, err
	}
	run := &Run{ID: hex.EncodeToString(random), Mode: options.Mode, options: options, paths: paths, docker: d}
	run.Directory = paths.runDirectory(run.ID)

	image, err := d.image(filepath.Join(paths.Tool, "docker"))
	if err != nil {
		return nil, err
	}
	goPttbbs, err := paths.buildGoPttbbs()
	if err != nil {
		return nil, err
	}
	for i, name := range []string{"a", "b"} {
		side := &Side{Name: name, run: run, image: image, goPttbbs: goPttbbs}
		for number, backend := range options.Backends[i] {
			binaries, err := paths.binaries(backend)
			if err != nil {
				return nil, err
			}
			side.Backends = append(side.Backends, &Backend{
				IsGo: backend == GoBackend, side: side, role: roles[number], binaries: binaries,
			})
		}
		run.Sides[i] = side
	}
	if err := run.configure(); err != nil {
		return nil, errors.Join(err, os.RemoveAll(run.Directory))
	}
	return run, nil
}

// Start starts both sides at the same time, because the jobs of the backends run on their clocks.
func (r *Run) Start(ctx context.Context) error {
	if err := r.Both(func(side *Side) error { return side.start(ctx) }); err != nil {
		return err
	}
	return r.writeBackendConfiguration()
}

// Both does the same on the two sides at the same time.
func (r *Run) Both(do func(*Side) error) error {
	failures := make(chan error, len(r.Sides))
	for _, side := range r.Sides {
		go func() {
			err := do(side)
			if err != nil {
				err = fmt.Errorf("side %s: %w", side.Name, err)
			}
			failures <- err
		}()
	}
	return errors.Join(<-failures, <-failures)
}

// Release leaves everything running without this program.
func (r *Run) Release() error {
	var failures []error
	for _, side := range r.Sides {
		failures = append(failures, side.agent.release(), side.outsider.release())
	}
	return errors.Join(failures...)
}

// Remove deletes what the run created. The logs go to the directory of the run when they are
// wanted, and the directory goes otherwise.
func (r *Run) Remove(keepLogs bool) error {
	var failures []error
	if keepLogs {
		failures = append(failures, r.saveLogs())
	} else {
		failures = append(failures, os.RemoveAll(r.Directory))
	}
	return errors.Join(append(failures, r.docker.remove(r.ID))...)
}

func (r *Run) saveLogs() error {
	var failures []error
	for _, side := range r.Sides {
		containers := []string{"bbs", "mongo", "redis"}
		for _, backend := range side.Backends {
			containers = append(containers, backend.role)
		}
		for _, role := range containers {
			file, err := os.Create(filepath.Join(r.Directory, side.Name+"-"+role+".log"))
			if err != nil {
				return errors.Join(append(failures, err)...)
			}
			// Docker writes to the file itself, so that a long log takes no memory here.
			command := r.docker.command("logs", side.container(role))
			command.Stdout, command.Stderr = file, file
			// The run may have ended before it started this one, and then the file says so.
			_ = command.Run()
			failures = append(failures, file.Close())
		}
	}
	return errors.Join(failures...)
}

// configure writes the one configuration that both sides read.
func (r *Run) configure() error {
	allGuest := strconv.FormatBool(r.Mode.AllGuest())
	pttbbsAllGuest := strconv.FormatBool(r.Mode.pttbbsAllGuest())
	reference := func(parts ...string) string {
		return filepath.Join(append([]string{r.paths.GoBackend, "docs"}, parts...)...)
	}
	own := func(name string) string { return filepath.Join(r.paths.Tool, "etc", name) }

	files := map[string]string{}
	for _, name := range []string{"ambcjk.big5.txt", "uao250-b2u.big5.txt", "uao250-u2b.big5.txt"} {
		files["backend/"+name] = reference("etc", name)
		files["go-pttbbs/"+name] = filepath.Join(r.paths.GoPttbbs, "docs", "etc", name)
	}
	for _, name := range []string{"attemptlogin", "attemptregister", "emailtoken", "idemailtoken"} {
		files["backend/"+name+".template"] = reference("etc", name+".template")
	}
	for _, name := range []string{"attemptregister", "emailtoken", "idemailtoken"} {
		files["go-pttbbs/"+name+".template"] = filepath.Join(r.paths.GoPttbbs, "docs", "etc", name+".template")
	}
	for _, name := range []string{"brdname_white_list.yaml", "brdname_black_list.yaml"} {
		files["backend/"+name] = own(name)
	}
	for to, from := range files {
		content, err := os.ReadFile(from)
		if err != nil {
			return err
		}
		if err := r.write(to, content); err != nil {
			return err
		}
	}

	if err := r.writeOIDCKey(); err != nil {
		return err
	}
	if err := r.writeArticles(); err != nil {
		return err
	}
	backend, err := os.ReadFile(own("production.ini"))
	if err != nil {
		return err
	}
	guest := "guest"
	if r.Mode == Full {
		// go-pttbbs refuses the requests of a guest that it does not know, does not let anybody
		// register as guest, and the example has no such user.
		guest = visitor
	}
	for name, value := range map[string]string{
		"@IS_ALL_GUEST@":        allGuest,
		"@PTTBBS_IS_ALL_GUEST@": pttbbsAllGuest,
		"@GUEST@":               guest,
	} {
		if backend, err = replaced(backend, name, value); err != nil {
			return err
		}
	}
	for name, value := range r.options.Settings {
		line := regexp.MustCompile(`(?m)^` + regexp.QuoteMeta(name) + `\s*=.*$`)
		if len(line.FindAll(backend, -1)) != 1 {
			return fmt.Errorf("the configuration does not have %s exactly once", name)
		}
		backend = line.ReplaceAllLiteral(backend, []byte(name+" = "+value))
	}
	r.backendConfiguration = backend

	pttbbs, err := os.ReadFile(filepath.Join(r.paths.GoPttbbs, "docs", "config", "01-config.docker.ini"))
	if err != nil {
		return err
	}
	settings := map[string]string{
		"IS_ALL_GUEST = true": "IS_ALL_GUEST = " + pttbbsAllGuest,
		// The example BBSHOME has the directory of each board only once.
		"IS_DUP_BOARD_DIR_PATH = true": "IS_DUP_BOARD_DIR_PATH = false",
		"GUEST      = guest":           "GUEST      = " + guest,
	}
	for old, with := range settings {
		if pttbbs, err = replaced(pttbbs, "\n"+old, "\n"+with); err != nil {
			return err
		}
	}
	return r.write("go-pttbbs/production.ini", pttbbs)
}

// writeBackendConfiguration has both backends trust the agents of both sides, so that the two read
// the same.
func (r *Run) writeBackendConfiguration() error {
	var trusted []string
	for _, side := range r.Sides {
		trusted = append(trusted, side.agent.address+"/32")
	}
	content, err := replaced(r.backendConfiguration, "@TRUSTED_PROXIES@", strings.Join(trusted, ","))
	if err != nil {
		return err
	}
	if err := r.write("backend/production.ini", content); err != nil {
		return err
	}
	asJSON, err := iniToJSON(content)
	if err != nil {
		return err
	}
	// Not production.json, which the Go version would take for the configuration of the backend.
	return r.write("backend/extra.json", asJSON)
}

func (r *Run) writeOIDCKey() error {
	_, private, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return err
	}
	r.OIDCKey = private
	encoded, err := x509.MarshalPKCS8PrivateKey(private)
	if err != nil {
		return err
	}
	return r.write("backend/oidc-signing.pem", pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: encoded}))
}

// iniToJSON translates the simple ini file of this tool.
func iniToJSON(content []byte) ([]byte, error) {
	sections := map[string]map[string]string{}
	var section map[string]string
	for line := range strings.Lines(string(content)) {
		line = strings.TrimSpace(line)
		name, value, isSetting := strings.Cut(line, "=")
		switch {
		case line == "" || line[0] == '#':
		case line[0] == '[':
			section = map[string]string{}
			sections[strings.Trim(line, "[]")] = section
		case isSetting:
			section[strings.TrimSpace(name)] = strings.TrimSpace(value)
		default:
			return nil, fmt.Errorf("the configuration has the line %q", line)
		}
	}
	return json.MarshalIndent(sections, "", "  ")
}

// replaced makes sure that a setting is still where the tool expects it.
func replaced(content []byte, old, with string) ([]byte, error) {
	if strings.Count(string(content), old) != 1 {
		return nil, fmt.Errorf("the configuration does not have %q exactly once", strings.TrimSpace(old))
	}
	return []byte(strings.Replace(string(content), old, with, 1)), nil
}

func (r *Run) write(name string, content []byte) error {
	filename := filepath.Join(r.Directory, name)
	if err := os.MkdirAll(filepath.Dir(filename), 0o755); err != nil {
		return err
	}
	return os.WriteFile(filename, content, 0o644)
}

// Sleep ends early with the error of ctx.
func Sleep(ctx context.Context, duration time.Duration) error {
	select {
	case <-ctx.Done():
		return context.Cause(ctx)
	case <-time.After(duration):
		return nil
	}
}
