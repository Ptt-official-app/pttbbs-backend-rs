package env

import (
	"bytes"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/ptttype"
)

func TestACommentLooksLikeOneOfPttBBS(t *testing.T) {
	got, err := comment{Kind: "推", By: "reader1", Text: "好", IP: "192.0.2.1", At: "01/14 20:41"}.big5()
	want := "\x1b[1;37m\xb1\xc0 \x1b[33mreader1\x1b[m\x1b[33m: \xa6n" + string(bytes.Repeat([]byte(" "), 49)) + "\x1b[m 192.0.2.1 01/14 20:41"
	if err != nil || string(got) != want {
		t.Errorf("got %q, %v", got, err)
	}
	for _, wrong := range []comment{{Kind: "x", Text: "a"}, {Kind: "推", Text: "\U0001f600"}} {
		if got, err := wrong.big5(); err == nil {
			t.Errorf("%+v became %q", wrong, got)
		}
	}
}

func TestTheRecordOfAnArticleHasTheLayoutOfPttBBS(t *testing.T) {
	a := article{Filename: "M.1.A.0C1", Modified: 0x01020304, Owner: "test2", Date: " 1/14", Title: "文", Recommend: 7}
	got, err := a.header(ptttype.FILE_BOTTOM)
	if err != nil || len(got) != 128 {
		t.Fatalf("got %d bytes, %v", len(got), err)
	}
	for _, field := range []struct {
		at   int
		want string
	}{{0, "M.1.A.0C1\x00"}, {28, "\x04\x03\x02\x01\x00\x07test2\x00"}, {48, " 1/14\x00\xa4\xe5\x00"}, {124, "\x08"}} {
		if !bytes.HasPrefix(got[field.at:], []byte(field.want)) {
			t.Errorf("at %d: %q, want %q", field.at, got[field.at:], field.want)
		}
	}
	a.Owner = "a name that is too long"
	if _, err := a.header(0); err == nil {
		t.Error("a name that does not fit was accepted")
	}
}
