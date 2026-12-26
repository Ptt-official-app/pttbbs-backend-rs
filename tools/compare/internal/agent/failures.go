package agent

import (
	"fmt"
	"io"
	"net/http"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// server is one that the backend connects to. It can be stopped and started again.
type server struct {
	start func() error
	stop  func()
}

// serveAs starts a server and keeps it for the failures.
func (a *agent) serveAs(name string, s *server) error {
	a.servers[name] = s
	return s.start()
}

// failures are the ones that the servers have now.
type failures struct {
	mu   sync.Mutex
	all  []protocol.Failure
	down []string
}

func (f *failures) find(server, method, path string, job bool) *protocol.Failure {
	f.mu.Lock()
	defer f.mu.Unlock()
	for _, failure := range f.all {
		if failure.Kind != protocol.FailRefuse && failure.Matches(server, method, path, job) {
			return &failure
		}
	}
	return nil
}

// fail replaces the failures, and starts the servers that were down for the last ones.
func (a *agent) fail(all []protocol.Failure) error {
	a.failures.mu.Lock()
	defer a.failures.mu.Unlock()
	for _, name := range a.failures.down {
		if err := a.servers[name].start(); err != nil {
			return err
		}
	}
	a.failures.down, a.failures.all = nil, all
	for _, failure := range all {
		s, ok := a.servers[failure.Server]
		if !ok {
			return fmt.Errorf("there is no server called %s", failure.Server)
		}
		if failure.Kind == protocol.FailRefuse && !slices.Contains(a.failures.down, failure.Server) {
			s.stop()
			a.failures.down = append(a.failures.down, failure.Server)
		}
	}
	return nil
}

// failHTTP does what the failure says. It ends the handler where the connection has to end.
func failHTTP(w http.ResponseWriter, r *http.Request, failure *protocol.Failure) {
	contentType := "text/plain; charset=utf-8"
	if strings.HasPrefix(failure.Body, "{") {
		contentType = "application/json"
	}
	w.Header().Set("Content-Type", contentType)
	switch failure.Kind {
	case protocol.FailAnswer:
		w.WriteHeader(failure.Status)
		_, _ = io.WriteString(w, failure.Body)
	case protocol.FailCut:
		w.Header().Set("Content-Length", strconv.Itoa(len(failure.Body)+1))
		_, _ = io.WriteString(w, failure.Body)
		logged("cut answer", http.NewResponseController(w).Flush())
	case protocol.FailHang:
		select {
		case <-r.Context().Done():
		case <-time.After(patience):
		}
	}
}

// endsConnection is for the failures after which there must not be an orderly end of the answer.
func endsConnection(failure *protocol.Failure) bool { return failure.Kind != protocol.FailAnswer }
