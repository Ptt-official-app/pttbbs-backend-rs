package api

import (
	"crypto/rand"
	"crypto/rsa"
	"fmt"
	"math"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
	"github.com/stretchr/testify/require"
)

type rustCSRFTokenCase struct {
	Name    string `json:"name"`
	Token   string `json:"token"`
	IsValid bool   `json:"is_valid"`
}

type rustCookieCase struct {
	Name     string   `json:"name"`
	Value    string   `json:"value"`
	Expire   int64    `json:"expire"`
	HTTPOnly bool     `json:"http_only"`
	IsRemove bool     `json:"is_remove"`
	Headers  []string `json:"headers"`
}

type rustCooldownCase struct {
	NanoTS int64  `json:"nano_ts"`
	Text   string `json:"text"`
}

type rustFormatCase struct {
	Format string `json:"format"`
	Number int64  `json:"number"`
	Text   string `json:"text"`
}

func rustCSRFTokenCases(t *testing.T) (cases []*rustCSRFTokenCase) {
	add := func(name string, method jwt.SigningMethod, claims jwt.Claims, key any) {
		token, err := jwt.NewWithClaims(method, claims).SignedString(key)
		require.NoError(t, err)
		cases = append(cases, &rustCSRFTokenCase{Name: name, Token: token})
	}
	const future = 10597222340
	secret := types.CSRF_SECRET
	for _, exp := range []any{future, 1, 0, -1, future + 0.5, 1e300, -1e300, "10597222340", nil, true, []int{future}, map[string]int{}} {
		add(fmt.Sprintf("exp %v", exp), jwt.SigningMethodHS256, jwt.MapClaims{"exp": exp}, secret)
	}
	valid := jwt.MapClaims{"exp": future}
	add("no exp", jwt.SigningMethodHS256, jwt.MapClaims{"sub": "a"}, secret)
	add("not before the future", jwt.SigningMethodHS256, jwt.MapClaims{"exp": future, "nbf": future}, secret)
	add("issued in the future", jwt.SigningMethodHS256, jwt.MapClaims{"exp": future, "iat": future}, secret)
	add("HS384", jwt.SigningMethodHS384, valid, secret)
	add("HS512", jwt.SigningMethodHS512, valid, secret)
	add("none", jwt.SigningMethodNone, valid, jwt.UnsafeAllowNoneSignatureType)
	add("another secret", jwt.SigningMethodHS256, valid, []byte("another secret"))
	add("no secret", jwt.SigningMethodHS256, valid, []byte{})
	key, err := rsa.GenerateKey(rand.Reader, 2048)
	require.NoError(t, err)
	add("RS256", jwt.SigningMethodRS256, valid, key)

	parts := strings.Split(cases[0].Token, ".")
	for name, token := range map[string]string{
		"empty": "", "a dot": ".", "dots": "..", "text": "x", "no signature": parts[0] + "." + parts[1], "empty signature": parts[0] + "." + parts[1] + ".",
		"padded": cases[0].Token + "=", "blank": " " + cases[0].Token, "bearer": "Bearer " + cases[0].Token, "four parts": cases[0].Token + ".x",
		"other claims": parts[0] + "." + strings.Split(cases[1].Token, ".")[1] + "." + parts[2],
	} {
		cases = append(cases, &rustCSRFTokenCase{Name: name, Token: token})
	}
	for _, each := range cases {
		each.IsValid = isValidCSRFToken(each.Token)
	}
	return cases
}

func rustCookieCases() (cases []*rustCookieCase) {
	add := func(each *rustCookieCase) {
		recorder := httptest.NewRecorder()
		c, _ := gin.CreateTestContext(recorder)
		if each.IsRemove {
			removeCookie(c, each.Name, each.HTTPOnly)
		} else {
			setCookie(c, each.Name, each.Value, time.Duration(each.Expire), each.HTTPOnly)
		}
		each.Headers = append([]string{}, recorder.Header()["Set-Cookie"]...)
		cases = append(cases, each)
	}
	for _, value := range []string{"", "a", "a b", "a+b", "a;b,c", `"quoted"`, "中文", "%41", "a\nb", "~-_.!*'()", "x=y&z"} {
		add(&rustCookieCase{Name: "token", Value: value, Expire: int64(time.Hour), HTTPOnly: true})
	}
	for _, expire := range []time.Duration{0, 1, time.Second - 1, time.Second, 1500 * time.Millisecond, -1, -time.Second, 365 * 24 * time.Hour, math.MaxInt64} {
		for _, httpOnly := range []bool{true, false} {
			add(&rustCookieCase{Name: "token", Value: "a", Expire: int64(expire), HTTPOnly: httpOnly})
		}
	}
	for _, name := range []string{"csrftoken", "a b", "", "a;b", "中"} {
		add(&rustCookieCase{Name: name, Value: "a", Expire: int64(time.Hour)})
		add(&rustCookieCase{Name: name, IsRemove: true, HTTPOnly: true})
		add(&rustCookieCase{Name: name, IsRemove: true})
	}
	return cases
}

// TestRustUtils writes the results of small functions.
func TestRustUtils(t *testing.T) {
	rustSetup(t)
	defer rustTeardown(t)

	writeRustJSON(t, "csrf_tokens.json", rustCSRFTokenCases(t))
	writeRustJSON(t, "cookies.json", rustCookieCases())

	statusTexts := make([]string, 1000)
	for code := range statusTexts {
		statusTexts[code] = http.StatusText(code)
	}
	writeRustJSON(t, "status_texts.json", [][]string{statusTexts})

	cooldowns := []*rustCooldownCase{}
	for _, each := range []time.Duration{0, 1, time.Second, 59*time.Second + 999*time.Millisecond, time.Minute, 61 * time.Second, 10 * time.Minute, 100*time.Hour + 5*time.Second} {
		text := ErrBoardCooldown(types.NanoTS(each)).Error()
		cooldowns = append(cooldowns, &rustCooldownCase{NanoTS: int64(each), Text: text})
	}
	writeRustJSON(t, "cooldowns.json", cooldowns)

	formats := []*rustFormatCase{}
	for _, format := range []string{"%06d", "%d", "%6d", "%03d", "a%04db", "%0d", "%00d", "%1d"} {
		for _, number := range []int64{0, 7, 1234, 999999, 1000000} {
			formats = append(formats, &rustFormatCase{Format: format, Number: number, Text: fmt.Sprintf(format, number)})
		}
	}
	writeRustJSON(t, "formats.json", formats)
}
