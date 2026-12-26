package env

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// Paths are the directories that a run reads from and writes to.
type Paths struct {
	// Tool is tools/compare.
	Tool string
	// Cache holds the binaries, and a directory for each run.
	Cache string
	// GoBackend and GoPttbbs are checkouts of the reference. They are never written to.
	GoBackend string
	GoPttbbs  string
	Go        string
}

const backendBinary = "pttbbs-backend"

// ExtraBinaries are the other programs that come with the backend.
var ExtraBinaries = []string{"mandloadmanarticles", "boarddreadcontent"}

// GoBackend is the name that selects the Go version of the backend.
const GoBackend = "go"

// binaries returns the directory with the programs of a backend, which is either GoBackend or the
// path of the executable of another version.
func (p Paths) binaries(backend string) (string, error) {
	if backend == GoBackend {
		return p.buildGoBackend()
	}
	path, err := filepath.Abs(backend)
	if err != nil {
		return "", err
	}
	if filepath.Base(path) != backendBinary {
		return "", fmt.Errorf("the executable %s is not called %s", path, backendBinary)
	}
	if _, err := os.Stat(path); err != nil {
		return "", err
	}
	return filepath.Dir(path), nil
}

func (p Paths) buildGoBackend() (string, error) {
	flags, revision, err := versionFlags(p.GoBackend, "github.com/Ptt-official-app/pttbbs-backend/types")
	if err != nil {
		return "", err
	}
	directory := filepath.Join(p.Cache, "bin", "go-"+revision)
	if err := p.build(p.GoBackend, filepath.Join(directory, backendBinary), ".", "-ldflags", flags); err != nil {
		return "", err
	}
	for _, name := range ExtraBinaries {
		if err := p.build(p.GoBackend, filepath.Join(directory, name), "./"+name); err != nil {
			return "", err
		}
	}
	return directory, nil
}

func (p Paths) buildGoPttbbs() (string, error) {
	flags, _, err := versionFlags(p.GoPttbbs, "github.com/Ptt-official-app/go-pttbbs/types")
	if err != nil {
		return "", err
	}
	directory := filepath.Join(p.Cache, "bin", "go-pttbbs")
	return directory, p.build(p.GoPttbbs, filepath.Join(directory, "go-pttbbs"), "./go-pttbbs", "-ldflags", flags)
}

// versionFlags returns the flags that build the two versions into a program, which the backend
// passes on, and the revision of the checkout.
func versionFlags(checkout, types string) (flags, revision string, err error) {
	if revision, err = git(checkout, "rev-parse", "--short", "HEAD"); err != nil {
		return "", "", err
	}
	description, err := git(checkout, "describe", "--tags")
	if err != nil {
		return "", "", err
	}
	return fmt.Sprintf("-X %s.VERSION=%s -X %s.GIT_VERSION=%s", types, description, types, revision), revision, nil
}

func git(checkout string, args ...string) (string, error) {
	out, err := exec.Command("git", append([]string{"-C", checkout}, args...)...).Output()
	if err != nil {
		return "", fmt.Errorf("git %s in %s: %w", args[0], checkout, err)
	}
	return strings.TrimSpace(string(out)), nil
}

func (p Paths) build(module, output, target string, flags ...string) error {
	args := append([]string{"-C", module, "build", "-tags", "docker", "-o", output}, flags...)
	return p.goCommand(append(args, target)...)
}

func (p Paths) goCommand(args ...string) error {
	command := exec.Command(p.Go, args...)
	out, err := command.CombinedOutput()
	if err != nil {
		return fmt.Errorf("go %s: %w\n%s", strings.Join(args, " "), err, out)
	}
	return nil
}

// Route is one that the Go backend registers.
type Route struct {
	Method string `json:"method"`
	Path   string `json:"path"`
}

// Routes asks the router of the Go backend which routes it has, in the two modes.
func (p Paths) Routes(allGuest bool) ([]Route, error) {
	overlay, err := json.Marshal(map[string]map[string]string{"Replace": {
		filepath.Join(p.GoBackend, "zz_compare_routes.go"): filepath.Join(p.Tool, "_routes", "routes.go"),
	}})
	if err != nil {
		return nil, err
	}
	directory := filepath.Join(p.Cache, "bin", "routes")
	if err := os.MkdirAll(directory, 0o755); err != nil {
		return nil, err
	}
	overlayFile := filepath.Join(directory, "overlay.json")
	if err := os.WriteFile(overlayFile, overlay, 0o644); err != nil {
		return nil, err
	}
	binary := filepath.Join(directory, "routes")
	if err := p.build(p.GoBackend, binary, ".", "-overlay", overlayFile); err != nil {
		return nil, err
	}
	command := exec.Command(binary)
	command.Dir = directory
	command.Env = append(os.Environ(), fmt.Sprintf("COMPARE_ROUTES_ALL_GUEST=%t", allGuest))
	out, err := command.Output()
	if err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) {
			return nil, fmt.Errorf("listing the routes: %w: %s", err, exit.Stderr)
		}
		return nil, err
	}
	var routes []Route
	return routes, json.Unmarshal(out, &routes)
}
