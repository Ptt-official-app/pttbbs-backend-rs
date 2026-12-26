package env

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"strings"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

type discard struct{ io.Writer }

func (discard) Close() error { return nil }

func TestTheLogHasTheSizeOfAnAnswerAndNotItsContent(t *testing.T) {
	answer := `{"error":"refused","snapshot":{"documents":{"user":["` + strings.Repeat("x", 5000) + `"]}}}`
	var log bytes.Buffer
	l := &link{input: discard{io.Discard}, output: json.NewDecoder(strings.NewReader(answer)), log: &log}

	if _, err := l.do(context.Background(), protocol.Command{Name: protocol.CommandPrepare}); err == nil {
		t.Fatal("the error of the agent is lost")
	}

	text := log.String()
	if !strings.Contains(text, protocol.CommandPrepare) || !strings.Contains(text, "bytes refused") || len(text) > 200 {
		t.Errorf("the log is %q", text)
	}
}
