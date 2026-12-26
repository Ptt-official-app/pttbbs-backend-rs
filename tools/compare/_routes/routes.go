package main

import (
	"encoding/json"
	"fmt"
	"os"

	"github.com/Ptt-official-app/pttbbs-backend/types"
	"github.com/gin-gonic/gin"
)

// This file is put into the main package of the Go backend by a build overlay. It prints the
// routes and ends the program before main opens any connection.
func init() {
	allGuest, asked := os.LookupEnv("COMPARE_ROUTES_ALL_GUEST")
	if !asked {
		return
	}
	types.IS_ALL_GUEST = allGuest == "true"
	gin.SetMode(gin.ReleaseMode)
	router, err := initGin()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	type route struct {
		Method string `json:"method"`
		Path   string `json:"path"`
	}
	routes := []route{}
	for _, info := range router.Routes() {
		routes = append(routes, route{info.Method, info.Path})
	}
	if err := json.NewEncoder(os.Stdout).Encode(routes); err != nil {
		os.Exit(1)
	}
	os.Exit(0)
}
