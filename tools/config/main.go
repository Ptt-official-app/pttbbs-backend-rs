// Command config prints what the Go version loads from config files.
//
//	config load <ini>   the variables of every package after InitConfig
//	config viper        how viper reads the texts in viper.go
package main

import (
	"encoding/json"
	"os"

	"github.com/Ptt-official-app/pttbbs-backend/configutil"
)

type configPackage struct {
	name       string
	initConfig func() error
	vars       func() map[string]any
}

type packageResult struct {
	Error string         `json:"error"`
	Vars  map[string]any `json:"vars"`
}

func errorText(err error) string {
	if err == nil {
		return ""
	}
	return err.Error()
}

func load(filename string) any {
	if err := configutil.InitViper(filename); err != nil {
		panic(err)
	}
	results := map[string]packageResult{}
	for _, each := range packages {
		err := each.initConfig()
		results[each.name] = packageResult{Error: errorText(err), Vars: each.vars()}
	}
	return map[string]any{"ini": filename, "packages": results}
}

func main() {
	var result any
	if os.Args[1] == "load" {
		result = load(os.Args[2])
	} else {
		result = readViperCases()
	}
	encoder := json.NewEncoder(os.Stdout)
	encoder.SetIndent("", " ")
	if err := encoder.Encode(result); err != nil {
		panic(err)
	}
}
