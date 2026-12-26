package env

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// ErrNothingToChange is for databases that lack what a step wants to change before its request.
var ErrNothingToChange = errors.New("cannot prepare the databases")

// link is the connection to an agent in a container.
type link struct {
	// address is the one that the backend sees.
	address string

	process *exec.Cmd
	input   io.WriteCloser
	output  *json.Decoder
	// log gets what the agent writes to stderr, and a line for each command.
	log io.Writer
}

// connect starts the container of an agent and waits until it is ready.
func (s *Side) connect(ctx context.Context, c container) (*link, error) {
	log, err := os.OpenFile(filepath.Join(s.run.Directory, s.Name+"-"+c.role+".log"), os.O_CREATE|os.O_WRONLY|os.O_APPEND, 0o644)
	if err != nil {
		return nil, err
	}
	// The answers hold whole databases. Docker would keep all of them.
	arguments := append([]string{"run", "--interactive", "--log-driver", "none"}, s.arguments(c)...)
	l := &link{process: s.run.docker.command(arguments...), log: log}
	l.process.Stderr = log
	if l.input, err = l.process.StdinPipe(); err != nil {
		return nil, err
	}
	output, err := l.process.StdoutPipe()
	if err != nil {
		return nil, err
	}
	l.output = json.NewDecoder(output)
	if err := l.process.Start(); err != nil {
		return nil, err
	}
	answer, err := l.receive(ctx)
	if err != nil {
		return nil, fmt.Errorf("the %s did not start: %w", c.role, err)
	}
	if len(answer.Addresses) != 1 {
		return nil, fmt.Errorf("the %s has the addresses %v, not one", c.role, answer.Addresses)
	}
	l.address = answer.Addresses[0]
	return l, nil
}

// release ends the docker command that is attached to the agent, but not the agent.
func (l *link) release() error {
	if l == nil || l.process.Process == nil {
		return nil
	}
	// The command may run below sg.
	if err := syscall.Kill(-l.process.Process.Pid, syscall.SIGKILL); err != nil {
		return err
	}
	_ = l.process.Wait()
	return nil
}

func (l *link) do(ctx context.Context, command protocol.Command) (*protocol.Answer, error) {
	line, err := json.Marshal(command)
	if err != nil {
		return nil, err
	}
	fmt.Fprintf(l.log, "%s %s\n", time.Now().Format(time.TimeOnly), command.Name)
	if _, err := l.input.Write(append(line, '\n')); err != nil {
		return nil, fmt.Errorf("the agent is gone: %w", err)
	}
	return l.receive(ctx)
}

func (l *link) receive(ctx context.Context) (*protocol.Answer, error) {
	type result struct {
		answer protocol.Answer
		err    error
	}
	received := make(chan result, 1)
	start := l.output.InputOffset()
	go func() {
		var r result
		r.err = l.output.Decode(&r.answer)
		received <- r
	}()
	select {
	case <-ctx.Done():
		return nil, context.Cause(ctx)
	case <-time.After(3 * time.Minute):
		return nil, errors.New("the agent does not answer")
	case r := <-received:
		if r.err != nil {
			return nil, fmt.Errorf("the agent is gone: %w", r.err)
		}
		fmt.Fprintf(l.log, "%s  answer of %d bytes %s\n", time.Now().Format(time.TimeOnly), l.output.InputOffset()-start, r.answer.Error)
		if r.answer.NothingToChange {
			return nil, fmt.Errorf("%w: %s", ErrNothingToChange, r.answer.Error)
		}
		if r.answer.Error != "" {
			return nil, errors.New(r.answer.Error)
		}
		return &r.answer, nil
	}
}
