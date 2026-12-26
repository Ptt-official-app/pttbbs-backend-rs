package main

import (
	"bytes"
	"fmt"
	"math/rand"
	"mime"
	"net/http"
	"strings"
	"testing"
	"time"
	_ "unsafe"

	"github.com/gin-gonic/gin"
	"github.com/sirupsen/logrus"
	"github.com/stretchr/testify/require"
)

//go:linkname rustLogFormatter github.com/gin-gonic/gin.defaultLogFormatter
var rustLogFormatter func(params gin.LogFormatterParams) string

type rustAccess struct {
	Status    int           `json:"status"`
	Latency   time.Duration `json:"latency"`
	ClientIP  string        `json:"client_ip"`
	Method    string        `json:"method"`
	Path      []byte        `json:"path"`
	Formatted string        `json:"formatted"`
}

type rustLog struct {
	Level     string `json:"level"`
	Message   []byte `json:"message"`
	Formatted []byte `json:"formatted"`
}

type rustSniff struct {
	Content []byte `json:"content"`
	Type    string `json:"type"`
}

// rustTime is formatted in the zone of the reader of the log.
var rustTime = time.Date(2026, 1, 2, 3, 4, 5, 678901234, time.UTC)

var rustTexts = []string{
	"/", "/x?a=b", "/a\nb", "/a\r\n[GIN] forged", "/\x00\x07\x1b[31m\x7f", "/中文", "/\xff\xfe", `/"quoted"\`, "/\u2028\u00a0\u200b\ufeff\U0001f600", "/a b\tc", "/`", "/%0A", "",
	"plain", "main: IS_ALL_GUEST: false", "a=b", "a@b.example/c_d-e^f+g.h", "e: unable", "\"", "\\", "\u0085\u202e", "tab\t", "\xc3\x28",
}

// TestRustTexts writes lines of the access log and of the log, and content types.
func TestRustTexts(t *testing.T) {
	random := rand.New(rand.NewSource(1))
	accesses := []*rustAccess{}
	latencies := []time.Duration{
		0, 1, 999, 1000, 1001, 1500, 999999, 1000000, 1000001, 1234567, 12345678, 123456789, 999999999, time.Second, time.Second + 1, 1234567890, 12345678901,
		59999999999, time.Minute, time.Minute + 1, 61 * time.Second, 75*time.Second + 5, time.Hour - 1, time.Hour, time.Hour + time.Second, 25*time.Hour + 61*time.Second,
	}
	for range 60 {
		latencies = append(latencies, time.Duration(random.Int63n(int64(1)<<(1+random.Intn(44)))))
	}
	for i, latency := range latencies {
		each := &rustAccess{
			Status:   []int{200, 404, 500, 101}[i%4],
			Latency:  latency,
			ClientIP: []string{"127.0.0.1", "2001:db8:1111:2222:3333:4444:5555:6666", "", "::1"}[i%4],
			Method:   []string{"GET", "OPTIONS", "PROPPATCH", "PUT"}[i%4],
			Path:     []byte(rustTexts[i%len(rustTexts)]),
		}
		each.Formatted = rustLogFormatter(gin.LogFormatterParams{
			TimeStamp: rustTime, StatusCode: each.Status, Latency: latency, ClientIP: each.ClientIP, Method: each.Method, Path: string(each.Path),
		})
		accesses = append(accesses, each)
	}

	logs := []*rustLog{}
	buffer := &bytes.Buffer{}
	logger := logrus.New()
	logger.SetOutput(buffer)
	logger.SetLevel(logrus.TraceLevel)
	for i, text := range rustTexts {
		for _, level := range logrus.AllLevels[2+i%2:] {
			buffer.Reset()
			logger.WithTime(rustTime).Log(level, text)
			logs = append(logs, &rustLog{level.String(), []byte(text), bytes.Clone(buffer.Bytes())})
		}
	}

	contents := []string{
		"", " ", "\n", "plain text", "中文", "\xff\xfeA\x00", "\xfe\xff\x00A", "\xef\xbb\xbftext", "\x00", "a\x00b", "a\x1bb", "a\x0bb", "a\x7fb", "\x80\x81",
		"<html>", "  \t\r\n<HTML ", "<html", "<htmlx>", "<!DOCTYPE HTML>", "<!doctype html ", "<!DOCTYPE HTML", "<body>", "<b>", "<br/>", "<BR >", "<a href", "<p>x", "<P\n>", "<!-- x -->", "<!--x", "<script>", "<h1>", "<h1 ", "<div>", "<font ", "<table>", "<style>", "<title>", "<iframe ", "<head>",
		"<?xml version", "\n<?xml", "<?XML", "%PDF-1.7", " %PDF-", "%!PS-Adobe-3", "GIF87a", "GIF89a", "GIF88a", "\x89PNG\x0d\x0a\x1a\x0a", "\x89PNG", "\xff\xd8\xff", "\xff\xd8", "BM", "BMx", "\x00\x00\x01\x00", "\x00\x00\x02\x00",
		"RIFFxxxxWEBPVP", "RIFFxxxxWEBP", "RIFFxxxxWAVE", "RIFFxxxxAVI ", "RIFFxxxxCDDA", "FORMxxxxAIFF", "ID3", "OggS\x00", "OggSx", "MThd\x00\x00\x00\x06", ".snd", "\x1a\x45\xdf\xa3", "PK\x03\x04", "PK\x05\x06", "\x1f\x8b\x08", "\x1f\x8b", "Rar!\x1a\x07\x00", "Rar!\x1a\x07\x01\x00", "\x00asm", "\x00asm\x01",
		"\x00\x01\x00\x00", "OTTO", "ttcf", "wOFF", "wOF2", strings.Repeat("x", 34) + "LP", strings.Repeat("\x00", 34) + "LP", strings.Repeat("\x00", 34) + "LQ", "\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom", "\x00\x00\x00\x18ftypisom\x00\x00\x00\x00mp41isom", "\x00\x00\x00\x18ftypisom\x00\x00\x00\x00avc1isom", "\x00\x00\x00\x18ftypavif\x00\x00\x00\x00avifmif1", "\x00\x00\x00\x18ftypmp42", "\x00\x00\x00\x19ftypmp42\x00\x00\x00\x00mp42isomx", "\x00\x00\x00\x0cftypmp4x", "\x00\x00\x00\x10ftypisommp42", "\x00\x00\x00\x10ftypisommp42xxxx",
		"{\"a\":1}", strings.Repeat("a", 511) + "\x00", strings.Repeat("a", 512) + "\x00", strings.Repeat(" ", 600) + "<html>",
	}
	sniffs := []*rustSniff{}
	for _, each := range contents {
		sniffs = append(sniffs, &rustSniff{[]byte(each), http.DetectContentType([]byte(each))})
	}

	types := map[string]string{}
	for _, each := range []string{
		"ai", "apk", "apng", "avif", "bin", "bmp", "com", "css", "csv", "doc", "docx", "ehtml", "eml", "eps", "exe", "flac", "gif", "gz", "htm", "html", "ico", "ics", "jfif", "jpeg", "jpg", "js", "json", "m4a", "mjs", "mp3", "mp4", "oga", "ogg", "ogv", "opus", "pdf", "pjp", "pjpeg", "png", "ppt", "pptx", "ps", "rdf", "rtf", "shtml", "svg", "text", "tif", "tiff", "txt", "vtt", "wasm", "wav", "webm", "webp", "xbl", "xbm", "xht", "xhtml", "xls", "xlsx", "xml", "xsl", "zip",
		"JS", "Html", "nosuch", "jſ",
	} {
		types["."+each] = mime.TypeByExtension("." + each)
	}
	require.Equal(t, "", types[".nosuch"])
	require.Equal(t, "", mime.TypeByExtension(fmt.Sprint(".")))
	rustWrite(t, "texts.json", map[string]any{"accesses": accesses, "logs": logs, "sniffs": sniffs, "types": types})
}
