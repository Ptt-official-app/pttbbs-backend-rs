// Package runner sends the cases to both sides and compares what they did.
package runner

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/diff"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// Case is a list of steps. The cases of a mode run in order, on the same databases, and share the
// saved values.
type Case struct {
	Name  string     `json:"name"`
	Modes []env.Mode `json:"modes"`
	Steps []*Step    `json:"steps"`
}

// Step is a request to the backend, a look at its metrics, or a run of one of the extra binaries.
type Step struct {
	Name string `json:"name"`
	// Status is the one that both sides have to answer with, or the exit status of an extra binary.
	Status *int `json:"status"`
	// Empty is for an answer whose list is empty on purpose.
	Empty bool `json:"empty"`

	Method string `json:"method"`
	// Path is sent as it is, so it can also be one that is wrong.
	Path    string             `json:"path"`
	Headers map[string]Strings `json:"headers"`
	// JSON is sent as it is written in the case.
	JSON json.RawMessage `json:"json"`
	Body string          `json:"body"`
	// Padding is how many spaces come before the JSON, for a large request.
	Padding int `json:"padding"`
	// Client is the address that the backend sees. Each case has its own one, because the limits
	// for each address would otherwise tie the cases together.
	Client string `json:"client"`
	// Outside sends the request from an address that the backend does not trust as a proxy.
	Outside bool   `json:"outside"`
	Save    []Save `json:"save"`

	// Mint, Prepare and Upstream are what happens before the request, in this order. Upstream is
	// how the other servers fail until the step is over.
	Mint     []Token            `json:"mint"`
	Prepare  []protocol.Change  `json:"prepare"`
	Upstream []protocol.Failure `json:"upstream"`

	Metrics bool     `json:"metrics"`
	Run     []string `json:"run"`
	// Restart starts the backends again and waits for their background jobs. It has no status.
	Restart bool `json:"restart"`
}

// Strings is one string or a list. As a header, a list is sent as several headers of the same
// name, and an empty one takes away a header that the tool sends by itself.
type Strings []string

func (s *Strings) UnmarshalJSON(raw []byte) error {
	var one string
	if json.Unmarshal(raw, &one) == nil {
		*s = Strings{one}
		return nil
	}
	return json.Unmarshal(raw, (*[]string)(s))
}

// Save keeps a part of the answer for the steps that follow, as {{name}}.
type Save struct {
	Name string `json:"name"`
	// From is body, header, cookie, mail or token. A token is an earlier value, whose payload is
	// searched.
	From string `json:"from"`
	// Key is the name of the header, the cookie or the token.
	Key string `json:"key"`
	// Pattern has one group, which is what is kept. It is optional for a header or a cookie.
	Pattern string `json:"pattern"`

	pattern *regexp.Regexp
}

// LoadCases reads all files of a directory in the order of their names.
func LoadCases(directory string) ([]*Case, error) {
	filenames, err := filepath.Glob(filepath.Join(directory, "*.json"))
	if err != nil {
		return nil, err
	}
	slices.Sort(filenames)
	var all []*Case
	names := map[string]bool{}
	for _, filename := range filenames {
		var cases []*Case
		if err := loadJSON(filename, &cases); err != nil {
			return nil, err
		}
		for _, c := range cases {
			if names[c.Name] {
				return nil, fmt.Errorf("%s: there are two cases called %s", filename, c.Name)
			}
			names[c.Name] = true
			if err := c.check(); err != nil {
				return nil, fmt.Errorf("%s: %s: %w", filename, c.Name, err)
			}
		}
		all = append(all, cases...)
	}
	if len(all) == 0 {
		return nil, fmt.Errorf("there are no cases in %s", directory)
	}
	return all, nil
}

func loadJSON(filename string, into any) error {
	file, err := os.Open(filename)
	if err != nil {
		return err
	}
	defer file.Close()
	decoder := json.NewDecoder(file)
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(into); err != nil {
		return fmt.Errorf("%s: %w", filename, err)
	}
	return nil
}

func (c *Case) check() (err error) {
	if c.Name == "" || len(c.Modes) == 0 || len(c.Steps) == 0 {
		return errors.New("a case needs a name, modes and steps")
	}
	for _, mode := range c.Modes {
		if !slices.Contains(env.Modes, mode) {
			return fmt.Errorf("unknown mode %q", mode)
		}
	}
	names := map[string]bool{}
	for _, step := range c.Steps {
		if step.Name == "" || names[step.Name] {
			return errors.New("each step needs a name of its own")
		}
		names[step.Name] = true
		if (step.Status == nil) != step.Restart {
			return fmt.Errorf("%s: a step needs the status that it expects, unless it is a restart", step.Name)
		}
		kinds := 0
		for _, is := range []bool{step.Method != "" && step.Path != "", step.Metrics, len(step.Run) > 0, step.Restart} {
			if is {
				kinds++
			}
		}
		if kinds != 1 {
			return fmt.Errorf("%s: a step is one of a request, metrics, run or restart", step.Name)
		}
		if step.Padding < 0 || step.Padding > 0 && step.JSON == nil {
			return fmt.Errorf("%s: only json can have a padding", step.Name)
		}
		if step.JSON != nil && step.Body != "" {
			return fmt.Errorf("%s: a step has either json or body", step.Name)
		}
		for _, failure := range step.Upstream {
			if err := checkFailure(failure); err != nil {
				return fmt.Errorf("%s: %w", step.Name, err)
			}
		}
		for _, change := range step.Prepare {
			if err := checkChange(change); err != nil {
				return fmt.Errorf("%s: %w", step.Name, err)
			}
		}
		for i := range step.Save {
			if step.Save[i].pattern, err = regexp.Compile(step.Save[i].Pattern); err != nil {
				return err
			}
		}
	}
	return nil
}

func checkChange(change protocol.Change) error {
	if (change.Collection == "") == (change.Key == "") {
		return errors.New("a change is one of a document or of a Redis key")
	}
	if change.Collection == "" {
		return nil
	}
	kinds := 0
	for _, is := range []bool{change.Insert != nil, change.Set != nil, change.Delete} {
		if is {
			kinds++
		}
	}
	if kinds != 1 || (change.Insert == nil) == (change.Filter == nil) {
		return errors.New("a document is inserted, or it is found by filter and then set or deleted")
	}
	return nil
}

func checkFailure(failure protocol.Failure) error {
	switch {
	case failure.Jobs:
		return errors.New("the step decides whether the background jobs are meant")
	case failure.Kind == protocol.FailAnswer && failure.Status == 0:
		return errors.New("an answer needs a status")
	case failure.Kind == protocol.FailRefuse && (failure.Method != "" || failure.Path != ""):
		return errors.New("a server that refuses connections does not know their requests")
	}
	kinds, ok := failureKinds[failure.Server]
	if !ok {
		kinds = failureKinds["http"]
	}
	if !slices.Contains(kinds, failure.Kind) {
		return fmt.Errorf("%s cannot fail with %q", failure.Server, failure.Kind)
	}
	return nil
}

// failureKinds are what the agent can do for the servers that do not speak HTTP, and for the others.
var failureKinds = map[string][]string{
	"mail":   {protocol.FailAnswer, protocol.FailClose, protocol.FailRefuse},
	"mand":   {protocol.FailAnswer, protocol.FailHang, protocol.FailRefuse},
	"boardd": {protocol.FailAnswer, protocol.FailHang, protocol.FailRefuse},
	"http":   {protocol.FailAnswer, protocol.FailCut, protocol.FailClose, protocol.FailHang, protocol.FailRefuse},
}

func (c *Case) in(mode env.Mode) bool { return slices.Contains(c.Modes, mode) }

var variable = regexp.MustCompile(`\{\{([a-z0-9_]+)\}\}`)

// values are the saved values of one side.
type values map[string]string

func (v values) fill(text string) (string, error) {
	var unknown []string
	filled := variable.ReplaceAllStringFunc(text, func(match string) string {
		name := match[2 : len(match)-2]
		value, ok := v[name]
		if !ok {
			unknown = append(unknown, name)
		}
		return value
	})
	if len(unknown) > 0 {
		return "", fmt.Errorf("no earlier step saved %s", strings.Join(unknown, ", "))
	}
	return filled, nil
}

// changes returns those of the step with the saved values filled in.
func (v values) changes(step *Step) ([]protocol.Change, error) {
	changes := slices.Clone(step.Prepare)
	for i := range changes {
		change := &changes[i]
		for _, document := range []*json.RawMessage{&change.Filter, &change.Set, &change.Insert} {
			if *document == nil {
				continue
			}
			filled, err := v.fill(string(*document))
			if err != nil {
				return nil, err
			}
			*document = json.RawMessage(filled)
		}
		var errKey, errWith error
		change.Key, errKey = v.fill(change.Key)
		change.With, errWith = v.fill(change.With)
		if err := errors.Join(errKey, errWith); err != nil {
			return nil, err
		}
	}
	return changes, nil
}

func (v values) request(step *Step, client string) (*protocol.Request, error) {
	path, err := v.fill(step.Path)
	if err != nil {
		return nil, err
	}
	if step.Client != "" {
		client = step.Client
	}
	header := http.Header{"X-Forwarded-For": {client}, "User-Agent": {"compare"}}
	body := step.Body
	if step.JSON != nil {
		body = string(step.JSON)
		header.Set("Content-Type", "application/json")
	}
	if body, err = v.fill(body); err != nil {
		return nil, err
	}
	body = strings.Repeat(" ", step.Padding) + body
	for name, texts := range step.Headers {
		header.Del(name)
		for _, text := range texts {
			value, err := v.fill(text)
			if err != nil {
				return nil, err
			}
			header.Add(name, value)
		}
	}
	if host, ok := step.Headers["Host"]; ok && len(host) == 0 {
		// Without any entry, the agent adds the one of the backend.
		header["Host"] = nil
	}
	request := &protocol.Request{Method: step.Method, URL: env.BackendURL + path, Header: header}
	if body != "" {
		request.Body = []byte(body)
	}
	return request, nil
}

// find returns the value to save, and whether there is one.
func (s *Save) find(response *protocol.Response, mails []*protocol.Mail, saved values) (string, bool) {
	var texts []string
	switch s.From {
	case "body":
		texts = []string{string(response.Body)}
	case "header":
		texts = response.Header.Values(s.Key)
	case "cookie":
		for _, cookie := range (&http.Response{Header: response.Header}).Cookies() {
			if cookie.Name == s.Key {
				texts = append(texts, cookie.Value)
			}
		}
	case "token":
		if content, ok := payload(saved[s.Key]); ok {
			texts = []string{content}
		}
	case "mail":
		for _, mail := range mails {
			texts = append(texts, diff.MailText(mail))
		}
	}
	for _, text := range texts {
		if s.Pattern == "" {
			return text, true
		}
		if groups := s.pattern.FindStringSubmatch(text); len(groups) == 2 {
			return groups[1], true
		}
	}
	return "", false
}
