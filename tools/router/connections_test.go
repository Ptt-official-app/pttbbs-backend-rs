package main

import (
	"bufio"
	"net"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

// rustQuiet is how long nothing may arrive before the next step.
const rustQuiet = 200 * time.Millisecond

type rustText struct {
	Text  string `json:"text"`
	Times int    `json:"times"`
}

// rustStep is a part of what a client sends over one connection.
type rustStep struct {
	Sends []rustText `json:"sends"`

	// Answers are those that arrive before the next step.
	Answers []int `json:"answers"`
	// Closes tells which of them have the header "Connection: close".
	Closes []bool `json:"closes"`
	Log    string `json:"log"`
}

type rustConversation struct {
	Name  string      `json:"name"`
	Steps []*rustStep `json:"steps"`
}

func rustSends(texts ...string) *rustStep {
	step := &rustStep{Answers: []int{}, Closes: []bool{}}
	for _, text := range texts {
		step.Sends = append(step.Sends, rustText{text, 1})
	}
	return step
}

func (step *rustStep) times(times int) *rustStep {
	step.Sends[len(step.Sends)-1].Times = times
	return step
}

func (step *rustStep) then(text string) *rustStep {
	step.Sends = append(step.Sends, rustText{text, 1})
	return step
}

// rustConversations have bodies that no handler reads, and that are late.
func rustConversations() (conversations []*rustConversation) {
	add := func(name string, steps ...*rustStep) {
		conversations = append(conversations, &rustConversation{Name: name, Steps: steps})
	}
	head := func(line string, headers ...string) string {
		return line + "\r\nHost: " + rustHost + "\r\n" + strings.Join(append(headers, ""), "\r\n") + "\r\n"
	}
	next := func() *rustStep { return rustSends(head("GET /static/nothing?next HTTP/1.1")) }

	for _, each := range []struct{ name, line, header string }{
		{"no route", "POST /no/such HTTP/1.1", "X: 1"},
		{"GET", "GET /no/such HTTP/1.1", "X: 1"},
		{"logout", "POST /api/account/logout HTTP/1.1", "X: 1"},
		{"refused origin", "POST /api/account/login HTTP/1.1", "Origin: http://evil.example"},
		{"preflight", "OPTIONS /api/account/login HTTP/1.1", "Origin: http://a.example"},
		{"OPTIONS", "OPTIONS /api/account/login HTTP/1.1", "X: 1"},
		{"redirect", "POST /api/account/login/ HTTP/1.1", "X: 1"},
		{"zk without a user", "POST /challenge HTTP/1.1", "X: 1"},
		{"file", "GET /robots.txt HTTP/1.1", "X: 1"},
	} {
		add(each.name+", late body", rustSends(head(each.line, each.header, "Content-Length: 2")), rustSends("{}"), next())
		add(each.name+", late chunks", rustSends(head(each.line, each.header, "Transfer-Encoding: chunked")), rustSends("2\r\n{}\r\n"), rustSends("0\r\n\r\n"), next())
	}
	login := func(headers ...string) string {
		return head("POST /api/account/login HTTP/1.1", append(headers, "Content-Type: application/json")...)
	}
	add("body that is read", rustSends(login("Content-Length: 2")), rustSends("{}"), next())
	noRoute := func(headers ...string) string { return head("POST /no/such HTTP/1.1", headers...) }

	add("body in two parts", rustSends(noRoute("Content-Length: 5"), "ab"), rustSends("cde"), next())
	add("next request in the same packet", rustSends(noRoute("Content-Length: 5"), "hello", head("GET /static/nothing?next HTTP/1.1")))
	add("trailers", rustSends(noRoute("Transfer-Encoding: chunked"), "1\r\na\r\n"), rustSends("0\r\nX: 1\r\n\r\n"), next())
	add("no body", rustSends(noRoute("Content-Length: 0")), next())

	const limit = 256 << 10
	add("largest body", rustSends(noRoute("Content-Length: 262143"), "x").times(limit-1), next())
	add("large body that is not sent", rustSends(noRoute("Content-Length: 262144")))
	add("larger body that is not sent", rustSends(noRoute("Content-Length: 18000000000")))
	add("large body", rustSends(noRoute("Content-Length: 262144"), "x").times(limit))
	add("rest of a large body", rustSends(noRoute("Content-Length: 262144"), "x"))
	add("largest chunks", rustSends(noRoute("Transfer-Encoding: chunked"), "40000\r\n", "x").times(limit).then("\r\n0\r\n\r\n"), next())
	add("largest late chunks", rustSends(noRoute("Transfer-Encoding: chunked"), "3ffff\r\n", "x").times(limit-1).then("\r\n"), rustSends("1\r\nx\r\n"), rustSends("0\r\n\r\n"), next())
	add("too large chunks", rustSends(noRoute("Transfer-Encoding: chunked"), "40000\r\n", "x").times(limit).then("\r\n"), rustSends("1\r\nx\r\n"))
	add("malformed chunks", rustSends(noRoute("Transfer-Encoding: chunked")), rustSends("zz\r\n"))

	add("closing client", rustSends(noRoute("Content-Length: 5", "Connection: close")))
	add("closing client in a list", rustSends(noRoute("Content-Length: 5", "Connection: x, Close")))
	add("HTTP/1.0", rustSends(head("POST /no/such HTTP/1.0", "Content-Length: 5")))
	add("HTTP/1.0 that goes on", rustSends(head("POST /no/such HTTP/1.0", "Content-Length: 5", "Connection: keep-alive")), rustSends("hello"), next())

	add("expected body", rustSends(noRoute("Content-Length: 5", "Expect: 100-continue")))
	add("expected chunks", rustSends(noRoute("Transfer-Encoding: chunked", "Expect: 100-Continue")))
	add("expected body that is there", rustSends(noRoute("Content-Length: 5", "Expect: 100-continue"), "hello"))
	add("expected body that is empty", rustSends(noRoute("Content-Length: 0", "Expect: 100-continue")), next())
	add("expected body that is read", rustSends(login("Content-Length: 2", "Expect: 100-continue")), rustSends("{}"), next())
	add("expected chunks that are read", rustSends(login("Transfer-Encoding: chunked", "Expect: 100-continue")), rustSends("2\r\n{}\r\n0\r\n\r\n"), next())

	all := func(headers ...string) string { return head("OPTIONS * HTTP/1.1", headers...) }
	add("OPTIONS *", rustSends(all("Content-Length: 5")), rustSends("hello"), next())
	add("largest body of OPTIONS *", rustSends(all("Content-Length: 4096"), "x").times(4095), rustSends("x"), next())
	add("large body of OPTIONS *", rustSends(all("Content-Length: 4097"), "x").times(4096), rustSends("x"))
	add("late large body of OPTIONS *", rustSends(all("Content-Length: 300000")), rustSends("x").times(5000))
	add("expected body of OPTIONS *", rustSends(all("Content-Length: 5", "Expect: 100-continue")), rustSends("hello"), next())
	return conversations
}

// TestRustConnections writes what the router answers while a request is not complete.
func TestRustConnections(t *testing.T) {
	rustSetup(t)
	output := &rustBuffer{}
	originWriter := gin.DefaultWriter
	gin.DefaultWriter = output
	defer func() { gin.DefaultWriter = originWriter }()

	answers := rustAnswers{}
	conversations := rustConversations()
	rustEachMode(t, func(mode string, router *gin.Engine) {
		if mode != rustCore {
			return
		}
		server := httptest.NewServer(router)
		defer server.Close()
		for _, each := range conversations {
			output.take()
			rustTalk(t, strings.TrimPrefix(server.URL, "http://"), each, &answers, output)
		}
	})
	rustWrite(t, "connections.json", map[string]any{"answers": answers, "conversations": conversations})
}

func rustTalk(t *testing.T, address string, conversation *rustConversation, answers *rustAnswers, output *rustBuffer) {
	connection, err := net.Dial("tcp", address)
	require.NoError(t, err)
	defer connection.Close()
	reader := bufio.NewReader(connection)
	for _, step := range conversation.Steps {
		for _, each := range step.Sends {
			_, err := connection.Write([]byte(strings.Repeat(each.Text, each.Times)))
			require.NoError(t, err, conversation.Name)
		}
		for {
			require.NoError(t, connection.SetReadDeadline(time.Now().Add(rustQuiet)))
			if _, err := reader.Peek(1); err != nil {
				break
			}
			require.NoError(t, connection.SetReadDeadline(time.Now().Add(10*time.Second)))
			response, err := http.ReadResponse(reader, nil)
			require.NoError(t, err, conversation.Name)
			step.Answers = append(step.Answers, answers.index(rustReadAnswer(t, response)))
			step.Closes = append(step.Closes, response.Close)
		}
		for _, line := range strings.SplitAfter(output.take(), "\n") {
			step.Log += rustLogTime.ReplaceAllString(line, "$1 |")
		}
	}
}
