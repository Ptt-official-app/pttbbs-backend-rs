package agent

import (
	"bufio"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// serving runs a server called zk that answers "fine" when nothing fails.
func serving(t *testing.T) (*agent, string) {
	t.Helper()
	// The port has to be the same after a restart, so it has to be known before the first start.
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := listener.Addr().String()
	if err := listener.Close(); err != nil {
		t.Fatal(err)
	}
	a := &agent{servers: map[string]*server{}}
	fine := http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { _, _ = io.WriteString(w, "fine") })
	if err := a.serveAs("zk", httpServer(address, a.recording("zk", fine))); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(a.servers["zk"].stop)
	return a, "http://" + address + "/challenge"
}

func fetch(url string) string {
	client := &http.Client{Timeout: 300 * time.Millisecond, Transport: &http.Transport{DisableKeepAlives: true}}
	answer, err := client.Post(url, "text/plain", strings.NewReader("x"))
	if err != nil {
		if strings.Contains(err.Error(), "refused") {
			return "refused"
		}
		if strings.Contains(err.Error(), "EOF") {
			return "closed"
		}
		return "no answer"
	}
	defer answer.Body.Close()
	body, err := io.ReadAll(answer.Body)
	if err != nil {
		return "cut after " + string(body)
	}
	return answer.Status + " " + string(body)
}

func TestAServerFailsAsItIsTold(t *testing.T) {
	a, url := serving(t)
	for _, test := range []struct {
		failure protocol.Failure
		want    string
	}{
		{protocol.Failure{Kind: protocol.FailAnswer, Status: 503, Body: "down"}, "503 Service Unavailable down"},
		{protocol.Failure{Kind: protocol.FailCut, Body: "half"}, "cut after half"},
		{protocol.Failure{Kind: protocol.FailClose}, "closed"},
		{protocol.Failure{Kind: protocol.FailHang}, "no answer"},
		{protocol.Failure{Kind: protocol.FailRefuse}, "refused"},
		{protocol.Failure{Kind: protocol.FailAnswer, Status: 503, Method: "GET"}, "200 OK fine"},
		{protocol.Failure{Kind: protocol.FailAnswer, Status: 503, Path: "/link"}, "200 OK fine"},
		{protocol.Failure{Kind: protocol.FailAnswer, Status: 503, Jobs: true}, "200 OK fine"},
	} {
		test.failure.Server = "zk"
		if err := a.fail([]protocol.Failure{test.failure}); err != nil {
			t.Fatal(err)
		}
		if got := fetch(url); got != test.want {
			t.Errorf("%+v: got %q, want %q", test.failure, got, test.want)
		}
		if err := a.fail(nil); err != nil {
			t.Fatal(err)
		}
		if got := fetch(url); got != "200 OK fine" {
			t.Errorf("after %+v: got %q", test.failure, got)
		}
	}
}

func TestAFailureNeedsAKnownServer(t *testing.T) {
	a, _ := serving(t)
	if err := a.fail([]protocol.Failure{{Server: "nobody", Kind: protocol.FailRefuse}}); err == nil {
		t.Error("the failure was accepted")
	}
}

func TestAMailCanBeRefused(t *testing.T) {
	a := &agent{servers: map[string]*server{"mail": {}}}
	refusal := protocol.Failure{Server: "mail", Kind: protocol.FailAnswer, Method: "RCPT", Status: 550, Body: "no such user"}
	if err := a.fail([]protocol.Failure{refusal}); err != nil {
		t.Fatal(err)
	}
	here, there := net.Pipe()
	defer here.Close()
	go func() { _ = a.receiveMail(there) }()
	replies := bufio.NewReader(here)
	var last string
	for _, line := range []string{"", "MAIL FROM:<a@example.test>", "RCPT TO:<b@example.test>"} {
		if line != "" {
			if _, err := io.WriteString(here, line+"\r\n"); err != nil {
				t.Fatal(err)
			}
		}
		var err error
		if last, err = replies.ReadString('\n'); err != nil {
			t.Fatal(err)
		}
	}
	if last != "550 no such user\r\n" {
		t.Errorf("got %q", last)
	}
}

func TestARequestIsSentAsItIsWritten(t *testing.T) {
	received := make(chan string, 1)
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		var text strings.Builder
		for lines := bufio.NewReader(connection); ; {
			line, err := lines.ReadString('\n')
			text.WriteString(line)
			if err != nil || line == "\r\n" {
				break
			}
		}
		received <- text.String()
		_, _ = io.WriteString(connection, "HTTP/1.1 400 Bad Request\r\nContent-Length: 2\r\n\r\nno")
	}()
	answer, err := send(&protocol.Request{
		Method: "GET", URL: "http://" + listener.Addr().String() + "/%zz/../a b?c=%",
		Header: http.Header{"Origin": {"http://a.test", "http://b.test"}, "Host": {"backend"}},
	})
	if err != nil {
		t.Fatal(err)
	}
	if answer.Status != 400 || string(answer.Body) != "no" {
		t.Errorf("answer: %+v", answer)
	}
	want := "GET /%zz/../a b?c=% HTTP/1.1\r\nConnection: close\r\nHost: backend\r\n" +
		"Origin: http://a.test\r\nOrigin: http://b.test\r\n\r\n"
	if got := <-received; got != want {
		t.Errorf("got %q\nwant %q", got, want)
	}
}

func TestTheAnswerToAHeadHasNoBody(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { w.Header().Set("Content-Length", "5") }))
	defer server.Close()
	answer, err := send(&protocol.Request{Method: "HEAD", URL: server.URL + "/"})
	if err != nil || answer.Header.Get("Content-Length") != "5" || len(answer.Body) != 0 {
		t.Errorf("got %+v, %v", answer, err)
	}
}

func TestTheTimeThatTheBackendWaitedIsRecorded(t *testing.T) {
	a, url := serving(t)
	if err := a.fail([]protocol.Failure{{Server: "zk", Kind: protocol.FailHang}}); err != nil {
		t.Fatal(err)
	}
	a.tampers.add(&protocol.Tamper{Kind: protocol.TamperUpstreamWait, Milliseconds: 5000})
	for _, least := range []int64{5000, 0} {
		seen := len(a.recorder.since(0))
		if got := fetch(url); got != "no answer" {
			t.Fatalf("got %q", got)
		}
		var records []protocol.Record
		for start := time.Now(); len(records) == 0 && time.Since(start) < 5*time.Second; time.Sleep(time.Millisecond) {
			records = a.recorder.since(seen)
		}
		if len(records) != 1 {
			t.Fatalf("got %d records", len(records))
		}
		// The client gives up after 300 ms, some of which pass before the request arrives.
		if waited := records[0].HTTP.WaitedMilliseconds; waited < least+100 || waited > least+3000 {
			t.Errorf("recorded %d ms, want 300 more than %d", waited, least)
		}
	}
}
