package main

import (
	"strings"

	"github.com/go-viper/encoding/ini"
	"github.com/spf13/viper"
)

var viperTexts = []string{
	"",
	"[a]",
	"[a]\nk=v",
	"[a]\r\nk = v\r\nl = w\r\n",
	"\xef\xbb\xbf[a]\nk = bom",
	"[Mixed:Case]\nKeyName = Value",
	"k = top level\n[DEFAULT]\nl = m",
	"[a]\nk = 1\nk = 2\nK = 3",
	"[a]\nk = 1\n[b]\nk = 2\n[a]\nl = 3",
	"[a] # comment\nk = v",
	"[a]\n# comment\n; comment\n  # indented\nk = v # comment",
	"[a]\nk = v ; comment\nl = v#comment\nm = v;comment\nn = #only\no =   # only",
	"[a]\nk = http://x/y?z=1&w=2\nl: colon\nm : a=b",
	"[a]\nk =\nl=\nm = \" \"\nn = \"\"",
	"[a]\nk = \"quoted\"\nl = 'single'\nm = \"a\"b\"\nn = \"open\no = 'a\"\np = \"x # y\"",
	"[a]\nk = `back # tick`\nl = `a`b`\nm = `two\nlines`\nn = after",
	"[a]\nk = \"\"\"three # quotes\"\"\"\nl = \"\"\"first\nsecond\n\"\"\"\nm = after",
	"[a]\nk = `never closed\nl = 1",
	"[a]\nk = one \\\n  two \\\n  three\nl = next",
	"[a]\nk = one \\\n\nl = next",
	"[a]\nk = path\\\\\nl = next",
	"[a]\n\"quoted key\" = 1\n`back key` = 2\n\"\"\"triple key\"\"\" = 3",
	"[a]\n- = auto\n- = second\n[b]\n- = third",
	"[a]\nbase = /srv\nk = %(base)s/x\nl = %(k)s/y\nm = %(missing)s\nn = %()s %(base)d",
	"base = top\n[a]\nk = %(base)s\n[a.b]\nl = %(k)s\nk2 = %(l)s-%(l)s",
	"[a]\nk = 100% %% %(",
	"[a]\nno delimiter",
	"[a]\n= no key",
	"[a\nk = v",
	"[]\nk = v",
	"[a]\n\"open key = v",
	"[a]\ni = 1\nneg = -5\nplus = +5\nhex = 0x1f\noct = 010\noct2 = 0o17\nbin = 0b11\nunder = 1_000",
	"[a]\ni = 1.9\nj = .5\nk = -1.5\nl = 1.0.0\nm = 1e3\nn = 9223372036854775807\no = 9223372036854775808\np = abc\nq = 12abc\nr = 0.0",
	"[a]\nb1 = true\nb2 = True\nb3 = T\nb4 = 1\nb5 = yes\nb6 = on\nb7 = false\nb8 = tRUE\nb9 = 0",
	"[a]\nk = 中文 # 註解\n鍵 = 值",
	"[a]\nk = \xa4\xa4 bytes",
	"[a]\n   k   =    v    ",
	"[ a ]\nk = v",
	"[a]b]\nk = v",
}

type viperValue struct {
	String  string  `json:"string"`
	Bool    bool    `json:"bool"`
	Int     int     `json:"int"`
	Int64   int64   `json:"int64"`
	Float64 float64 `json:"float64"`
}

type viperCase struct {
	Text   []byte                `json:"text"`
	Error  string                `json:"error"`
	Values map[string]viperValue `json:"values"`
}

func readViperCases() (cases []viperCase) {
	for _, text := range viperTexts {
		registry := viper.NewCodecRegistry()
		if err := registry.RegisterCodec("ini", ini.Codec{}); err != nil {
			panic(err)
		}
		v := viper.NewWithOptions(viper.WithCodecRegistry(registry))
		v.SetConfigType("ini")
		err := v.ReadConfig(strings.NewReader(text))
		values := map[string]viperValue{}
		for _, key := range v.AllKeys() {
			values[key] = viperValue{
				String:  v.GetString(key),
				Bool:    v.GetBool(key),
				Int:     v.GetInt(key),
				Int64:   v.GetInt64(key),
				Float64: v.GetFloat64(key),
			}
		}
		cases = append(cases, viperCase{Text: []byte(text), Error: errorText(err), Values: values})
	}
	return cases
}
