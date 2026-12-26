package env

import (
	"os"
	"path/filepath"
	"testing"
)

func TestOnlyTheFilesOfARunAreCleaned(t *testing.T) {
	p := Paths{Cache: t.TempDir()}
	other := filepath.Join(p.Cache, "runs", "0b0f7d1c")
	if err := os.MkdirAll(other, 0o755); err != nil {
		t.Fatal(err)
	}
	for _, id := range []string{"", ".", "..", "../runs", "0b0f7d1", "0b0f7d1c/", "0B0F7D1C", "*"} {
		if err := p.Clean(id); err == nil {
			t.Errorf("%q was accepted", id)
		}
	}
	if _, err := os.Stat(other); err != nil {
		t.Error(err)
	}
}
