// Command gocompat prints how Go encodes, decodes and binds the values in tests/cases.go.
package main

import (
	"os"

	"github.com/Ptt-official-app/pttbbs-backend/rustfixtures/gocompat/tests"
)

func main() {
	if _, err := os.Stdout.Write(tests.Export()); err != nil {
		panic(err)
	}
}
