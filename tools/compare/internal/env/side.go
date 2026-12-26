package env

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// Side is one backend with everything that it talks to.
type Side struct {
	Name string
	// Backends are one, or two that share everything else.
	Backends []*Backend

	run      *Run
	image    string
	goPttbbs string

	agent    *link
	outsider *link
}

// Backend is one that is running on a side.
type Backend struct {
	// IsGo is whether this is the Go version of the backend.
	IsGo bool

	side     *Side
	role     string
	binaries string
}

// roles are the names of the containers of the backends. The first one is also the host in the
// configuration and in the requests.
var roles = []string{"backend", "second"}

// Addresses are those of the agent, which is a trusted proxy, and of the outsider, which is not.
func (s *Side) Addresses() [2]string { return [2]string{s.agent.address, s.outsider.address} }

const (
	// BackendURL and MetricsURL are what the requests ask for. Whose they are is up to Address and
	// MetricsAddress.
	BackendURL = "http://backend:3457"
	MetricsURL = "http://backend:9457/metrics"
)

func (b *Backend) String() string {
	if b.IsGo {
		return "the Go version"
	}
	return "the other version"
}

func (b *Backend) Address() string { return b.role + ":3457" }

func (b *Backend) MetricsAddress() string { return b.role + ":9457" }

func (s *Side) network() string { return Prefix + s.run.ID + "-" + s.Name }

func (s *Side) container(role string) string { return s.network() + "-" + role }

const maxLogSize = "64m"

type container struct {
	role    string
	image   string
	memory  string
	cpus    string
	options []string
	command []string
}

// arguments are the ones of docker run and docker create.
func (s *Side) arguments(c container) []string {
	arguments := []string{
		"--name", s.container(c.role),
		"--hostname", c.role,
		"--label", runLabel + "=" + s.run.ID,
		"--network", s.network(),
		// An address that nobody has: the containers know each other's names from Docker itself.
		"--dns", "192.0.2.1",
		"--memory", c.memory, "--memory-swap", c.memory,
		"--cpus", c.cpus,
		"--pids-limit", "512",
	}
	arguments = append(arguments, c.options...)
	return append(append(arguments, c.image), c.command...)
}

// detached are the arguments for a container that stays in the background. Docker keeps what such a
// container writes on the disk, without a limit of its own.
func (s *Side) detached(c container) []string {
	return append([]string{"run", "--detach", "--log-driver", "json-file", "--log-opt", "max-size=" + maxLogSize}, s.arguments(c)...)
}

func (s *Side) start(ctx context.Context) error {
	docker := s.run.docker
	_, err := docker.run("network", "create", "--internal",
		"--label", runLabel+"="+s.run.ID, s.network())
	if err != nil {
		return err
	}
	directory := s.run.Directory
	bbsCommand := []string{"bash", "/opt/entry/bbs.sh", string(s.run.Mode)}
	readOnly := func(from, to string) string { return from + ":" + to + ":ro" }
	for _, c := range []container{
		{
			role: "mongo", image: "mongo:4.4", memory: "512m", cpus: "1",
			// The image declares volumes, which would outlive the container.
			options: []string{"--network-alias", "mongo", "--tmpfs", "/data/db", "--tmpfs", "/data/configdb"},
			command: []string{"mongod", "--bind_ip_all", "--wiredTigerCacheSizeGB", "0.25"},
		},
		{
			role: "redis", image: "redis:7-alpine", memory: "32m", cpus: "0.5",
			options: []string{"--network-alias", "redis", "--tmpfs", "/data"},
			command: []string{"redis-server", "--save", "", "--appendonly", "no"},
		},
		{
			role: "bbs", image: s.image, memory: "256m", cpus: "1",
			options: []string{
				"--network-alias", "bbs", "--init",
				"--volume", readOnly(filepath.Join(s.run.paths.Tool, "docker", "bbs.sh"), "/opt/entry/bbs.sh"),
				"--volume", readOnly(s.goPttbbs, "/opt/go-pttbbs"),
				"--volume", readOnly(filepath.Join(directory, "go-pttbbs"), "/etc/go-pttbbs"),
				"--volume", readOnly(filepath.Join(s.run.paths.GoBackend, "docs/examples/home"), "/seed"),
				"--volume", readOnly(filepath.Join(directory, "articles"), "/articles"),
			},
			command: bbsCommand,
		},
	} {
		if err := ctx.Err(); err != nil {
			return context.Cause(ctx)
		}
		if _, err := docker.run(s.detached(c)...); err != nil {
			return err
		}
	}
	if err := s.startAgent(ctx); err != nil {
		return err
	}
	waitFor := []string{"mongo:27017", "redis:6379", "bbs:3456"}
	if s.run.Mode == Full {
		waitFor = append(waitFor, "bbs:5150", "bbs:5151")
	}
	for _, address := range waitFor {
		if err := s.wait(ctx, address); err != nil {
			return err
		}
	}
	if s.run.Mode == Full {
		return s.registerVisitor(ctx)
	}
	return ctx.Err()
}

// visitor is the user for requests without a login, in the mode in which there has to be one.
const visitor = "visitor"

func (s *Side) registerVisitor(ctx context.Context) error {
	answer, err := s.Do(ctx, protocol.Command{Name: protocol.CommandSend, Request: &protocol.Request{
		Method: "POST",
		URL:    "http://bbs:3456/v1/register",
		Header: map[string][]string{"Content-Type": {"application/json"}, "X-Forwarded-For": {"127.0.0.1"}},
		Body:   []byte(`{"client_info": "compare", "username": "` + visitor + `", "password": "visitor", "over18": true}`),
	}})
	if err != nil {
		return err
	}
	if answer.Response.Status != 200 {
		return fmt.Errorf("go-pttbbs does not register a user: %d %s", answer.Response.Status, answer.Response.Body)
	}
	return nil
}

// ExtraConfig is the configuration for the extra binaries. Those of the Go version cannot read an
// ini file: they do not register the format with the library, which no longer has it built in.
func (b *Backend) ExtraConfig() string {
	if b.IsGo {
		return "extra.json"
	}
	return "production.ini"
}

func (s *Side) startAgent(ctx context.Context) error {
	tool, err := os.Executable()
	if err != nil {
		return err
	}
	toolVolume := []string{"--volume", tool + ":/opt/compare:ro"}
	options := append(slices.Clone(toolVolume),
		"--volume", filepath.Join(s.run.paths.GoBackend, "docs/examples/static/ptt_cc_websites")+":/fixtures/web:ro")
	for _, alias := range []string{"agent", "go-pttbbs", "web", "lemmy", "pttbbs-lemmy", "zk", "mail"} {
		options = append(options, "--network-alias", alias)
	}
	var keep []string
	if s.run.options.Keep {
		keep = []string{"keep"}
	}
	if s.agent, err = s.connect(ctx, container{
		role: "agent", image: s.image, memory: "128m", cpus: "1", options: options,
		command: append([]string{"/opt/compare", "agent"}, keep...),
	}); err != nil {
		return err
	}
	s.outsider, err = s.connect(ctx, container{
		role: "outsider", image: s.image, memory: "32m", cpus: "0.5", options: toolVolume,
		command: append([]string{"/opt/compare", "agent", "outsider"}, keep...),
	})
	return err
}

// container has the programs and the configuration of the backend.
func (b *Backend) container(role string, command []string) container {
	return container{
		role: role, image: b.side.image, memory: "256m", cpus: "1",
		options: []string{
			"--network-alias", role,
			"--user", "bbs", "--workdir", "/etc/pttbbs-backend",
			"--volume", b.binaries + ":/opt/backend:ro",
			"--volume", filepath.Join(b.side.run.Directory, "backend") + ":/etc/pttbbs-backend:ro",
			"--volume", filepath.Join(b.side.run.paths.Tool, "etc", "static") + ":/static:ro",
		},
		command: command,
	}
}

// Start starts it for the first time.
func (b *Backend) Start(ctx context.Context) error {
	c := b.container(b.role, []string{"/opt/backend/" + backendBinary, "-ini", "production.ini"})
	if _, err := b.side.run.docker.run(b.side.detached(c)...); err != nil {
		return err
	}
	return b.side.wait(ctx, b.Address())
}

// Restart makes the background jobs run again.
func (b *Backend) Restart(ctx context.Context) error {
	if _, err := b.side.run.docker.run("restart", "--time", "10", b.side.container(b.role)); err != nil {
		return err
	}
	return b.side.wait(ctx, b.Address())
}

func (s *Side) wait(ctx context.Context, address string) error {
	_, err := s.Do(ctx, protocol.Command{Name: protocol.CommandWait, Address: address})
	return err
}

// Do has the agent carry out a command.
func (s *Side) Do(ctx context.Context, command protocol.Command) (*protocol.Answer, error) {
	return s.agent.do(ctx, command)
}

// SendFromOutside sends a request from an address that is not one of the trusted proxies.
func (s *Side) SendFromOutside(ctx context.Context, request *protocol.Request) (*protocol.Answer, error) {
	return s.outsider.do(ctx, protocol.Command{Name: protocol.CommandSend, Request: request})
}

// StopBackends ends them for good.
func (s *Side) StopBackends() error {
	arguments := []string{"stop", "--time", "10"}
	for _, backend := range s.Backends {
		arguments = append(arguments, s.container(backend.role))
	}
	_, err := s.run.docker.run(arguments...)
	return err
}

// Execute runs one of the extra binaries, and returns its output and its exit status.
func (b *Backend) Execute(command []string) ([]byte, int, error) {
	c := b.container("command", append([]string{"/opt/backend/" + command[0]}, command[1:]...))
	process := b.side.run.docker.command(append([]string{"run", "--rm", "--log-driver", "none"}, b.side.arguments(c)...)...)
	var stdout, stderr bytes.Buffer
	process.Stdout, process.Stderr = &stdout, &stderr
	err := process.Run()
	var exit *exec.ExitError
	if errors.As(err, &exit) {
		if exit.ExitCode() >= 125 {
			// docker itself uses these.
			return nil, 0, fmt.Errorf("%s: %w: %s", command[0], err, stderr.String())
		}
		err = nil
	}
	return stdout.Bytes(), process.ProcessState.ExitCode(), err
}
