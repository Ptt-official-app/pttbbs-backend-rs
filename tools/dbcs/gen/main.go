// Command gen writes a Go test file that gives access to the data of the dbcs tests: the package
// variables test* by the name of their file, and the tables of the test functions in
// tableFilenames.
//
//	gen <dbcs directory>
package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/printer"
	"go/token"
	"os"
	"path/filepath"
	"strings"
)

// The files whose tables are too long to copy.
var tableFilenames = []string{"comment_test.go", "dbcs_test.go", "dbcs_utf8_test.go", "edit_distance_test.go"}

// Their tables only consist of variables that are exported already.
var testsWithoutTable = map[string]bool{"Test_dbcsToBig5": true, "Test_big5ToUtf8": true}

func main() {
	dir := os.Args[1]
	filenames, err := filepath.Glob(filepath.Join(dir, "test*_test.go"))
	if err != nil {
		panic(err)
	}
	fmt.Print("package dbcs\n\n")
	fmt.Print("import (\n")
	fmt.Print("\t\"github.com/Ptt-official-app/go-pttbbs/bbs\"\n")
	fmt.Print("\t\"github.com/Ptt-official-app/go-pttbbs/ptttype\"\n")
	fmt.Print("\t\"github.com/Ptt-official-app/pttbbs-backend/schema\"\n")
	fmt.Print("\t\"github.com/Ptt-official-app/pttbbs-backend/types\"\n")
	fmt.Print(")\n\n")

	fmt.Print("var rustFixtures = map[string]map[string]any{\n")
	for _, filename := range filenames {
		names := testVars(filename)
		if len(names) == 0 {
			continue
		}
		fmt.Printf("\t%q: {\n", strings.TrimSuffix(filepath.Base(filename), "_test.go"))
		for _, name := range names {
			fmt.Printf("\t\t%q: &%s,\n", name, name)
		}
		fmt.Print("\t},\n")
	}
	fmt.Print("}\n\nvar rustTables = map[string]func() any{\n")
	for _, filename := range tableFilenames {
		printTables(filepath.Join(dir, filename))
	}
	fmt.Print("}\n")
}

func parse(filename string) (*token.FileSet, *ast.File) {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, filename, nil, 0)
	if err != nil {
		panic(err)
	}
	return fset, file
}

func testVars(filename string) (names []string) {
	_, file := parse(filename)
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

// printTables prints each test function up to its table, which it returns.
func printTables(filename string) {
	fset, file := parse(filename)
	for _, decl := range file.Decls {
		test, ok := decl.(*ast.FuncDecl)
		if !ok || !strings.HasPrefix(test.Name.Name, "Test") || testsWithoutTable[test.Name.Name] {
			continue
		}
		stmts := []ast.Stmt{}
		for _, stmt := range test.Body.List {
			switch stmt := stmt.(type) {
			case *ast.ExprStmt, *ast.DeferStmt, *ast.RangeStmt:
				continue
			case *ast.DeclStmt:
				if stmt.Decl.(*ast.GenDecl).Tok == token.VAR {
					continue
				}
			}
			stmts = append(stmts, stmt)
		}
		stmts = append(stmts, &ast.ReturnStmt{Results: []ast.Expr{ast.NewIdent("tests")}})
		fmt.Printf("\t%q: func() any ", test.Name.Name)
		if err := printer.Fprint(os.Stdout, fset, &ast.BlockStmt{List: stmts}); err != nil {
			panic(err)
		}
		fmt.Print(",\n")
	}
}
