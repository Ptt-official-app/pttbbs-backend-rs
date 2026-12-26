package env

import (
	"bytes"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/go-pttbbs/types"
	"golang.org/x/text/encoding/traditionalchinese"
)

// article is an additional one for the board of the example, in the form that PttBBS writes.
type article struct {
	Filename  string    `json:"filename"`
	Modified  int64     `json:"modified"`
	Owner     string    `json:"owner"`
	Date      string    `json:"date"`
	Title     string    `json:"title"`
	Recommend int8      `json:"recommend"`
	Bottom    bool      `json:"bottom"`
	Lines     []string  `json:"lines"`
	Comments  []comment `json:"comments"`
}

// comment is either a line as it is, or the parts of a push, a boo or an arrow.
type comment struct {
	Line string `json:"line"`

	Kind string `json:"kind"`
	By   string `json:"by"`
	Text string `json:"text"`
	IP   string `json:"ip"`
	At   string `json:"at"`
}

// commentColumns is the room for the author and the text of a comment.
const commentColumns = 58

var commentColors = map[string]string{"推": "1;37", "噓": "1;31", "→": "1;31"}

func (c comment) big5() ([]byte, error) {
	if c.Line != "" {
		return big5(c.Line)
	}
	color, known := commentColors[c.Kind]
	if !known {
		return nil, fmt.Errorf("unknown kind of comment %q", c.Kind)
	}
	text, err := big5(c.Text)
	if err != nil {
		return nil, err
	}
	kind, err := big5(c.Kind)
	if err != nil {
		return nil, err
	}
	padding := strings.Repeat(" ", max(0, commentColumns-len(c.By)-len(text)))
	at := c.At
	if c.IP != "" {
		at = c.IP + " " + at
	}
	return fmt.Appendf(nil, "\x1b[%sm%s \x1b[33m%s\x1b[m\x1b[33m: %s%s\x1b[m %s", color, kind, c.By, text, padding, at), nil
}

func big5(text string) ([]byte, error) {
	return traditionalchinese.Big5.NewEncoder().Bytes([]byte(text))
}

func (a article) content() ([]byte, error) {
	var out bytes.Buffer
	for _, line := range a.Lines {
		encoded, err := big5(line)
		if err != nil {
			return nil, fmt.Errorf("%s: %q: %w", a.Filename, line, err)
		}
		out.Write(append(encoded, '\n'))
	}
	for _, c := range a.Comments {
		encoded, err := c.big5()
		if err != nil {
			return nil, fmt.Errorf("%s: %+v: %w", a.Filename, c, err)
		}
		out.Write(append(encoded, '\n'))
	}
	return out.Bytes(), nil
}

// header is the record of the article in the list of the board.
func (a article) header(mode ptttype.FileMode) ([]byte, error) {
	header := ptttype.FileHeaderRaw{Modified: types.Time4(a.Modified), Recommend: a.Recommend, Filemode: mode}
	title, err := big5(a.Title)
	if err != nil {
		return nil, err
	}
	for _, field := range []struct {
		to   []byte
		from string
	}{
		{header.Filename[:], a.Filename},
		{header.Owner[:], a.Owner},
		{header.Date[:], a.Date},
		{header.Title[:], string(title)},
	} {
		if len(field.from) >= len(field.to) {
			return nil, fmt.Errorf("%s: %q is too long", a.Filename, field.from)
		}
		copy(field.to, field.from)
	}
	var out bytes.Buffer
	err = binary.Write(&out, binary.LittleEndian, header)
	return out.Bytes(), err
}

// archiveDirectory is one in the archive (man) of the board. Its file holds the record of it.
var archiveDirectory = article{Filename: "D.1673701200.A.0D1", Modified: 1673701200, Owner: "test2", Date: " 1/14", Title: "◆ 精華區的目錄"}

// writeArticles writes the files for docker/bbs.sh to put into the board.
func (r *Run) writeArticles() error {
	text, err := os.ReadFile(filepath.Join(r.paths.Tool, "articles.json"))
	if err != nil {
		return err
	}
	var articles []article
	if err := json.Unmarshal(text, &articles); err != nil {
		return fmt.Errorf("articles.json: %w", err)
	}
	var list, bottom []byte
	for _, a := range articles {
		content, err := a.content()
		if err != nil {
			return err
		}
		if err := r.write("articles/"+a.Filename, content); err != nil {
			return err
		}
		// go-pttbbs tells the backend the time of the file.
		modified := time.Unix(a.Modified, 0)
		if err := os.Chtimes(filepath.Join(r.Directory, "articles", a.Filename), modified, modified); err != nil {
			return err
		}
		header, err := a.header(0)
		if err != nil {
			return err
		}
		list = append(list, header...)
		if a.Bottom {
			if header, err = a.header(ptttype.FILE_BOTTOM); err != nil {
				return err
			}
			bottom = append(bottom, header...)
		}
	}
	if err := r.write("articles/list", list); err != nil {
		return err
	}
	if err := r.write("articles/bottom", bottom); err != nil {
		return err
	}
	header, err := archiveDirectory.header(0)
	if err != nil {
		return err
	}
	return r.write("articles/"+archiveDirectory.Filename, header)
}
