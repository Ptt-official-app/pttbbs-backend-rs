// Package protocol holds what the compare command on the host and the agent of a side tell each
// other: one JSON value for each command and each answer, over the standard input and output of
// the agent.
package protocol

import (
	"bytes"
	"encoding/json"
	"net/http"
	"slices"
	"strings"
)

type Command struct {
	Name    string   `json:"name"`
	Request *Request `json:"request,omitempty"`
	// Address is the host:port that CommandWait waits for.
	Address string `json:"address,omitempty"`
	// From is the number of records and mails that the host already has.
	From   int     `json:"from,omitempty"`
	Tamper *Tamper `json:"tamper,omitempty"`
	// Failures replace the ones of the last CommandFail.
	Failures []Failure `json:"failures,omitempty"`
	Changes  []Change  `json:"changes,omitempty"`
	// Check has CommandPrepare only look for what it would change.
	Check bool `json:"check,omitempty"`
}

const (
	CommandSend     = "send"
	CommandWait     = "wait"
	CommandRecords  = "records"
	CommandSnapshot = "snapshot"
	CommandTamper   = "tamper"
	CommandFail     = "fail"
	CommandPrepare  = "prepare"
)

type Answer struct {
	Error string `json:"error,omitempty"`
	// NothingToChange tells an error about what the databases lack from the others.
	NothingToChange bool      `json:"nothing_to_change,omitempty"`
	Response        *Response `json:"response,omitempty"`
	Records         []Record  `json:"records,omitempty"`
	Snapshot        *Snapshot `json:"snapshot,omitempty"`
	// Addresses are the ones of the agent, which the backend sees as those of its client.
	Addresses []string `json:"addresses,omitempty"`
}

type Request struct {
	Method string `json:"method"`
	// URL is http://, the host and the target of the request. The target is sent as it is, which
	// may be something that no URL has.
	URL string `json:"url"`
	// Address is where to send it when that is not the host of the URL.
	Address string      `json:"address,omitempty"`
	Header  http.Header `json:"header,omitempty"`
	Body    []byte      `json:"body,omitempty"`
}

type Response struct {
	Status int         `json:"status"`
	Header http.Header `json:"header"`
	Body   []byte      `json:"body"`
}

// Record is one thing that the backend sent to another server. Exactly one of the fields is set.
type Record struct {
	HTTP *HTTPRecord `json:"http,omitempty"`
	GRPC *GRPCRecord `json:"grpc,omitempty"`
	Mail *Mail       `json:"mail,omitempty"`
}

type HTTPRecord struct {
	Server string      `json:"server"`
	Method string      `json:"method"`
	Path   string      `json:"path"`
	Host   string      `json:"host"`
	Header http.Header `json:"header"`
	Body   []byte      `json:"body"`
	// Status is the one that the server answered with.
	Status int `json:"status"`
	// WaitedMilliseconds is how long the backend waited for a server that did not answer.
	WaitedMilliseconds int64 `json:"waited_milliseconds,omitempty"`
}

type GRPCRecord struct {
	Server   string              `json:"server"`
	Method   string              `json:"method"`
	Metadata map[string][]string `json:"metadata"`
	// TimeoutSeconds is 0 when the call has no deadline.
	TimeoutSeconds int             `json:"timeout_seconds"`
	Message        json.RawMessage `json:"message,omitempty"`
	// Unknown holds the fields that the definition of the message does not have, as the path of the
	// message they are in and their bytes in hexadecimal.
	Unknown []string `json:"unknown,omitempty"`
	// Undecoded is a message that is not of the type of the method, or of an unknown method.
	Undecoded []byte `json:"undecoded,omitempty"`
	Code      string `json:"code"`
}

type Mail struct {
	Hello string   `json:"hello"`
	From  string   `json:"from"`
	To    []string `json:"to"`
	Data  []byte   `json:"data"`
}

type Snapshot struct {
	Collections map[string]*Collection `json:"collections"`
	Redis       map[string]*RedisValue `json:"redis"`
}

// Collection holds canonical extended JSON, which tells the BSON types apart.
type Collection struct {
	Documents []json.RawMessage `json:"documents"`
	Indexes   []json.RawMessage `json:"indexes"`
}

// Equal compares the documents and indexes in the order in which MongoDB returned them.
func (c *Collection) Equal(other *Collection) bool {
	same := func(a, b json.RawMessage) bool { return bytes.Equal(a, b) }
	return slices.EqualFunc(c.Documents, other.Documents, same) && slices.EqualFunc(c.Indexes, other.Indexes, same)
}

type RedisValue struct {
	Type string `json:"type"`
	// Values holds one string, or the sorted members of a set.
	Values []string `json:"values"`
	// TTL is in milliseconds, and -1 for a key that does not expire.
	TTL int64 `json:"ttl"`
}

// Failure has a server in front of the backend not do its work. It is for the requests that a
// client caused, or for those of the background jobs.
type Failure struct {
	Server string `json:"server"`
	Kind   string `json:"kind"`
	// Method is that of HTTP or gRPC, or the command of SMTP. Without one it is any.
	Method string `json:"method,omitempty"`
	// Path is what the target begins with.
	Path string `json:"path,omitempty"`
	// Status is that of HTTP or SMTP, or the code of gRPC.
	Status int    `json:"status,omitempty"`
	Body   string `json:"body,omitempty"`
	Jobs   bool   `json:"jobs,omitempty"`
}

const (
	// FailAnswer sends Status and Body.
	FailAnswer = "answer"
	// FailCut ends the connection within the body.
	FailCut = "cut"
	// FailClose ends the connection instead of an answer.
	FailClose = "close"
	// FailHang does not answer until the backend gives up.
	FailHang = "hang"
	// FailRefuse has nobody listen.
	FailRefuse = "refuse"
)

// Matches reports whether the failure is for a request.
func (f Failure) Matches(server, method, path string, job bool) bool {
	return f.Server == server && f.Jobs == job && (f.Method == "" || f.Method == method) && strings.HasPrefix(path, f.Path)
}

// Change is one in the databases of both sides, for what only time or another program causes.
type Change struct {
	// Collection has one document that is like Filter. It gets the fields in Set, or it goes with
	// Delete. Insert is a new document. All three are extended JSON.
	Collection string          `json:"collection,omitempty"`
	Filter     json.RawMessage `json:"filter,omitempty"`
	Set        json.RawMessage `json:"set,omitempty"`
	Insert     json.RawMessage `json:"insert,omitempty"`

	// Key is one of Redis. The part of its value that is like Pattern becomes With.
	Key     string `json:"key,omitempty"`
	Pattern string `json:"pattern,omitempty"`
	With    string `json:"with,omitempty"`
	Delete  bool   `json:"delete,omitempty"`
}

// jobClient is the address that the backend sends for the requests of its own jobs.
const jobClient = "127.0.0.1"

// FromJob tells the requests of the background jobs from those that a client caused.
func (r Record) FromJob() bool {
	switch {
	case r.GRPC != nil:
		return true
	case r.HTTP != nil:
		switch r.HTTP.Server {
		case "web", "lemmy":
			return true
		case "go-pttbbs":
			return r.HTTP.Header.Get("X-Forwarded-For") == jobClient && r.HTTP.Header.Get("Authorization") == ""
		}
	}
	return false
}

// Tamper changes one thing on one side, to prove that the comparison finds it. The agent changes
// the next response, upstream request or mail that contains Old, or the databases at once.
type Tamper struct {
	Kind string `json:"kind"`
	// Target is the header, the collection, or a pattern of Redis keys.
	Target string `json:"target,omitempty"`
	// Field is the field of a document, or the name of an index.
	Field string `json:"field,omitempty"`
	// Old is what has to be there. Only a field of a document may go without it, for one whose value
	// is a time.
	Old string `json:"old,omitempty"`
	New string `json:"new,omitempty"`
	// Milliseconds is the new time to live of a Redis key, or an additional time.
	Milliseconds int64 `json:"milliseconds,omitempty"`
}

const (
	TamperStatus   = "status"
	TamperHeader   = "header"
	TamperBody     = "body"
	TamperUpstream = "upstream"
	// TamperUpstreamHeader changes what is recorded of a request, but not the request.
	TamperUpstreamHeader = "upstream-header"
	TamperMail           = "mail"
	TamperMongo          = "mongo"
	TamperMongoIndex     = "mongo-index"
	TamperRedisValue     = "redis-value"
	TamperRedisTTL       = "redis-ttl"
	// TamperMongoDocument and TamperRedisKey add one that the backend did not write.
	TamperMongoDocument = "mongo-document"
	TamperRedisKey      = "redis-key"
	// TamperGRPC changes what is recorded of a call, but not the call.
	TamperGRPC = "grpc"
	// TamperUpstreamWait adds Milliseconds to how long the backend is recorded to have waited.
	TamperUpstreamWait = "upstream-wait"
	// TamperOutput changes the output of an extra binary.
	TamperOutput = "output"
)

// Databases reports whether the change is made in MongoDB or Redis, and not to something that is
// on its way.
func (t *Tamper) Databases() bool {
	switch t.Kind {
	case TamperMongo, TamperMongoIndex, TamperMongoDocument, TamperRedisValue, TamperRedisTTL, TamperRedisKey:
		return true
	}
	return false
}
