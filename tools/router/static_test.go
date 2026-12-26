package main

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/stretchr/testify/require"
)

// rustFile is made below a directory. The path of STATIC_DIR there is www/site.
type rustFile struct {
	Path string `json:"path"`
	// Content is repeated Times times.
	Content string `json:"content,omitempty"`
	Times   int    `json:"times,omitempty"`
	// Modified is in nanoseconds since 1970.
	Modified int64 `json:"modified,omitempty"`
	// Target is that of a symbolic link. {directory} stands for the directory of everything.
	Target string `json:"target,omitempty"`
	// Closed files and directories have no permissions.
	Closed      bool `json:"closed,omitempty"`
	IsDirectory bool `json:"is_directory,omitempty"`
}

var rustModified = time.Date(2026, 1, 2, 3, 4, 5, 600700800, time.UTC)

func rustTree() (files []*rustFile) {
	file := func(path string, content string) *rustFile {
		each := &rustFile{Path: path, Content: content, Times: 1, Modified: rustModified.UnixNano()}
		files = append(files, each)
		return each
	}
	link := func(path string, target string) {
		files = append(files, &rustFile{Path: path, Target: target})
	}
	file("secret.txt", "out of reach")
	file("www/secret.txt", "out of reach")
	file("elsewhere/linked.txt", "linked on purpose")
	for _, each := range []string{"home", "all", "login", "register", "user-info", "change-passwd", "attempt-change-email", "change-email", "attempt-set-id-email", "set-id-email"} {
		file("www/site/"+each+".html", "<p>"+each+": __CSRFTOKEN__</p>")
	}
	file("www/site/robots.txt", "User-agent: *\n")
	file("www/site/favicon.ico", "\x00\x00\x01\x00")
	file("www/site/manifest.json", "{}")
	file("www/site/logo512.png/x", "a directory")
	file("www/site/static/app.js", "0123456789abcdefghijklmnopqrstuvwxyz")
	file("www/site/static/app.css", "a{}")
	file("www/site/static/UPPER.JS", "x")
	file("www/site/static/picture.svg", "<svg/>")
	file("www/site/static/page.html", "<p>__CSRFTOKEN__</p>")
	file("www/site/static/noext", "plain")
	file("www/site/static/markup", "<html></html>")
	file("www/site/static/binary", "\x00\x01")
	file("www/site/static/what.nosuchtype", "<!-- -->")
	file("www/site/static/large.bin", "0123456789abcdef").Times = 20000
	file("www/site/static/empty.txt", "")
	file("www/site/static/with space.txt", "x")
	file("www/site/static/中文.txt", "x")
	file("www/site/static/percent%41.txt", "x")
	file("www/site/static/a?b#c;d.txt", "x")
	file("www/site/static/back\\slash.txt", "x")
	file("www/site/static/.hidden", "x")
	file("www/site/static/..dots", "x")
	file("www/site/static/new\nline.txt", "x")
	file("www/site/static/epoch.txt", "x").Modified = 0
	file("www/site/static/old.txt", "x").Modified = time.Date(1960, 2, 29, 1, 2, 3, 500000000, time.UTC).UnixNano()
	file("www/site/static/unreadable.txt", "x").Closed = true
	file("www/site/static/unreadable/x.txt", "x")
	file("www/site/static/sub/index.html", "<p>sub</p>")
	file("www/site/static/sub/other.txt", "x")
	file("www/site/static/bare/file.txt", "x")
	file("www/site/static/odd/index.html/x.txt", "x")
	file("www/site/static/shut/index.html", "x").Closed = true
	file("www/site/assets/app.js", "assets")
	link("www/site/static/link.txt", "app.js")
	link("www/site/static/up.txt", "../robots.txt")
	link("www/site/static/elsewhere.txt", "{directory}/elsewhere/linked.txt")
	link("www/site/static/elsewhere", "{directory}/elsewhere")
	link("www/site/static/broken", "nothing")
	link("www/site/static/loop", "loop")
	for _, each := range []string{"www/site/static/unreadable", "www/site/static/bare", "www/site/static/odd", "www/site/static/odd/index.html", "www/site/static/sub", "www/site/static/shut", "www/site/static", "www/site/assets", "www/site/logo512.png", "elsewhere"} {
		files = append(files, &rustFile{Path: each, Modified: rustModified.UnixNano(), IsDirectory: true, Closed: strings.HasSuffix(each, "unreadable")})
	}
	return files
}

func rustMakeTree(t *testing.T, directory string, files []*rustFile) {
	for _, each := range files {
		path := filepath.Join(directory, each.Path)
		require.NoError(t, os.MkdirAll(filepath.Dir(path), 0o755))
		if each.Target != "" {
			require.NoError(t, os.Symlink(strings.ReplaceAll(each.Target, "{directory}", directory), path))
			continue
		}
		if !each.IsDirectory {
			require.NoError(t, os.WriteFile(path, []byte(strings.Repeat(each.Content, each.Times)), 0o644))
		}
		modified := time.Unix(0, each.Modified)
		require.NoError(t, os.Chtimes(path, modified, modified))
		if each.Closed {
			require.NoError(t, os.Chmod(path, 0))
		}
	}
}

// rustOpenTree lets the tree be removed.
func rustOpenTree(directory string, files []*rustFile) {
	for _, each := range files {
		if each.Closed {
			_ = os.Chmod(filepath.Join(directory, each.Path), 0o755)
		}
	}
}

func rustStaticRequests() (requests []*rustRequest) {
	targets := []string{
		"/static/app.js", "/static/app.js?v=1", "/static/app.css", "/static/UPPER.JS", "/static/picture.svg", "/static/page.html", "/static/noext", "/static/markup", "/static/binary", "/static/what.nosuchtype", "/static/large.bin", "/static/empty.txt",
		"/static/with%20space.txt", "/static/%E4%B8%AD%E6%96%87.txt", "/static/percent%2541.txt", "/static/a%3Fb%23c%3Bd.txt", "/static/back%5Cslash.txt", "/static/.hidden", "/static/..dots", "/static/new%0Aline.txt", "/static/epoch.txt", "/static/old.txt",
		"/static/unreadable.txt", "/static/unreadable/x.txt", "/static/unreadable/", "/static/unreadable", "/static/sub", "/static/sub/", "/static/sub/index.html", "/static/sub/index.html?q=1", "/static/sub/other.txt", "/static/sub?q=1&r", "/static/bare", "/static/bare/", "/static/odd", "/static/odd/", "/static/odd/index.html", "/static/odd/index.html/", "/static/odd/index.html/x.txt", "/static/shut/",
		"/static", "/static/", "/static//", "/static//app.js", "/static/./app.js", "/static/sub/../app.js", "/static/sub//other.txt", "/static/app.js/", "/static/app.js?/", "/static/app.js/x", "/static/app.js/.", "/static/app.js/./", "/static/app.js/x/..", "/static/app.js/x/../", "/static/app.css/.", "/static/page.html/x/..", "/static/markup/.", "/static/binary/.", "/static/link.txt/.", "/static/./", "/static/sub/.", "/static/sub/./", "/static/sub/x/..", "/static/nothing", "/static/nothing/", "/static/app%2Ejs", "/static%2Fapp.js", "/%73tatic/app.js", "/static/sub%2Fother.txt", "/static/sub%2F", "/STATIC/app.js",
		"/static/link.txt", "/static/up.txt", "/static/elsewhere.txt", "/static/elsewhere/linked.txt", "/static/elsewhere", "/static/elsewhere/", "/static/broken", "/static/loop",
		"/static/../robots.txt", "/static/../../secret.txt", "/static/../../../secret.txt", "/static/%2e%2e/%2e%2e/secret.txt", "/static/..%2f..%2fsecret.txt", "/static/..%2F..%2F..%2Fsecret.txt", "/static/sub/../../../secret.txt", "/static/..", "/static/%2e%2e", "/static/../", "/static/..%5c..%5csecret.txt", "/static/%252e%252e/secret.txt", "/static//etc/passwd", "/static/%2Fetc%2Fpasswd", "/static/..%00/secret.txt", "/static/app.js%00", "/static/app.js%00.txt", "/static/%00", "/static/%FF", "/static/elsewhere/../secret.txt",
		"/static/..;/secret.txt", "/static/....//secret.txt", "/static/file:%2F%2F%2Fetc%2Fpasswd", "/static/%C0%AE%C0%AE/secret.txt", "/assets/../secret.txt", "/../secret.txt", "/%2e%2e/secret.txt",
		"/assets/app.js", "/assets/", "/assets", "/assets/nothing", "/robots.txt", "/robots.txt?q", "/favicon.ico", "/manifest.json", "/asset-manifest.json", "/logo192.png", "/logo512.png", "/robots%2Etxt",
	}
	for _, target := range targets {
		requests = append(requests, rustLines("GET "+target, "HEAD "+target)...)
	}

	modified := "Fri, 02 Jan 2026 03:04:05 GMT"
	add := func(target string, headers ...string) {
		requests = append(requests, &rustRequest{Line: "GET " + target, Headers: headers})
	}
	for _, target := range []string{"/static/app.js", "/robots.txt", "/static/bare/", "/static/epoch.txt", "/static/old.txt", "/static/nothing"} {
		for _, value := range []string{modified, "Fri, 02 Jan 2026 03:04:04 GMT", "Fri, 02 Jan 2026 03:04:06 GMT", "Friday, 02-Jan-26 03:04:05 GMT", "Fri Jan  2 03:04:05 2026", "Thu, 01 Jan 1970 00:00:00 GMT", "x", "", "fri, 02 jan 2026 03:04:05 gmt", "Mon, 02 Jan 2026 03:04:05 GMT", "Fri, 2 Jan 2026 03:04:05 GMT", "Fri, 02 Jan 2026 03:04:05 UTC", "Fri, 02 Jan 2026 03:04:05 +0000", "Mon, 29 Feb 1960 01:02:03 GMT"} {
			add(target, "If-Modified-Since: "+value)
		}
		for _, value := range []string{modified, "Fri, 02 Jan 2026 03:04:04 GMT", "Fri, 02 Jan 2026 03:04:06 GMT", "x"} {
			add(target, "If-Unmodified-Since: "+value)
		}
		for _, value := range []string{"*", `"x"`, `W/"x"`, "", "x", ` , *`, `"x", *`, `"x" *`} {
			add(target, "If-None-Match: "+value)
			add(target, "If-Match: "+value)
			add(target, "If-None-Match: "+value, "If-Modified-Since: "+modified)
			add(target, "If-Match: "+value, "If-Unmodified-Since: Fri, 02 Jan 2026 03:04:04 GMT")
		}
		requests = append(
			requests,
			&rustRequest{Line: "HEAD " + target, Headers: []string{"If-Modified-Since: " + modified}},
			&rustRequest{Line: "HEAD " + target, Headers: []string{"Range: bytes=1-2"}},
			&rustRequest{Line: "HEAD " + target, Headers: []string{"If-None-Match: *"}},
		)
	}

	hundreds := func(ranges int) string { return "bytes=" + strings.Repeat("0-0,", ranges-1) + "0-0" }
	for _, ranges := range []int{200, 201} {
		add("/static/large.bin", "Range: "+hundreds(ranges))
		add("/static/large.bin", "Range: "+strings.Replace(hundreds(ranges), "0-0", "", 100))
	}
	many := "bytes=" + strings.Join(slices.Repeat([]string{"0-0"}, 36), ",")
	for _, value := range []string{
		"bytes=0-0", "bytes=0-", "bytes=5-9", "bytes=-5", "bytes=-0", "bytes=-100", "bytes=35-", "bytes=36-", "bytes=30-100", "bytes=100-200", "bytes=5-4", "bytes=", "bytes=,", "bytes=-", "bytes=a-b", "bytes=1", "bytes= 1 - 2 ", "bytes=1-2 ,\t4-5", "bytes=--1", "bytes=+1-2", "bytes=1-+2", "bytes=0x1-2", "bytes=-+2", "bytes=1_0-20",
		"bytes=0-1,3-4", "bytes=0-1,100-200", "bytes=100-200,300-", "bytes=0-1,x", "bytes=0-35,0-1", "bytes=0-30,0-4", "bytes=0-30,0-5", "bytes=,0-1,,", "Bytes=0-1", "bytes 0-1", "lines=0-1", "x", "", "bytes=18446744073709551616-", "bytes=9223372036854775807-", "bytes=0-9223372036854775807", "bytes=-9223372036854775808", "bytes=-9223372036854775807", many, many + ",0-0",
	} {
		add("/static/app.js", "Range: "+value)
		add("/robots.txt", "Range: "+value)
		add("/static/empty.txt", "Range: "+value)
	}
	for _, target := range []string{"/static/app.js", "/static/epoch.txt"} {
		for _, value := range []string{modified, "Fri, 02 Jan 2026 03:04:06 GMT", "Fri, 02 Jan 2026 03:04:04 GMT", `"x"`, `W/"x"`, "x", "", "Thu, 01 Jan 1970 00:00:00 GMT"} {
			add(target, "Range: bytes=0-0", "If-Range: "+value)
			requests = append(requests, &rustRequest{Line: "HEAD " + target, Headers: []string{"Range: bytes=0-0", "If-Range: " + value}})
		}
	}
	add("/static/large.bin", "Range: bytes=100000-299999")
	add("/static/large.bin", "Range: bytes=0-70000,200000-")
	add("/static/markup", "Range: bytes=1-2,4-5")
	add("/static/app.js", "Range: bytes=0-0", "Range: bytes=1-1")
	add("/static/app.js", "Range: bytes=100-", "If-Modified-Since: "+modified)
	add("/static/app.js", "Range: bytes=0-0", "If-Match: *")
	add("/static/sub/", "Range: bytes=0-1")
	add("/static/sub", "If-Modified-Since: "+modified)
	add("/static/bare/", "Range: bytes=0-1")
	add("/static/app.js", "Accept-Encoding: gzip")
	return requests
}
