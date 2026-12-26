// Package agent is the end of the tool inside the network of one side. It is the client of the
// backend and everything that the backend connects to, and records what it is sent.
package agent

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"strings"
	"sync"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

type agent struct {
	recorder recorder
	tampers  tampers
	failures failures
	state    *state
	servers  map[string]*server
}

// recorder keeps the records in the order in which the servers answered.
type recorder struct {
	mu      sync.Mutex
	records []protocol.Record
}

func (r *recorder) add(record protocol.Record) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.records = append(r.records, record)
}

func (r *recorder) since(from int) []protocol.Record {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.records[min(from, len(r.records)):]
}

type Options struct {
	// Keep has the agent go on when the input ends, because the backend reaches everything through
	// it.
	Keep bool
	// Outsider is for an agent that only sends requests, from an address of its own.
	Outsider bool
}

// Run serves until the input ends, which it also does when the host process dies.
func Run(input io.Reader, output io.Writer, options Options) error {
	a := &agent{state: newState(), servers: map[string]*server{}}
	if !options.Outsider {
		if err := a.serve(); err != nil {
			return err
		}
	}

	addresses, err := ownAddresses()
	if err != nil {
		return err
	}
	encoder := json.NewEncoder(output)
	if err := encoder.Encode(protocol.Answer{Addresses: addresses}); err != nil {
		return err
	}
	decoder := json.NewDecoder(input)
	for {
		var command protocol.Command
		if err := decoder.Decode(&command); err == io.EOF {
			if options.Keep {
				select {}
			}
			return nil
		} else if err != nil {
			return err
		}
		answer, err := a.do(command)
		if err != nil {
			answer = &protocol.Answer{Error: err.Error(), NothingToChange: errors.Is(err, errNothingToChange)}
		}
		if err := encoder.Encode(answer); err != nil {
			return err
		}
	}
}

func ownAddresses() ([]string, error) {
	all, err := net.InterfaceAddrs()
	if err != nil {
		return nil, err
	}
	var addresses []string
	for _, address := range all {
		if network, ok := address.(*net.IPNet); ok && !network.IP.IsLoopback() && network.IP.To4() != nil {
			addresses = append(addresses, network.IP.String())
		}
	}
	return addresses, nil
}

func (a *agent) do(command protocol.Command) (*protocol.Answer, error) {
	switch command.Name {
	case protocol.CommandSend:
		response, err := send(command.Request)
		if err == nil {
			a.tampers.response(response)
		}
		return &protocol.Answer{Response: response}, err
	case protocol.CommandWait:
		return &protocol.Answer{}, waitFor(command.Address)
	case protocol.CommandRecords:
		return &protocol.Answer{Records: a.recorder.since(command.From)}, nil
	case protocol.CommandSnapshot:
		snapshot, err := a.state.snapshot()
		return &protocol.Answer{Snapshot: snapshot}, err
	case protocol.CommandFail:
		return &protocol.Answer{}, a.fail(command.Failures)
	case protocol.CommandPrepare:
		return &protocol.Answer{}, a.state.prepare(command.Changes, command.Check)
	case protocol.CommandTamper:
		return &protocol.Answer{}, a.tamper(command.Tamper)
	}
	return nil, fmt.Errorf("unknown command %q", command.Name)
}

func waitFor(address string) error {
	var err error
	for start := time.Now(); time.Since(start) < patience; time.Sleep(100 * time.Millisecond) {
		var connection net.Conn
		if connection, err = net.DialTimeout("tcp", address, time.Second); err == nil {
			return connection.Close()
		}
	}
	return fmt.Errorf("%s does not answer: %w", address, err)
}

// tampers are changes that wait for something to change.
type tampers struct {
	mu      sync.Mutex
	pending []*protocol.Tamper
}

func (t *tampers) add(tamper *protocol.Tamper) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.pending = append(t.pending, tamper)
}

// take returns the first pending change of this kind that applies, once.
func (t *tampers) take(kind string, applies func(*protocol.Tamper) bool) *protocol.Tamper {
	t.mu.Lock()
	defer t.mu.Unlock()
	for i, tamper := range t.pending {
		if tamper.Kind == kind && applies(tamper) {
			t.pending = append(t.pending[:i:i], t.pending[i+1:]...)
			return tamper
		}
	}
	return nil
}

func (t *tampers) response(response *protocol.Response) {
	if tamper := t.take(protocol.TamperStatus, func(tamper *protocol.Tamper) bool {
		return fmt.Sprint(response.Status) == tamper.Old
	}); tamper != nil {
		fmt.Sscan(tamper.New, &response.Status)
	}
	t.header(protocol.TamperHeader, response.Header)
	response.Body = t.text(protocol.TamperBody, response.Body)
}

func (t *tampers) header(kind string, header http.Header) {
	tamper := t.take(kind, func(tamper *protocol.Tamper) bool {
		return strings.Contains(strings.Join(header[tamper.Target], "\n"), tamper.Old)
	})
	if tamper == nil {
		return
	}
	values := header[tamper.Target]
	for i := range values {
		values[i] = strings.Replace(values[i], tamper.Old, tamper.New, 1)
	}
}

func (t *tampers) text(kind string, content []byte) []byte {
	tamper := t.take(kind, func(tamper *protocol.Tamper) bool {
		return bytes.Contains(content, []byte(tamper.Old))
	})
	if tamper == nil {
		return content
	}
	return bytes.Replace(content, []byte(tamper.Old), []byte(tamper.New), 1)
}

func (t *tampers) wait() time.Duration {
	tamper := t.take(protocol.TamperUpstreamWait, func(*protocol.Tamper) bool { return true })
	if tamper == nil {
		return 0
	}
	return time.Duration(tamper.Milliseconds) * time.Millisecond
}

func (a *agent) tamper(tamper *protocol.Tamper) error {
	if tamper.Databases() {
		return a.state.tamper(tamper)
	}
	a.tampers.add(tamper)
	return nil
}

func logged(what string, err error) {
	if err != nil {
		log.Printf("%s: %v", what, err)
	}
}
