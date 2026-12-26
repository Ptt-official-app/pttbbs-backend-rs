// Package tests holds the types whose encoding is exported for src/gocompat/tests/types.rs.
// The package name appears in error messages, so it matches the Rust module name.
package tests

import (
	"strconv"
	"time"

	"github.com/zitadel/oidc/v3/pkg/oidc"
	"github.com/zitadel/oidc/v3/pkg/op"
	"golang.org/x/text/language"
)

type Number int64

type Name string

type Status uint8

func (s Status) String() string { return "status-" + strconv.Itoa(int(s)) }

type Inner struct {
	A int     `json:"a" bson:"a" url:"a" form:"a"`
	B *string `json:"b,omitempty" bson:"b,omitempty" url:"b,omitempty" form:"b"`
}

type Scalars struct {
	Bool    bool    `json:"bool" bson:"bool" url:"bool" form:"bool" uri:"bool"`
	Int     int     `json:"int" bson:"int" url:"int" form:"int" uri:"int"`
	Int8    int8    `json:"int8" bson:"int8" url:"int8" form:"int8" uri:"int8"`
	Int16   int16   `json:"int16" bson:"int16" url:"int16" form:"int16" uri:"int16"`
	Int32   int32   `json:"int32" bson:"int32" url:"int32" form:"int32" uri:"int32"`
	Int64   int64   `json:"int64" bson:"int64" url:"int64" form:"int64" uri:"int64"`
	Uint    uint    `json:"uint" bson:"uint" url:"uint" form:"uint" uri:"uint"`
	Uint8   uint8   `json:"uint8" bson:"uint8" url:"uint8" form:"uint8" uri:"uint8"`
	Uint16  uint16  `json:"uint16" bson:"uint16" url:"uint16" form:"uint16" uri:"uint16"`
	Uint32  uint32  `json:"uint32" bson:"uint32" url:"uint32" form:"uint32" uri:"uint32"`
	Uint64  uint64  `json:"uint64" bson:"uint64" url:"uint64" form:"uint64" uri:"uint64"`
	Float32 float32 `json:"float32" bson:"float32" url:"float32" form:"float32" uri:"float32"`
	Float64 float64 `json:"float64" bson:"float64" url:"float64" form:"float64" uri:"float64"`
	String  string  `json:"string" bson:"string" url:"string" form:"string" uri:"string"`
	Number  Number  `json:"number" bson:"number" url:"number" form:"number" uri:"number"`
	Name    Name    `json:"name" bson:"name" url:"name" form:"name" uri:"name"`
	Status  Status  `json:"status" bson:"status" url:"status" form:"status" uri:"status"`
}

type Optional struct {
	Bool     bool            `json:"bool,omitempty" bson:"bool,omitempty" url:"bool,omitempty"`
	Int      int             `json:"int,omitempty" bson:"int,omitempty" url:"int,omitempty"`
	Uint8    uint8           `json:"uint8,omitempty" bson:"uint8,omitempty" url:"uint8,omitempty"`
	Float64  float64         `json:"float64,omitempty" bson:"float64,omitempty" url:"float64,omitempty"`
	String   string          `json:"string,omitempty" bson:"string,omitempty" url:"string,omitempty"`
	Name     Name            `json:"name,omitempty" bson:"name,omitempty" url:"name,omitempty"`
	Items    []int           `json:"items,omitempty" bson:"items,omitempty" url:"items,omitempty"`
	Bytes    []byte          `json:"bytes,omitempty" bson:"bytes,omitempty" url:"-"`
	Pointer  *int            `json:"pointer,omitempty" bson:"pointer,omitempty" url:"pointer,omitempty"`
	Inner    Inner           `json:"inner,omitempty" bson:"inner,omitempty" url:"inner,omitempty"`
	InnerPtr *Inner          `json:"inner_ptr,omitempty" bson:"inner_ptr,omitempty" url:"inner_ptr,omitempty"`
	Time     time.Time       `json:"time,omitempty" bson:"time,omitempty" url:"time,omitempty"`
	Flags    map[string]bool `json:"flags,omitempty" bson:"flags,omitempty" url:"-"`
	Any      any             `json:"any,omitempty" bson:"any,omitempty" url:"-"`
}

type Nested struct {
	Items    []*Inner       `json:"items" bson:"items" url:"-"`
	Values   []Inner        `json:"values" bson:"values" url:"-"`
	Matrix   [][]*Inner     `json:"matrix" bson:"matrix" url:"-"`
	Inner    Inner          `json:"inner" bson:"inner" url:"inner"`
	InnerPtr *Inner         `json:"inner_ptr" bson:"inner_ptr" url:"inner_ptr"`
	Names    []Name         `json:"names" bson:"names" url:"names"`
	Statuses []*Status      `json:"statuses" bson:"statuses" url:"-"`
	Flags    map[Name]bool  `json:"flags" bson:"flags" url:"-"`
	Counts   map[string]int `json:"counts" bson:"counts" url:"-"`
	Bytes    []byte         `json:"bytes" bson:"bytes" url:"-"`
	Time     time.Time      `json:"time" bson:"time" url:"time"`
	Duration time.Duration  `json:"duration" bson:"duration" url:"-"`
	Any      any            `json:"any" bson:"any" url:"-"`
}

type NoTags struct {
	ClientID string
	Hidden   string `json:"-" bson:"-" url:"-" form:"-"`
	Dash     string `json:"-," bson:"dash" form:"dash"`
	Kk       int
	Ss       int
	NanoTS   int64
}

type Required struct {
	ClientID string   `json:"client_id" form:"client_id" uri:"client_id" binding:"required"`
	Bid      Number   `json:"bid" form:"bid" uri:"bid" binding:"required"`
	Pointer  *bool    `json:"pointer" form:"pointer" uri:"pointer" binding:"required"`
	Names    []string `json:"names" form:"names" uri:"names" binding:"required"`
	Optional string   `json:"optional" form:"optional" uri:"optional"`
}

type RequiredOuter struct {
	Inner Required  `json:"inner" binding:"required"`
	Ptr   *Required `json:"ptr"`
}

type Defaults struct {
	Limit   int      `json:"limit" form:"limit,default=10" url:"limit"`
	Desc    bool     `json:"desc" form:"desc,default=true" url:"desc"`
	Start   string   `json:"start" form:"start_idx,omitempty" url:"start_idx,omitempty"`
	Names   []string `json:"names" form:"names,default=a;b" url:"names,omitempty"`
	Numbers []int    `json:"numbers" form:"numbers"`
	Pointer *int     `json:"pointer" form:"pointer"`
	Plain   string
	Inner   Inner  `json:"inner"`
	Ptr     *Inner `json:"ptr"`
	Time    time.Time
}

type Oidc struct {
	Challenge *oidc.CodeChallenge  `json:"challenges" bson:"challenges" url:"-"`
	Mode      oidc.ResponseMode    `json:"mode" bson:"mode" url:"-"`
	Type      oidc.ResponseType    `json:"type" bson:"type" url:"-"`
	Grants    []oidc.GrantType     `json:"grants" bson:"grants" url:"-"`
	Locale    language.Tag         `json:"locale" bson:"locale" url:"-"`
	Locales   []language.Tag       `json:"locales" bson:"locales" url:"-"`
	App       op.ApplicationType   `json:"-" bson:"app" url:"-"`
	Token     op.AccessTokenType   `json:"-" bson:"token" url:"-"`
	Apps      []op.ApplicationType `json:"-" bson:"apps" url:"-"`
}

var newValue = map[string]func() any{
	"Oidc":          func() any { return &Oidc{} },
	"Inner":         func() any { return &Inner{} },
	"Scalars":       func() any { return &Scalars{} },
	"Optional":      func() any { return &Optional{} },
	"Nested":        func() any { return &Nested{} },
	"NoTags":        func() any { return &NoTags{} },
	"Required":      func() any { return &Required{} },
	"RequiredOuter": func() any { return &RequiredOuter{} },
	"Defaults":      func() any { return &Defaults{} },
	"Ints":          func() any { return new([]int) },
	"Any":           func() any { return new(any) },
	"String":        func() any { return new(string) },
	"Float64":       func() any { return new(float64) },
	"Float32":       func() any { return new(float32) },
}
