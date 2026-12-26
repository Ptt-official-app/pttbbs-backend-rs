package agent

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

const (
	upstreamHost = "bbs"
	// webPages is the copy of the web pages that the backend reads the popular boards from.
	webPages = "/fixtures/web"
)

func (a *agent) serve() error {
	upstream, err := url.Parse("http://" + upstreamHost + ":3456")
	if err != nil {
		return err
	}
	toUpstream := &httputil.ReverseProxy{Rewrite: func(request *httputil.ProxyRequest) {
		request.SetURL(upstream)
		request.Out.Host = request.In.Host
		// The proxy drops it, and go-pttbbs reads the address of the client from it.
		if values := request.In.Header["X-Forwarded-For"]; values != nil {
			request.Out.Header["X-Forwarded-For"] = values
		}
	}}
	community := &lemmy{ids: map[string]int{}}
	for address, served := range map[string]struct {
		name    string
		handler http.Handler
	}{
		":3456": {"go-pttbbs", toUpstream},
		":80":   {"web", http.HandlerFunc(webPage)},
		":8536": {"lemmy", http.HandlerFunc(community.serve)},
		":8537": {"pttbbs-lemmy", http.HandlerFunc(community.token)},
		":3458": {"zk", http.HandlerFunc(verifier)},
	} {
		if err := a.serveAs(served.name, httpServer(address, a.recording(served.name, served.handler))); err != nil {
			return err
		}
	}
	if err := a.serveAs("mail", a.mailServer(":25")); err != nil {
		return err
	}
	if err := a.serveGRPC("boardd", ":5150"); err != nil {
		return err
	}
	return a.serveGRPC("mand", ":5151")
}

func httpServer(address string, handler http.Handler) *server {
	var running *http.Server
	return &server{
		start: func() error {
			listener, err := net.Listen("tcp", address)
			if err != nil {
				return err
			}
			current := &http.Server{Handler: handler}
			running = current
			go func() {
				if err := current.Serve(listener); !errors.Is(err, http.ErrServerClosed) {
					logged(address, err)
				}
			}()
			return nil
		},
		stop: func() { logged(address, running.Close()) },
	}
}

type statusWriter struct {
	http.ResponseWriter
	status int
}

func (w *statusWriter) WriteHeader(status int) {
	w.status = status
	w.ResponseWriter.WriteHeader(status)
}

func (w *statusWriter) Unwrap() http.ResponseWriter { return w.ResponseWriter }

func (a *agent) recording(name string, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		logged("body of a request to "+name, err)
		body = a.tampers.text(protocol.TamperUpstream, body)
		record := &protocol.HTTPRecord{
			Server: name,
			Method: r.Method,
			Path:   r.RequestURI,
			Host:   r.Host,
			Header: r.Header.Clone(),
			Body:   body,
		}
		a.tampers.header(protocol.TamperUpstreamHeader, record.Header)
		if len(r.TransferEncoding) > 0 {
			record.Header["Transfer-Encoding"] = r.TransferEncoding
		}
		r.Body = io.NopCloser(bytes.NewReader(body))
		r.ContentLength = int64(len(body))
		writer := &statusWriter{ResponseWriter: w, status: http.StatusOK}
		job := protocol.Record{HTTP: record}.FromJob()
		failure := a.failures.find(name, r.Method, r.RequestURI, job)
		start := time.Now()
		if failure == nil {
			next.ServeHTTP(writer, r)
		} else {
			failHTTP(writer, r, failure)
		}
		record.Status = writer.status
		if failure != nil && (failure.Kind == protocol.FailClose || failure.Kind == protocol.FailHang) {
			record.Status = 0
		}
		if failure != nil && failure.Kind == protocol.FailHang {
			record.WaitedMilliseconds = (time.Since(start) + a.tampers.wait()).Milliseconds()
		}
		a.recorder.add(protocol.Record{HTTP: record})
		if failure != nil && endsConnection(failure) {
			panic(http.ErrAbortHandler)
		}
	})
}

// webPage serves the saved pages the way the site does, without the redirects and the listings of
// http.FileServer.
func webPage(w http.ResponseWriter, r *http.Request) {
	filename := filepath.Join(webPages, filepath.FromSlash(filepath.Clean("/"+r.URL.Path)))
	if info, err := os.Stat(filename); err == nil && info.IsDir() {
		filename = filepath.Join(filename, "index.html")
	}
	page, err := os.ReadFile(filename)
	if err != nil {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.WriteHeader(http.StatusNotFound)
		_, _ = w.Write([]byte("<!DOCTYPE html><html><head><title>404</title></head><body>404 - Not Found.</body></html>"))
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write(page)
}

// lemmy answers like a Lemmy 1.0 server, as far as the backend uses it.
type lemmy struct {
	mu  sync.Mutex
	ids map[string]int
}

const (
	adminToken = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIyIiwiaXNzIjoibGVtbXkiLCJpYXQiOjE3NjcyMjU2MDB9.kq0iKc5mJr0vZ7yT7u2m7xkQkz1Wb0kq3oZ0b7e8N9w"
	userToken  = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIzIiwiaXNzIjoibGVtbXkiLCJpYXQiOjE3NjcyMjU2MDB9.Yb5r3cJ2b0XkqU1sQ1m8n6f3p9t4w7z0a2c5e8g1i4k"
	published  = "2026-01-01T00:00:00.000000Z"
)

func (l *lemmy) serve(w http.ResponseWriter, r *http.Request) {
	switch r.Method + " " + r.URL.Path {
	case "POST /api/v4/account/auth/login":
		answerJSON(w, http.StatusOK, loginAnswer(adminToken))
	case "POST /api/v4/community":
		if r.Header.Get("Authorization") != "Bearer "+adminToken {
			answerJSON(w, http.StatusUnauthorized, map[string]string{"error": "not_logged_in"})
			return
		}
		var community struct {
			Name  string `json:"name"`
			Title string `json:"title"`
			NSFW  bool   `json:"nsfw"`
		}
		if err := json.NewDecoder(r.Body).Decode(&community); err != nil {
			answerJSON(w, http.StatusBadRequest, map[string]string{"error": "unknown", "message": err.Error()})
			return
		}
		l.mu.Lock()
		defer l.mu.Unlock()
		if l.ids[community.Name] != 0 {
			answerJSON(w, http.StatusBadRequest, map[string]string{"error": "already_exists"})
			return
		}
		l.ids[community.Name] = len(l.ids) + 2
		answerJSON(w, http.StatusOK, communityAnswer(l.ids[community.Name], community.Name, community.Title, community.NSFW))
	default:
		answerJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
	}
}

func (l *lemmy) token(w http.ResponseWriter, r *http.Request) {
	if r.Method+" "+r.URL.Path != "POST /api/v4/pttbbs-lemmy/token" {
		answerJSON(w, http.StatusNotFound, map[string]string{"error": "not_found"})
		return
	}
	answerJSON(w, http.StatusOK, loginAnswer(userToken))
}

func loginAnswer(token string) any {
	return map[string]any{"jwt": token, "registration_created": false, "verify_email_sent": false}
}

func communityAnswer(id int, name, title string, nsfw bool) any {
	return map[string]any{
		"community_view": map[string]any{
			"community": map[string]any{
				"id": id, "name": name, "title": title, "nsfw": nsfw,
				"removed": false, "deleted": false, "local": true, "local_removed": false,
				"published_at":               published,
				"last_refreshed_at":          published,
				"ap_id":                      "http://lemmy:8536/c/" + name,
				"posting_restricted_to_mods": false,
				"instance_id":                1,
				"visibility":                 "public",
				"subscribers":                1, "subscribers_local": 1,
				"posts": 0, "comments": 0,
				"users_active_day": 0, "users_active_week": 0, "users_active_month": 0, "users_active_half_year": 0,
				"report_count": 0, "unresolved_report_count": 0,
				"post_upvotes": "all", "post_downvotes": "all", "comment_upvotes": "all", "comment_downvotes": "all",
			},
			"community_actions": map[string]any{
				"followed_at": published, "follow_state": "accepted", "became_moderator_at": published,
			},
			"can_mod": true,
			"tags":    []any{},
		},
		"discussion_languages": []int{},
	}
}

const challenge = "0x1f3a5c7e9b2d4f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8"

// verifier answers like go-zkid-verifier. The proof of a request is not checked: a body that
// names the challenge is accepted.
func verifier(w http.ResponseWriter, r *http.Request) {
	// The backend has to keep them from the client.
	w.Header().Set("Access-Control-Allow-Origin", "*")
	w.Header().Set("Set-Cookie", "verifier=1; Path=/")

	path := strings.TrimPrefix(r.URL.Path, "/api/v1/zk")
	switch {
	case r.Method == http.MethodPost && path == "/challenge":
		answerJSON(w, http.StatusOK, map[string]any{"challenge": challenge, "expires_at": "2026-01-01T00:05:00Z"})
	case r.Method == http.MethodGet && path == "/challenge/"+challenge:
		answerJSON(w, http.StatusOK, map[string]any{"challenge": challenge, "status": "pending"})
	case r.Method == http.MethodPost && path == "/link-verify":
		body, _ := io.ReadAll(r.Body)
		if !bytes.Contains(body, []byte(challenge)) {
			answerJSON(w, http.StatusBadRequest, map[string]any{"verified": false, "reason": "unknown challenge"})
			return
		}
		answerJSON(w, http.StatusOK, map[string]any{
			"verified":    true,
			"nullifier":   "0x2b6f",
			"id_verified": true,
			"persisted":   true,
			"challenge":   map[string]any{"match": true, "expected": challenge, "observed": challenge},
		})
	case r.Method == http.MethodGet && (path == "/smt-root/status" || path == "/issuer-cert/status"):
		answerJSON(w, http.StatusOK, map[string]any{"issuers": []any{map[string]any{
			"issuer": "MOICA-G3", "trust_source": "pinned", "trusted_at": "2026-01-01T00:00:00Z",
		}}})
	default:
		answerJSON(w, http.StatusNotFound, map[string]any{"error": fmt.Sprintf("no route for %s", path)})
	}
}

func answerJSON(w http.ResponseWriter, status int, value any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	logged("answer", json.NewEncoder(w).Encode(value))
}
