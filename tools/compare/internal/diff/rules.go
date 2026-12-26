package diff

import (
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"strings"
	"time"
)

// Rule says how the values at a path may differ between the sides. Everything outside of the
// capture groups of the pattern still has to be equal.
type Rule struct {
	Path    string  `json:"path"`
	Pattern string  `json:"pattern"`
	Groups  []Group `json:"groups"`
	Reason  string  `json:"reason"`

	path    *regexp.Regexp
	pattern *regexp.Regexp
}

type Group struct {
	// Kind is one of the constants that follow.
	Kind string `json:"kind"`
	// Format is the one of a time.
	Format string `json:"format,omitempty"`
	// Within is how far apart two times or numbers may be: seconds for a time, and the unit of
	// the value for a number.
	Within int64 `json:"within,omitempty"`
	// Bind treats a time as a random value too, because other places refer to it.
	Bind bool `json:"bind,omitempty"`
	// Jobs is for a time that a background job wrote. Chance decides which start of the backend it
	// is from, so two times within JobsRan can be further apart.
	Jobs bool `json:"jobs,omitempty"`
	// Of is how a hash is made.
	Of string `json:"of,omitempty"`
}

const (
	// KindTime is a time at which both sides did the same thing, so the two are close together.
	KindTime = "time"
	// KindNumber is a number that depends on when it was read.
	KindNumber = "number"
	// KindRandom is a random value. The value of one side always has to stand where the other
	// side has its partner.
	KindRandom = "random"
	// KindJWT is a token. Its content is compared by the rules for the path below it.
	KindJWT = "jwt"
	// KindJWE is an encrypted token. Its header and the lengths of its parts are compared, and the
	// whole of it is a random value.
	KindJWE = "jwe"
	// KindHash is the hash of a random value or token that stood in the same place on both sides.
	KindHash = "hash"
	// KindProtoText is a protobuf message as text, which may have one or two spaces between fields.
	KindProtoText = "prototext"
)

const (
	formatUnix     = "unix"
	formatUnixNano = "unix_nano"
	formatRFC3339  = "rfc3339"
	formatHTTP     = "http"
	// formatUnixNanoBase64 is the 8 bytes of the nanoseconds, highest first.
	formatUnixNanoBase64 = "unix_nano_base64"
)

// defaultPattern leaves the quotes of a JSON string to the comparison.
const defaultPattern = `"?([^"]*)"?`

func LoadRules(filename string) ([]*Rule, error) {
	var rules []*Rule
	if err := loadJSON(filename, &rules); err != nil {
		return nil, err
	}
	return rules, compileRules(rules)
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

func compileRules(rules []*Rule) (err error) {
	for _, rule := range rules {
		if rule.Reason == "" {
			return fmt.Errorf("the rule for %s has no reason", rule.Path)
		}
		if rule.path, err = compilePath(rule.Path); err != nil {
			return err
		}
		pattern := rule.Pattern
		if pattern == "" {
			pattern = defaultPattern
		}
		if rule.pattern, err = regexp.Compile(`(?s)^(?:` + pattern + `)$`); err != nil {
			return fmt.Errorf("the rule for %s: %w", rule.Path, err)
		}
		if rule.pattern.NumSubexp() != len(rule.Groups) {
			return fmt.Errorf("the rule for %s needs a kind for each capture group", rule.Path)
		}
		for _, group := range rule.Groups {
			if err := group.check(); err != nil {
				return fmt.Errorf("the rule for %s: %w", rule.Path, err)
			}
		}
	}
	return nil
}

func (g Group) check() error {
	switch g.Kind {
	case KindRandom, KindJWT, KindJWE, KindProtoText:
		return nil
	case KindHash:
		if hashes[g.Of] == nil {
			return fmt.Errorf("unknown hash %q", g.Of)
		}
		return nil
	case KindNumber:
		if g.Within <= 0 {
			return fmt.Errorf("a number needs within")
		}
		return nil
	case KindTime:
		switch g.Format {
		case formatUnix, formatUnixNano, formatRFC3339, formatHTTP, formatUnixNanoBase64:
			if g.Within <= 0 {
				return fmt.Errorf("a time needs within")
			}
			return nil
		}
		return fmt.Errorf("unknown time format %q", g.Format)
	}
	return fmt.Errorf("unknown kind %q", g.Kind)
}

// compilePath turns a path with wildcards into a regular expression: `*` stands for a part of a
// name between dots, and `**` for anything.
func compilePath(path string) (*regexp.Regexp, error) {
	var pattern strings.Builder
	for rest := path; rest != ""; {
		switch {
		case strings.HasPrefix(rest, "**"):
			pattern.WriteString(".*")
			rest = rest[2:]
		case rest[0] == '*':
			pattern.WriteString(`[^.]*`)
			rest = rest[1:]
		default:
			pattern.WriteString(regexp.QuoteMeta(rest[:1]))
			rest = rest[1:]
		}
	}
	return regexp.Compile("^" + pattern.String() + "$")
}

const (
	// noteFraction is for a clock that was cut to milliseconds or seconds. One value in a million
	// looks like that by chance.
	noteFraction = "only one side has a fraction finer than a millisecond"
	noteZone     = "another time zone"
)

// compare returns what is wrong with two times or numbers, or "". It returns an error when they
// are not of the format of the group.
func (g Group) compare(a, b string, jobs window) (string, error) {
	apart := fmt.Sprintf("more than %d apart", g.Within)
	if g.Kind == KindNumber {
		x, errX := strconv.ParseInt(a, 10, 64)
		y, errY := strconv.ParseInt(b, 10, 64)
		if errX != nil || errY != nil {
			return "", fmt.Errorf("not a number")
		}
		// A key that does not expire has the TTL -1, which is not close to any time to live.
		if (x < 0 || y < 0) && x != y || max(x-y, y-x) > g.Within {
			return apart, nil
		}
		return "", nil
	}
	x, errX := parseTime(g.Format, a)
	y, errY := parseTime(g.Format, b)
	if errX != nil || errY != nil {
		return "", fmt.Errorf("not a time")
	}
	if !(g.Jobs && jobs.has(x) && jobs.has(y)) && x.Sub(y).Abs() > time.Duration(g.Within)*time.Second {
		return apart, nil
	}
	coarse := func(t time.Time) bool { return t.Nanosecond()%int(time.Millisecond) == 0 }
	if coarse(x) != coarse(y) {
		return noteFraction, nil
	}
	_, offsetX := x.Zone()
	_, offsetY := y.Zone()
	if offsetX != offsetY {
		return noteZone, nil
	}
	return "", nil
}

// window is when the background jobs ran.
type window struct{ from, to time.Time }

func (w window) has(t time.Time) bool { return !t.Before(w.from) && !t.After(w.to) }

func parseTime(format, text string) (time.Time, error) {
	switch format {
	case formatUnix:
		seconds, err := strconv.ParseInt(text, 10, 64)
		return time.Unix(seconds, 0), err
	case formatUnixNano:
		nanos, err := strconv.ParseInt(text, 10, 64)
		return time.Unix(0, nanos), err
	case formatUnixNanoBase64:
		raw, err := base64.RawURLEncoding.DecodeString(text)
		if err != nil || len(raw) != 8 {
			return time.Time{}, fmt.Errorf("not 8 bytes")
		}
		return time.Unix(0, int64(binary.BigEndian.Uint64(raw))), nil
	case formatHTTP:
		return time.Parse("Mon, 02 Jan 2006 15:04:05 GMT", text)
	default:
		parsed, err := time.Parse(time.RFC3339Nano, text)
		if err == nil && parsed.Format(time.RFC3339Nano) != text {
			return time.Time{}, fmt.Errorf("not the way in which Go writes a time")
		}
		return parsed, err
	}
}

// singleSpaces takes the second space out from between the fields of a protobuf text. Spaces in
// strings are left alone.
func singleSpaces(text string) string {
	var out strings.Builder
	inString := false
	for i := 0; i < len(text); i++ {
		c := text[i]
		out.WriteByte(c)
		switch {
		case inString && c == '\\' && i+1 < len(text):
			i++
			out.WriteByte(text[i])
		case c == '"':
			inString = !inString
		case !inString && c == ' ' && nextField.MatchString(text[i+1:]):
			i++
		}
	}
	return out.String()
}

// nextField is a second space and the name of a field.
var nextField = regexp.MustCompile(`^ \w+:`)
