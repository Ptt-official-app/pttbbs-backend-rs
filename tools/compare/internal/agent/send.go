package agent

import (
	"bufio"
	"bytes"
	"cmp"
	"fmt"
	"io"
	"maps"
	"net"
	"net/http"
	"slices"
	"strings"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// patience is longer than the backend waits for any other server.
const patience = 60 * time.Second

// send writes the request itself, because net/http refuses to send a target that is not a URL.
func send(request *protocol.Request) (*protocol.Response, error) {
	rest, ok := strings.CutPrefix(request.URL, "http://")
	slash := strings.IndexByte(rest, '/')
	if !ok || slash < 0 {
		return nil, fmt.Errorf("%q has no host or no path", request.URL)
	}
	address, target := rest[:slash], rest[slash:]
	dialed := cmp.Or(request.Address, address)
	if !strings.Contains(dialed, ":") {
		dialed += ":80"
	}
	connection, err := net.DialTimeout("tcp", dialed, patience)
	if err != nil {
		return nil, err
	}
	defer connection.Close()
	if err := connection.SetDeadline(time.Now().Add(patience)); err != nil {
		return nil, err
	}
	if _, err := connection.Write(wire(request, address, target)); err != nil {
		return nil, err
	}
	answer, err := http.ReadResponse(bufio.NewReader(connection), &http.Request{Method: request.Method})
	if err != nil {
		return nil, err
	}
	defer answer.Body.Close()
	content, err := io.ReadAll(answer.Body)
	if err != nil {
		return nil, err
	}
	// net/http takes these out of the header.
	if len(answer.TransferEncoding) > 0 {
		answer.Header["Transfer-Encoding"] = answer.TransferEncoding
	}
	return &protocol.Response{Status: answer.StatusCode, Header: answer.Header, Body: content}, nil
}

func wire(request *protocol.Request, address, target string) []byte {
	header := request.Header.Clone()
	if header == nil {
		header = http.Header{}
	}
	if _, ok := header["Host"]; !ok {
		header["Host"] = []string{address}
	}
	header["Connection"] = []string{"close"}
	if request.Body != nil || request.Method != http.MethodGet && request.Method != http.MethodHead && request.Method != http.MethodOptions {
		header["Content-Length"] = []string{fmt.Sprint(len(request.Body))}
	}
	var out bytes.Buffer
	fmt.Fprintf(&out, "%s %s HTTP/1.1\r\n", request.Method, target)
	for _, name := range slices.Sorted(maps.Keys(header)) {
		for _, value := range header[name] {
			fmt.Fprintf(&out, "%s: %s\r\n", name, value)
		}
	}
	out.WriteString("\r\n")
	out.Write(request.Body)
	return out.Bytes()
}
