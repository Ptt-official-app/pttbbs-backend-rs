package cron

import (
	"context"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/stretchr/testify/require"
)

// rustLoopLog is what RetryLoadPopularBoards logs in its first round.
type rustLoopLog struct {
	// WhiteList and BlackList are the contents of the files, which are missing when they are empty.
	WhiteList string `json:"white_list"`
	BlackList string `json:"black_list"`
	// Interval is SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.
	Interval time.Duration `json:"interval"`
	Logs     []string      `json:"logs"`
}

// TestRustLoopLogs writes the logs of a loop for different lists of boards and intervals.
func TestRustLoopLogs(t *testing.T) {
	recorder := rustStart(t)
	recorder.upstream.rest = rustAnswer{Status: 500}
	cases := []*rustLoopLog{
		{Interval: 600 * time.Second},
		{WhiteList: "a: 1\n", BlackList: "b: true\nc: true\n", Interval: 999_999 * time.Second},
		{WhiteList: "a: 1\n", Interval: 1_000_000 * time.Second},
		{BlackList: "b: true\n", Interval: 1_234_567 * time.Second},
		{Interval: 1500 * time.Millisecond},
		{Interval: 1<<63 - 1},
	}
	for _, each := range cases {
		directory := t.TempDir()
		file := func(name string, content string) string {
			path := filepath.Join(directory, name)
			if content != "" {
				require.NoError(t, os.WriteFile(path, []byte(content), 0o600))
			}
			return path
		}
		types.BRDNAME_WHITE_LIST_MAP_FILENAME = file("white", each.WhiteList)
		types.BRDNAME_BLACK_LIST_MAP_FILENAME = file("black", each.BlackList)
		types.SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION = each.Interval
		recorder.log.loops = nil

		ctx, cancel := context.WithCancel(context.Background())
		ended := make(chan error)
		go func() { ended <- RetryLoadPopularBoards(ctx) }()
		isSleeping := func() bool {
			recorder.log.mutex.Lock()
			defer recorder.log.mutex.Unlock()
			return slices.ContainsFunc(recorder.log.loops, func(line string) bool { return strings.Contains(line, "to sleep") })
		}
		require.Eventually(t, isSleeping, 10*time.Second, time.Millisecond)
		cancel()
		require.NoError(t, <-ended)
		for _, line := range recorder.log.loops {
			each.Logs = append(each.Logs, strings.ReplaceAll(line, directory, "{directory}"))
		}
	}
	writeRustJSON(t, "loop_logs.json", cases)
}
