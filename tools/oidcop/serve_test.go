package oidcop

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httputil"
	"os"
	"strconv"
	"testing"
	"time"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/Ptt-official-app/pttbbs-backend/zk"
	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/require"
)

// TestRustServe serves the OpenID provider, calls to its storage and the zk proxy until its
// standard input ends. The Rust version runs the same configuration on the same databases, see
// src/testutil/go_server.rs.
func TestRustServe(t *testing.T) {
	require.NoError(t, schema.ConnectRustSlot())
	types.EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION = 300 * time.Second
	types.ACCESS_TOKEN_EXPIRE_TS_DURATION = 1000 * time.Second
	types.REFRESH_TOKEN_EXPIRE_TS_DURATION = 2000 * time.Second
	types.OIDC_OP_ISSUER = "http://op.test"
	types.OIDC_OP_KEY = "test-only-op-key"
	types.OIDC_OP_KEY_ID = "test-only-op-key-id"
	types.OIDC_OP_POST_LOGOUT_URL = "http://op.test/bye"
	types.OIDC_OP_SIGNING_KEY_FILE = os.Getenv("RUST_SIGNING_KEY_FILE")

	gin.SetMode(gin.ReleaseMode)
	router := gin.New()
	router.Use(gin.Recovery())
	require.NoError(t, InitGinRouter(router))
	router.POST("/rust/call", serveRustCall)

	addresses := []string{serveRust(t, router)}
	types.ZK_PREFIX = os.Getenv("RUST_ZK_PREFIX")
	timeout, err := strconv.Atoi(os.Getenv("RUST_ZK_TIMEOUT"))
	require.NoError(t, err)
	types.ZK_RESPONSE_HEADER_TIMEOUT_TS = timeout
	for _, proxy := range []*httputil.ReverseProxy{zk.NewZKProxy(), zk.NewZKLinkVerifyProxy()} {
		addresses = append(addresses, serveRust(t, zkRustRouter(proxy)))
	}

	text, err := json.Marshal(addresses)
	require.NoError(t, err)
	fmt.Printf("SERVING %s\n", text)
	_, _ = io.Copy(io.Discard, os.Stdin)
}

func serveRust(t *testing.T, handler http.Handler) (address string) {
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	require.NoError(t, err)
	go func() { _ = http.Serve(listener, handler) }()
	return listener.Addr().String()
}

// zkRustRouter takes the user from the query, where api.ZKProxyWrapper takes it from the token.
func zkRustRouter(proxy *httputil.ReverseProxy) http.Handler {
	router := gin.New()
	router.Use(gin.Recovery())
	router.NoRoute(func(c *gin.Context) {
		c.Status(http.StatusOK)
		userID, ok := c.GetQuery("rust_user")
		if ok {
			//nolint:staticcheck // the key of the backend
			ctx := context.WithValue(c.Request.Context(), types.ZK_USER_ID_KEY, bbs.UUserID(userID))
			c.Request = c.Request.WithContext(ctx)
		}
		proxy.ServeHTTP(c.Writer, c.Request)
	})
	return router
}
