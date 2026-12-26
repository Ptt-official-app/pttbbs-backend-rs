// Command gen writes a Go file that returns every variable of the config files of some packages.
//
//	gen <name>=<import path>=<directory>...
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
	imports, body := "", ""
	for i, arg := range os.Args[1:] {
		parts := strings.SplitN(arg, "=", 3)
		name, importPath, dir := parts[0], parts[1], parts[2]
		alias := fmt.Sprintf("pkg%d", i)
		imports += fmt.Sprintf("\t%s %q\n", alias, importPath)
		body += fmt.Sprintf("\t{%q, %s.InitConfig, func() map[string]any {\n\t\treturn map[string]any{\n", name, alias)
		for _, variable := range configVars(dir) {
			body += fmt.Sprintf("\t\t\t%q: %s.%s,\n", variable, alias, variable)
		}
		body += "\t\t}\n\t}},\n"
	}
	fmt.Printf("package main\n\nimport (\n%s)\n\nvar packages = []configPackage{\n%s}\n", imports, body)
}

func configVars(dir string) (names []string) {
	for _, filename := range []string{"00-config.go", "config.go"} {
		file, err := parser.ParseFile(token.NewFileSet(), filepath.Join(dir, filename), nil, 0)
		if os.IsNotExist(err) {
			continue
		}
		if err != nil {
			panic(err)
		}
		for _, decl := range file.Decls {
			if gen, ok := decl.(*ast.GenDecl); ok && gen.Tok == token.VAR {
				for _, spec := range gen.Specs {
					for _, name := range spec.(*ast.ValueSpec).Names {
						if name.IsExported() {
							names = append(names, name.Name)
						}
					}
				}
			}
		}
	}
	return names
}
