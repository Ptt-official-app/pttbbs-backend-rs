// Command gen writes a Go test file that names the package variables test* of the api tests.
//
//	gen <api directory>
package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"path/filepath"
	"strings"
)

func main() {
	filenames, err := filepath.Glob(filepath.Join(os.Args[1], "test*_test.go"))
	if err != nil {
		panic(err)
	}
	fmt.Print("package api\n\nvar rustVars = map[string]any{\n")
	for _, filename := range filenames {
		file, err := parser.ParseFile(token.NewFileSet(), filename, nil, 0)
		if err != nil {
			panic(err)
		}
		for _, name := range testVars(file) {
			fmt.Printf("\t%q: &%s,\n", name, name)
		}
	}
	fmt.Print("}\n")
}

func testVars(file *ast.File) (names []string) {
	for _, decl := range file.Decls {
		gen, ok := decl.(*ast.GenDecl)
		if !ok || gen.Tok != token.VAR {
			continue
		}
		for _, spec := range gen.Specs {
			for _, name := range spec.(*ast.ValueSpec).Names {
				if strings.HasPrefix(name.Name, "test") {
					names = append(names, name.Name)
				}
			}
		}
	}
	return names
}
