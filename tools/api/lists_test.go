package api

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
)

// The lists are null when Go refuses the file, and also for a file that says null.
type rustListCase struct {
	Content      string          `json:"content"`
	White        map[string]int  `json:"white"`
	WhiteIsValid bool            `json:"white_is_valid"`
	Black        map[string]bool `json:"black"`
	BlackIsValid bool            `json:"black_is_valid"`
}

// TestRustLists writes what the files with the lists of boards mean.
func TestRustLists(t *testing.T) {
	contents := []string{
		"Gossiping: 5\nStock: 7\n",
		"# comment\n---\nGossiping: 5 # more\n\"C_Chat\": 7\n'a b': 0\n",
		"HatePolitics: true\nStock: false\n",
		"", "\n", "null", "~", "{}", "{a: 1, b: 2}", "{a: true, b: 0}", "[]", "- a\n", "a", "a: 1\na: 2\n", "a: 1\n---\nb: 2\n",
		"a: 1\n b: 2\n", "a: [1]\n", "a: {}\n", "a:\n", "a: null\n", "a: ~\n", "a: \"\"\n", "a: \"1\"\n", "a: \"true\"\n", "a: x\n", "a: 1.0\n", "a: 1.5\n",
		"a: -1\n", "a: +1\n", "a: 010\n", "a: 0o10\n", "a: 0x10\n", "a: 0b11\n", "a: 1_000\n", "a: 1e3\n", "a: 9223372036854775807\n", "a: 9223372036854775808\n",
		"a: yes\n", "a: no\n", "a: on\n", "a: OFF\n", "a: y\n", "a: n\n", "a: True\n", "a: FALSE\n", "a: tRue\n",
		"1: 1\n01: 2\n", "1: 1\n1.0: 2\n0x1: 3\n", "true: 1\n", "yes: 1\n", "null: 1\n", "~: 1\n", "1.50: 1\n", "2020-01-01: 1\n", "[a]: 1\n", "{a: 1}: 1\n", "? a\n: 1\n",
		"a: &x 1\nb: *x\n", "a: *x\n", "a: !!str 1\n", "a: !!int \"1\"\n", "!!str a: 1\n", "a: |\n  1\n",
		"\ta: 1\n", "a:1\n", "a: 1", "\ufeffa: 1\n", "a: 1\r\nb: 2\r\n", "中文: 1\n", "a: 1\n...\nb: 2\n", "a: 1\n%\n", "x: &b {c: 1}\n",
	}
	origWhite, origBlack := types.BRDNAME_WHITE_LIST_MAP_FILENAME, types.BRDNAME_BLACK_LIST_MAP_FILENAME
	defer func() {
		types.BRDNAME_WHITE_LIST_MAP_FILENAME, types.BRDNAME_BLACK_LIST_MAP_FILENAME = origWhite, origBlack
		BRDNAME_WHITE_LIST_MAP.Store(nil)
		BRDNAME_BLACK_LIST_MAP.Store(nil)
	}()

	filename := filepath.Join(t.TempDir(), "list.yaml")
	types.BRDNAME_WHITE_LIST_MAP_FILENAME, types.BRDNAME_BLACK_LIST_MAP_FILENAME = filename, filename
	cases := []*rustListCase{}
	for _, content := range contents {
		require.NoError(t, os.WriteFile(filename, []byte(content), 0o600))
		each := &rustListCase{Content: content}
		if _, err := RefreshBrdnameWhiteListMap(); err == nil {
			each.White, each.WhiteIsValid = brdnameWhiteListMap(), true
		}
		if _, err := RefreshBrdnameBlackListMap(); err == nil {
			each.Black, each.BlackIsValid = brdnameBlackListMap(), true
		}
		cases = append(cases, each)
	}
	writeRustJSON(t, "lists.json", cases)
}
