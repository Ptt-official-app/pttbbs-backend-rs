package agent

import (
	"net"
	"net/http"
	"net/http/httptest"
	"net/smtp"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
	"google.golang.org/protobuf/encoding/protowire"
)

func TestAMailIsKeptAsItWasSent(t *testing.T) {
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	a := &agent{}
	received := make(chan error, 1)
	go func() {
		connection, err := listener.Accept()
		if err == nil {
			err = a.receiveMail(connection)
			connection.Close()
		}
		received <- err
	}()
	if err := smtp.SendMail(listener.Addr().String(), nil, "from@example.test", []string{"to@example.test"}, []byte("Subject: x\n\n.dot\nend")); err != nil {
		t.Fatal(err)
	}
	if err := <-received; err != nil {
		t.Fatal(err)
	}
	mail := a.recorder.since(0)[0].Mail
	if mail.From != "FROM:<from@example.test> BODY=8BITMIME SMTPUTF8" || len(mail.To) != 1 || string(mail.Data) != "Subject: x\r\n\r\n.dot\r\nend\r\n" {
		t.Errorf("got %+v with the data %q", mail, mail.Data)
	}
}

func TestARequestIsRecordedAndPassedOn(t *testing.T) {
	a := &agent{}
	a.tampers.add(&protocol.Tamper{Kind: protocol.TamperUpstream, Old: "one", New: "two"})
	passed := ""
	server := a.recording("lemmy", http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		content := make([]byte, r.ContentLength)
		_, _ = r.Body.Read(content)
		passed = string(content)
		w.WriteHeader(http.StatusTeapot)
	}))
	server.ServeHTTP(httptest.NewRecorder(), httptest.NewRequest("POST", "/a%20b?c=d", strings.NewReader("one")))
	record := a.recorder.since(0)[0].HTTP
	if passed != "two" || string(record.Body) != "two" || record.Path != "/a%20b?c=d" || record.Status != http.StatusTeapot {
		t.Errorf("passed %q on and recorded %+v", passed, record)
	}
}

func TestATamperIsUsedOnceAndOnlyWhereItApplies(t *testing.T) {
	a := &agent{}
	a.tampers.add(&protocol.Tamper{Kind: protocol.TamperStatus, Old: "200", New: "201"})
	a.tampers.add(&protocol.Tamper{Kind: protocol.TamperHeader, Target: "X-A", Old: "1", New: "2"})
	for i, want := range []struct {
		before, after int
		header        string
	}{{404, 404, "2"}, {200, 201, "1"}, {200, 200, "1"}} {
		response := &protocol.Response{Status: want.before, Header: http.Header{"X-A": {"1"}}}
		a.tampers.response(response)
		if response.Status != want.after || response.Header.Get("X-A") != want.header {
			t.Errorf("response %d became %+v", i, response)
		}
	}
}

func TestTheMessagesOfTheDaemonsAreDecoded(t *testing.T) {
	message := protowire.AppendString(protowire.AppendTag(nil, 1, protowire.BytesType), "WhoAmI")
	const list, content = "/pttbbs.man.ManService/List", "/pttbbs.api.BoardService/Content"
	unknown := protowire.AppendVarint(protowire.AppendTag(nil, 99, protowire.VarintType), 1)
	// The board of a request for an article is a message of its own.
	nested := protowire.AppendBytes(protowire.AppendTag(nil, 1, protowire.BytesType), unknown)
	for name, test := range map[string]struct {
		method    string
		message   []byte
		text      string
		unknown   string
		undecoded bool
	}{
		"known":           {list, message, `{"board_name":"WhoAmI"}`, "", false},
		"unknown field":   {list, append(message[:len(message):len(message)], unknown...), `{"board_name":"WhoAmI"}`, "=980601", false},
		"nested field":    {content, nested, `{"board_ref":{}}`, ".board_ref=980601", false},
		"unknown method":  {"/pttbbs.man.ManService/Nothing", message, "", "", true},
		"service":         {"/pttbbs.man.ManService", message, "", "", true},
		"another message": {list, []byte{0x0a, 9}, "", "", true},
	} {
		record := &protocol.GRPCRecord{Method: test.method}
		decode(record, test.message)
		if string(record.Message) != test.text || strings.Join(record.Unknown, " ") != test.unknown || (record.Undecoded != nil) != test.undecoded {
			t.Errorf("%s: got %s, %q and %x", name, record.Message, record.Unknown, record.Undecoded)
		}
	}
}

func TestATamperedUpstreamHeaderIsOnlyRecorded(t *testing.T) {
	a := &agent{}
	a.tampers.add(&protocol.Tamper{Kind: protocol.TamperUpstreamHeader, Target: "Authorization", Old: "Bearer", New: "bearer"})
	passed := ""
	server := a.recording("lemmy", http.HandlerFunc(func(_ http.ResponseWriter, r *http.Request) { passed = r.Header.Get("Authorization") }))
	request := httptest.NewRequest("GET", "/", nil)
	request.Header.Set("Authorization", "Bearer x")
	server.ServeHTTP(httptest.NewRecorder(), request)
	if recorded := a.recorder.since(0)[0].HTTP.Header.Get("Authorization"); recorded != "bearer x" || passed != "Bearer x" {
		t.Errorf("recorded %q and passed %q on", recorded, passed)
	}
}

func TestARequestHasAHostUnlessItIsLeftOut(t *testing.T) {
	for name, test := range map[string]struct {
		header http.Header
		want   bool
	}{"default": {nil, true}, "left out": {http.Header{"Host": nil}, false}} {
		got := string(wire(&protocol.Request{Method: "GET", Header: test.header}, "backend:3457", "/"))
		if strings.Contains(got, "Host: backend:3457\r\n") != test.want {
			t.Errorf("%s: %q", name, got)
		}
	}
}
