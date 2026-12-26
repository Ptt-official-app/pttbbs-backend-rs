// Package env builds the backends, starts everything that a side needs in containers, and removes
// it again.
package env

import (
	"bytes"
	"crypto/sha256"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
)

const (
	// Prefix starts the name of everything that the tool creates in Docker.
	Prefix = "pttbbs-rs-compare-"
	// runLabel holds the id of the run, and is how a run finds what it has to remove.
	runLabel = "pttbbs-rs-compare"
)

// docker talks to the daemon with the docker command. A shell that is older than the membership of
// its user in the docker group may only do so through sg.
type docker struct{ needsGroup bool }

func newDocker() (docker, error) {
	var out []byte
	var err error
	for _, d := range []docker{{}, {needsGroup: true}} {
		if out, err = d.command("version", "--format", "{{.Server.Version}}").CombinedOutput(); err == nil {
			return d, nil
		}
	}
	return docker{}, fmt.Errorf("docker does not answer: %w: %s", err, out)
}

func (d docker) command(args ...string) *exec.Cmd {
	command := exec.Command("docker", args...)
	if d.needsGroup {
		quoted := []string{"exec", "docker"}
		for _, arg := range args {
			quoted = append(quoted, "'"+strings.ReplaceAll(arg, "'", `'\''`)+"'")
		}
		command = exec.Command("sg", "docker", "-c", strings.Join(quoted, " "))
	}
	// Ctrl-C reaches the whole process group. The tool alone decides what ends when.
	command.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	return command
}

// run returns the standard output. It is never cut short, so that whatever it creates is there
// for the cleanup to find.
func (d docker) run(args ...string) (string, error) {
	command := d.command(args...)
	var stdout, stderr bytes.Buffer
	command.Stdout, command.Stderr = &stdout, &stderr
	if err := command.Run(); err != nil {
		return stdout.String(), fmt.Errorf("docker %s: %w: %s", args[0], err, strings.TrimSpace(stderr.String()))
	}
	return stdout.String(), nil
}

// remove deletes the containers and the networks of a run.
func (d docker) remove(id string) error {
	filter := "label=" + runLabel + "=" + id
	containers, err := d.run("ps", "--all", "--quiet", "--filter", filter)
	if err != nil {
		return err
	}
	var failures []error
	if ids := strings.Fields(containers); len(ids) > 0 {
		_, err := d.run(append([]string{"rm", "--force", "--volumes"}, ids...)...)
		failures = append(failures, err)
	}
	networks, err := d.run("network", "ls", "--quiet", "--filter", filter)
	failures = append(failures, err)
	if ids := strings.Fields(networks); len(ids) > 0 {
		_, err := d.run(append([]string{"network", "rm"}, ids...)...)
		failures = append(failures, err)
	}
	return errors.Join(failures...)
}

// runID is what Prepare makes. Clean deletes a directory of that name.
var runID = regexp.MustCompile(`^[0-9a-f]{8}$`)

// Clean removes what a run with --keep or with differences left behind.
func (p Paths) Clean(id string) error {
	if !runID.MatchString(id) {
		return fmt.Errorf("%q is not the name of a run", id)
	}
	d, err := newDocker()
	if err != nil {
		return err
	}
	return errors.Join(d.remove(id), os.RemoveAll(p.runDirectory(id)))
}

// image returns the environment image, which is built when there is none for this Dockerfile.
func (d docker) image(directory string) (string, error) {
	content, err := os.ReadFile(filepath.Join(directory, "Dockerfile"))
	if err != nil {
		return "", err
	}
	tag := fmt.Sprintf("%senv:%x", Prefix, sha256.Sum256(content))[:len(Prefix)+4+12]
	if _, err := d.run("image", "inspect", tag); err == nil {
		return tag, nil
	}
	fmt.Fprintln(os.Stderr, "building the environment image, which takes a few minutes")
	command := d.command("build", "--tag", tag, directory)
	command.Stdout, command.Stderr = os.Stderr, os.Stderr
	return tag, command.Run()
}
