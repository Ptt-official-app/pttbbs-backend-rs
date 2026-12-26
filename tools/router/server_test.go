package main

import (
	"bufio"
	"context"
	"io"
	"math"
	"net"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

const (
	// rustReadTimeout takes the place of the timeout of 180 seconds. All times of a session are
	// multiples of it.
	rustReadTimeout = 800 * time.Millisecond
	// rustHorizon is when a session ends that nobody has closed.
	rustHorizon = 3.5
)

// rustAction is done by the client at a time. Only one of the others is set.
type rustAction struct {
	At    float64 `json:"at"`
	Sends string  `json:"sends,omitempty"`
	// Ends closes the sending side.
	Ends bool `json:"ends,omitempty"`
	// Stops shuts the server down.
	Stops bool `json:"stops,omitempty"`
}

type rustArrival struct {
	At     float64 `json:"at"`
	Answer int     `json:"answer"`
	// Closes tells whether it has the header "Connection: close".
	Closes bool `json:"closes"`
}

// rustSession is one connection to a server of its own.
type rustSession struct {
	Name     string        `json:"name"`
	Actions  []*rustAction `json:"actions"`
	Arrivals []rustArrival `json:"arrivals"`
	// ClosedAt is when the server has closed the connection. It is 0 if it is still open in the end.
	ClosedAt float64 `json:"closed_at"`
	// StoppedAt is when the server has finished to shut down.
	StoppedAt float64 `json:"stopped_at"`
	Log       string  `json:"log"`
}

// rustUnits rounds to the quarter, which is much longer than what an answer takes.
func rustUnits(since time.Duration) float64 {
	return math.Round(float64(since)/float64(rustReadTimeout)*4) / 4
}

func rustSessions() (sessions []*rustSession) {
	add := func(name string, actions ...*rustAction) {
		actions = append([]*rustAction{}, actions...)
		sessions = append(sessions, &rustSession{Name: name, Actions: actions, Arrivals: []rustArrival{}})
	}
	sends := func(at float64, text ...string) *rustAction { return &rustAction{At: at, Sends: strings.Join(text, "")} }
	ends := func(at float64) *rustAction { return &rustAction{At: at, Ends: true} }
	stops := func(at float64) *rustAction { return &rustAction{At: at, Stops: true} }
	head := func(line string, headers ...string) string {
		return line + "\r\nHost: " + rustHost + "\r\n" + strings.Join(append(headers, ""), "\r\n") + "\r\n"
	}
	get := head("GET /static/nothing HTTP/1.1")
	// The handlers wait for so many hundredths of the timeout.
	wait := func(hundredths string) string { return head("GET /test/wait/" + hundredths + " HTTP/1.1") }
	read := func(hundredths string, headers ...string) string {
		return head("POST /test/read/"+hundredths+" HTTP/1.1", headers...)
	}

	add("nothing is sent")
	add("head that is not complete", sends(0, "GET /static/nothing HTTP/1.1\r\n"), sends(0.5, "Host: x\r\n"))
	add("idle after an answer", sends(0, get))
	add("idle after a late request", sends(0.5, get))
	add("three bytes of the next request", sends(0, get), sends(0.5, "GET"))
	add("four bytes of the next request", sends(0, get), sends(0.5, "GET "))
	add("four bytes in two parts", sends(0, get), sends(0.25, "GET"), sends(0.5, " "))
	add("next head that never ends", sends(0, get), sends(0.5, "GET / HTTP/1.1\r\n"), sends(1, "Host: x\r\n"), sends(1.25, "X: 1\r\n"))
	add("late end of the next head", sends(0, get), sends(0.5, get[:20]), sends(1.25, get[20:]))
	add("body that is not complete", sends(0.25, read("0", "Content-Length: 5"), "ab"))
	add("chunks that are not complete", sends(0.25, read("0", "Transfer-Encoding: chunked"), "2\r\nab\r\n"))
	add("body that nobody reads", sends(0.25, head("POST /no/such HTTP/1.1", "Content-Length: 5"), "ab"))
	add("login without its body", sends(0.25, head("POST /api/account/login HTTP/1.1", "Content-Type: application/json", "Content-Length: 5")))
	add("late body of the next request", sends(0, get), sends(0.5, read("0", "Content-Length: 5")), sends(1.25, "hello"))
	add("slow handler", sends(0, wait("150")), sends(2, get))
	add("slow handler with a body", sends(0, read("150", "Content-Length: 5"), "hello"), sends(2, get))
	add("slow handler and the next request", sends(0, wait("150"), get))
	add("slow handler and the next request later", sends(0, wait("150")), sends(1.25, get))

	add("sending side ends at once", ends(0))
	add("sending side ends in the head", sends(0, "GET /static/nothing HTTP/1.1\r\n"), ends(0.25))
	add("sending side ends", sends(0, get), ends(0))
	add("sending side ends while idle", sends(0, get), ends(0.5))
	add("sending side ends during a request", sends(0, wait("50")), ends(0.25))
	add("sending side ends before a request is handled", sends(0, wait("50")), ends(0))
	add("sending side ends for longer than the timeout", sends(0, wait("150")), ends(0.25))
	add("sending side ends after a body", sends(0, read("50", "Content-Length: 5"), "hello"), ends(0))
	add("sending side ends after chunks", sends(0, read("50", "Transfer-Encoding: chunked"), "5\r\nhello\r\n0\r\n\r\n"), ends(0))
	add("sending side ends after a body that nobody reads", sends(0, head("POST /no/such HTTP/1.1", "Content-Length: 5"), "hello"), ends(0))
	add("sending side ends in a body", sends(0, read("0", "Content-Length: 5"), "ab"), ends(0.25))
	add("sending side ends in a body before it is read", sends(0, read("50", "Content-Length: 5"), "ab"), ends(0))
	add("sending side ends in chunks", sends(0, read("0", "Transfer-Encoding: chunked"), "2\r\nab\r\n"), ends(0.25))
	add("sending side ends in a body that nobody reads", sends(0, head("POST /no/such HTTP/1.1", "Content-Length: 5"), "ab"), ends(0.25))
	add("sending side ends in the body of a login", sends(0, head("POST /api/account/login HTTP/1.1", "Content-Type: application/json", "Content-Length: 5"), "{}"), ends(0.25))
	add("sending side ends after two requests", sends(0, wait("25"), wait("50")), ends(0))
	add("sending side ends after a client that closes", sends(0, head("GET /test/wait/25 HTTP/1.1", "Connection: close")), ends(0))
	add("sending side ends after HTTP/1.0", sends(0, head("GET /test/wait/25 HTTP/1.0")), ends(0))
	add("sending side ends before a large answer", sends(0, head("GET /test/large HTTP/1.1")), ends(0))

	const preface = "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
	add("preface", sends(0, preface))
	add("preface and settings", sends(0, preface, "\x00\x00\x00\x04\x00\x00\x00\x00\x00"))
	add("preface in parts", sends(0, "PRI * HTTP/"), sends(0.25, "2"), sends(0.5, ".0\r"), sends(0.75, "\n\r\nSM\r\n\r\n"))
	add("first line of the preface", sends(0, "PRI * HTTP/2.0\r\n"))
	add("preface without its end", sends(0, "PRI * HTTP/2.0\r\n\r\n"))
	add("preface with headers", sends(0, head("PRI * HTTP/2.0", "Connection: x")))
	add("preface of another version", sends(0, "PRI * HTTP/2.1\r\n\r\nSM\r\n\r\n"))
	add("preface with another target", sends(0, "PRI / HTTP/2.0\r\n\r\nSM\r\n\r\n"))
	add("HTTP/2.0 with another method", sends(0, "GET / HTTP/2.0\r\n\r\n"))
	add("method PRI", sends(0, head("PRI * HTTP/1.1")))
	add("method PRI without a host", sends(0, "PRI * HTTP/1.1\r\n\r\n"))

	add("stop without a request", stops(0.25))
	add("stop in the head", sends(0, get[:20]), stops(0.25), sends(0.5, get[20:]))
	add("stop while idle", sends(0, get), stops(0.25))
	add("stop in the next head", sends(0, get, get[:20]), stops(0.25), sends(0.5, get[20:]))
	add("stop during a request", sends(0, wait("50")), stops(0.25))
	add("stop in a body", sends(0, read("0", "Content-Length: 5"), "ab"), stops(0.25), sends(0.5, "cde"))
	add("stop before the next request", sends(0, wait("50"), get), stops(0.25))
	add("stop during HTTP/1.0 that goes on", sends(0, head("GET /test/wait/50 HTTP/1.0", "Connection: keep-alive")), stops(0.25))
	return sessions
}

// rustTestRoutes adds handlers that take long, read a body and have a large answer.
func rustTestRoutes(router *gin.Engine) {
	wait := func(c *gin.Context) {
		hundredths, _ := strconv.Atoi(c.Param("hundredths"))
		time.Sleep(time.Duration(hundredths) * rustReadTimeout / 100)
	}
	router.GET("/test/wait/:hundredths", func(c *gin.Context) {
		wait(c)
		c.String(200, "waited")
	})
	router.POST("/test/read/:hundredths", func(c *gin.Context) {
		wait(c)
		body, err := io.ReadAll(c.Request.Body)
		if err != nil {
			c.String(400, "broken after "+string(body))
			return
		}
		c.String(200, "read "+string(body))
	})
	router.GET("/test/large", func(c *gin.Context) {
		c.String(200, strings.Repeat("0123456789abcdef", 1<<20))
	})
}

// TestRustServer writes when a server with the settings of main answers and closes connections.
func TestRustServer(t *testing.T) {
	rustSetup(t)
	originWriter := gin.DefaultWriter
	defer func() { gin.DefaultWriter = originWriter }()

	sessions := rustSessions()
	answers := rustAnswers{}
	var mutex sync.Mutex
	var group sync.WaitGroup
	for _, session := range sessions {
		output := &rustBuffer{}
		gin.DefaultWriter = output
		router, err := initGin()
		require.NoError(t, err)
		rustTestRoutes(router)
		listener, err := net.Listen("tcp", "127.0.0.1:0")
		require.NoError(t, err)
		server := &http.Server{Handler: router, ReadHeaderTimeout: rustReadTimeout, ReadTimeout: rustReadTimeout}
		go func() { _ = server.Serve(listener) }()
		group.Add(1)
		go func() {
			defer group.Done()
			defer server.Close()
			rustRunSession(t, server, listener.Addr().String(), session, func(answer *rustAnswer) int {
				mutex.Lock()
				defer mutex.Unlock()
				return answers.index(answer)
			})
			for _, line := range strings.SplitAfter(output.take(), "\n") {
				session.Log += rustLogTime.ReplaceAllString(line, "$1 |")
			}
		}()
	}
	group.Wait()
	rustWrite(t, "server.json", map[string]any{"answers": answers, "sessions": sessions})
}

func rustRunSession(t *testing.T, server *http.Server, address string, session *rustSession, index func(*rustAnswer) int) {
	connection, err := net.Dial("tcp", address)
	require.NoError(t, err)
	defer connection.Close()
	begin := time.Now()
	var group sync.WaitGroup
	group.Add(1)
	go func() {
		defer group.Done()
		for _, action := range session.Actions {
			time.Sleep(time.Until(begin.Add(time.Duration(action.At * float64(rustReadTimeout)))))
			switch {
			case action.Ends:
				_ = connection.(*net.TCPConn).CloseWrite()
			case action.Stops:
				group.Add(1)
				go func() {
					defer group.Done()
					ctx, cancel := context.WithDeadline(context.Background(), begin.Add(time.Duration(rustHorizon*float64(rustReadTimeout))))
					defer cancel()
					_ = server.Shutdown(ctx)
					session.StoppedAt = rustUnits(time.Since(begin))
				}()
			default:
				// The server may have closed the connection.
				_, _ = connection.Write([]byte(action.Sends))
			}
		}
	}()

	_ = connection.SetReadDeadline(begin.Add(time.Duration(rustHorizon * float64(rustReadTimeout))))
	reader := bufio.NewReader(connection)
	for {
		if _, err := reader.Peek(1); err != nil {
			if timeout, ok := err.(net.Error); !ok || !timeout.Timeout() {
				session.ClosedAt = max(rustUnits(time.Since(begin)), 0.01)
			}
			break
		}
		at := rustUnits(time.Since(begin))
		response, err := http.ReadResponse(reader, nil)
		require.NoError(t, err, session.Name)
		answer := index(rustReadAnswer(t, response))
		session.Arrivals = append(session.Arrivals, rustArrival{at, answer, response.Close})
	}
	group.Wait()
}
