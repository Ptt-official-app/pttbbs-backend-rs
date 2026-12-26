package diff

import (
	"bufio"
	"bytes"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"net/http"
	"net/url"
	"slices"
	"strconv"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// ResponseItem describes an answer to a case.
func ResponseItem(response *protocol.Response) Item {
	facts := []Fact{{".status", strconv.Itoa(response.Status)}}
	facts = append(facts, headerFacts(response.Header)...)
	return Item{Path: "response", Facts: append(facts, bodyFacts(response.Body)...)}
}

func headerFacts(header http.Header) []Fact {
	var facts []Fact
	for name, values := range header {
		for i, value := range values {
			facts = append(facts, Fact{fmt.Sprintf(".header.%s[%d]", name, i), value})
		}
	}
	slices.SortFunc(facts, func(a, b Fact) int { return strings.Compare(a.Path, b.Path) })
	return facts
}

func bodyFacts(body []byte) []Fact {
	if facts, ok := flattenJSON(".body", body); ok {
		return facts
	}
	return []Fact{{".body", string(body)}}
}

// RecordItems describes what the backend sent to the other servers. Requests of the background
// jobs, which carry no client, are told apart from those that belong to a request of a case.
func RecordItems(records []protocol.Record) []Item {
	var items []Item
	for _, record := range records {
		switch {
		case record.HTTP != nil:
			items = append(items, httpItem(record.HTTP))
		case record.GRPC != nil:
			items = append(items, grpcItem(record.GRPC))
		case record.Mail != nil:
			items = append(items, mailItem(record.Mail))
		}
	}
	return items
}

func httpItem(record *protocol.HTTPRecord) Item {
	path, query, _ := strings.Cut(record.Path, "?")
	facts := []Fact{
		{".method", record.Method},
		{".path", path},
		{".query", query},
		{".host", record.Host},
		{".answer", strconv.Itoa(record.Status)},
	}
	if record.WaitedMilliseconds > 0 {
		facts = append(facts, Fact{".waited_ms", strconv.FormatInt(record.WaitedMilliseconds, 10)})
	}
	facts = append(facts, headerFacts(record.Header)...)
	if strings.HasPrefix(record.Header.Get("Content-Type"), "application/x-www-form-urlencoded") {
		if form, err := url.ParseQuery(string(record.Body)); err == nil {
			for name, values := range form {
				for i, value := range values {
					facts = append(facts, Fact{fmt.Sprintf(".form.%s[%d]", name, i), value})
				}
			}
		}
	}
	return Item{
		Path:  "upstream." + record.Server,
		Name:  record.Method + " " + record.Path,
		Facts: append(facts, bodyFacts(record.Body)...),
	}
}

func grpcItem(record *protocol.GRPCRecord) Item {
	facts := []Fact{
		{".method", record.Method},
		{".timeout_seconds", strconv.Itoa(record.TimeoutSeconds)},
		{".code", record.Code},
	}
	for i, field := range record.Unknown {
		facts = append(facts, Fact{fmt.Sprintf(".unknown[%d]", i), field})
	}
	if record.Undecoded != nil {
		facts = append(facts, Fact{".undecoded", hex.EncodeToString(record.Undecoded)})
	}
	facts = append(facts, headerFacts(record.Metadata)...)
	return Item{
		Path:  "upstream." + record.Server,
		Name:  record.Method + " " + string(record.Message),
		Facts: append(facts, bodyFacts(record.Message)...),
	}
}

func mailItem(mail *protocol.Mail) Item {
	facts := []Fact{
		{".hello", mail.Hello},
		{".from", mail.From},
	}
	for i, to := range mail.To {
		facts = append(facts, Fact{fmt.Sprintf(".to[%d]", i), to})
	}
	head, body, separated := bytes.Cut(mail.Data, []byte("\r\n\r\n"))
	facts = append(facts, Fact{".has_body", strconv.FormatBool(separated)})
	encoded := false
	lines := bufio.NewScanner(bytes.NewReader(head))
	for lines.Scan() {
		name, value, _ := strings.Cut(lines.Text(), ":")
		facts = append(facts, Fact{".header." + name, value})
		encoded = encoded || strings.EqualFold(name, "Content-Transfer-Encoding") && strings.TrimSpace(value) == "base64"
	}
	// The backend writes the headers in an order that is random for each mail.
	slices.SortStableFunc(facts, func(a, b Fact) int { return strings.Compare(a.Path, b.Path) })
	facts = append(facts, mailBodyFacts(body, encoded)...)
	return Item{Path: "mail", Name: strings.Join(mail.To, ", "), Facts: facts}
}

func mailBodyFacts(body []byte, encoded bool) []Fact {
	if !encoded {
		return []Fact{{".body", string(body)}}
	}
	var lengths []string
	for line := range bytes.SplitSeq(body, []byte("\r\n")) {
		lengths = append(lengths, strconv.Itoa(len(line)))
	}
	text, err := base64.StdEncoding.DecodeString(string(bytes.ReplaceAll(body, []byte("\r\n"), nil)))
	if err != nil {
		return []Fact{{".body", string(body)}}
	}
	return []Fact{{".body", string(text)}, {".body.line_lengths", strings.Join(lengths, " ")}}
}

// StateDifferences compares the databases.
func (c *Comparer) StateDifferences(a, b *protocol.Snapshot) []Difference {
	found := c.collections(a.Collections, b.Collections)
	return append(found, c.redis(a.Redis, b.Redis)...)
}

func (c *Comparer) collections(a, b map[string]*protocol.Collection) []Difference {
	var found []Difference
	for _, name := range bothKeys(a, b) {
		path := "mongo." + name
		collectionA, collectionB := a[name], b[name]
		if collectionA == nil || collectionB == nil {
			found = append(found, Difference{Path: path, A: presence(collectionA != nil), B: presence(collectionB != nil)})
			continue
		}
		last, known := c.compared[name]
		if !known || !last.a.Equal(collectionA) || !last.b.Equal(collectionB) {
			last = comparedCollection{a: collectionA, b: collectionB}
			last.found = c.Unordered(documentItems(path, collectionA), documentItems(path, collectionB))
			last.found = append(last.found, c.Unordered(indexItems(path, collectionA), indexItems(path, collectionB))...)
			c.compared[name] = last
		}
		found = append(found, last.found...)
	}
	return found
}

func presence(there bool) string {
	if there {
		return "(present)"
	}
	return Missing
}

func documentItems(path string, collection *protocol.Collection) []Item {
	var items []Item
	for i, document := range collection.Documents {
		facts, _ := flattenJSON("", document)
		slices.SortStableFunc(facts, func(a, b Fact) int { return strings.Compare(a.Path, b.Path) })
		items = append(items, Item{Path: fmt.Sprintf("%s[%d]", path, i), Name: documentName(facts), Facts: facts})
	}
	return items
}

func documentName(facts []Fact) string {
	for _, fact := range facts {
		if fact.Path == "._id" {
			return fact.Value
		}
	}
	return ""
}

func indexItems(path string, collection *protocol.Collection) []Item {
	var items []Item
	for _, raw := range collection.Indexes {
		facts, _ := flattenJSON("", raw)
		name := ""
		for _, fact := range facts {
			if fact.Path == ".name" {
				name = strings.Trim(fact.Value, `"`)
			}
		}
		items = append(items, Item{Path: path + ".index." + name, Name: name, Facts: facts})
	}
	return items
}

func (c *Comparer) redis(a, b map[string]*protocol.RedisValue) []Difference {
	itemsA, itemsB := redisItems(a), redisItems(b)
	var found []Difference
	for _, path := range bothKeys(itemsA, itemsB) {
		found = append(found, c.Unordered(itemsA[path], itemsB[path])...)
	}
	return found
}

func redisItems(values map[string]*protocol.RedisValue) map[string][]Item {
	groups := map[string][]Item{}
	for _, key := range sortedKeys(values) {
		value := values[key]
		prefix, _, _ := strings.Cut(key, ":")
		path := "redis." + prefix
		facts := []Fact{{".key", key}, {".type", value.Type}, {".ttl", strconv.FormatInt(value.TTL, 10)}}
		if value.Type == "string" {
			text := strings.Join(value.Values, "")
			if content, ok := flattenJSON(".value", []byte(text)); ok && strings.HasPrefix(text, "{") {
				facts = append(facts, content...)
			} else {
				facts = append(facts, Fact{".value", text})
			}
		} else {
			// A set has no order, so its members are items of their own.
			for _, member := range value.Values {
				members := path + ".member"
				groups[members] = append(groups[members], Item{
					Path: members, Name: key, Facts: []Fact{{".key", key}, {".value", member}},
				})
			}
		}
		groups[path] = append(groups[path], Item{Path: path, Name: key, Facts: facts})
	}
	return groups
}

// OutputItem describes a run of an extra binary.
func OutputItem(binary string, output []byte, status int) Item {
	return Item{Path: "output." + binary, Facts: []Fact{{".exit_status", strconv.Itoa(status)}, {".stdout", string(output)}}}
}

// MetricsItem keeps what a dashboard depends on. The numbers are those of the process.
func MetricsItem(response *protocol.Response) Item {
	facts := []Fact{{".status", strconv.Itoa(response.Status)}}
	facts = append(facts, headerFacts(response.Header)...)
	lines := bufio.NewScanner(bytes.NewReader(response.Body))
	lines.Buffer(nil, len(response.Body)+1)
	for lines.Scan() {
		line := lines.Text()
		if strings.HasPrefix(line, "#") {
			fields := strings.SplitN(line, " ", 4)
			if len(fields) == 4 {
				facts = append(facts, Fact{"." + fields[2] + "#" + strings.ToLower(fields[1]), fields[3]})
			}
			continue
		}
		if end := strings.LastIndexByte(line, ' '); end > 0 {
			facts = append(facts, Fact{"." + line[:end], "(present)"})
		}
	}
	return Item{Path: "metrics", Facts: facts}
}

func bothKeys[V any](a, b map[string]V) []string {
	keys := sortedKeys(a)
	for key := range b {
		if _, ok := a[key]; !ok {
			keys = append(keys, key)
		}
	}
	slices.Sort(keys)
	return keys
}

func sortedKeys[V any](values map[string]V) []string {
	keys := make([]string, 0, len(values))
	for key := range values {
		keys = append(keys, key)
	}
	slices.Sort(keys)
	return keys
}

// MailText returns the text of a mail as its reader sees it.
func MailText(mail *protocol.Mail) string {
	for _, fact := range mailItem(mail).Facts {
		if fact.Path == ".body" {
			return fact.Value
		}
	}
	return ""
}
