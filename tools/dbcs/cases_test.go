package dbcs

import (
	"bufio"
	"bytes"
	"crypto/md5"
	"fmt"
	"math/rand/v2"
	"os"
	"strconv"
	"testing"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"go.mongodb.org/mongo-driver/bson"
)

// rustFunction is a function whose results are compared with those of the Rust version.
type rustFunction struct {
	name string
	args func(r randomInput) []any
	call func(args []any) []any
}

func bytesArg(f func(text []byte) []any) func([]any) []any {
	return func(args []any) []any { return f(args[0].([]byte)) }
}

func stringArg(f func(text string) []any) func([]any) []any {
	return func(args []any) []any { return f(args[0].(string)) }
}

func big5Args(r randomInput) []any     { return []any{r.big5()} }
func utf8Args(r randomInput) []any     { return []any{r.utf8()} }
func utf8LineArgs(r randomInput) []any { return []any{r.line(r.utf8())} }
func big5LineArgs(r randomInput) []any {
	return []any{[]byte(r.line(pick(r, r.big5Line(), string(r.big5()))))}
}

// afterMark returns a line of a comment without some of its start.
func afterMark(r randomInput) []any {
	line := r.line(r.big5Line())
	if r.IntN(3) == 0 {
		line = r.line(string(r.big5()))
	}
	return []any{[]byte(line[min(len(line), pick(r, 0, 9, 13, 15, 17, 27, r.IntN(60))):])}
}

var rustFunctions = []rustFunction{
	{"ParseContent", func(r randomInput) []any {
		content := r.big5()
		article, _, _ := splitArticleSignatureCommentsDBCS(content)
		return []any{content, pick(r, "", "x", "x", Md5sum(article))}
	}, func(args []any) []any {
		content, prefix, contentMD5, ip, host, bbs, signatureMD5, signature, comments := ParseContent(args[0].([]byte), args[1].(string))
		return []any{content, prefix, contentMD5, ip, host, bbs, signatureMD5, signature, comments}
	}},
	{"ParseContentStr", func(r randomInput) []any {
		content := r.utf8()
		return []any{content, pick(r, "", "x", "x", Md5sum([]byte(content))), r.IntN(4) != 0}
	}, func(args []any) []any {
		content, prefix, contentMD5, ip, host, bbs, signatureMD5, signature, comments := ParseContentStr(args[0].(string), args[1].(string), args[2].(bool))
		return []any{content, prefix, contentMD5, ip, host, bbs, signatureMD5, signature, comments}
	}},
	{"splitArticleSignatureCommentsDBCS", big5Args, bytesArg(func(text []byte) []any {
		article, signature, comments := splitArticleSignatureCommentsDBCS(text)
		return []any{string(article), signature, comments}
	})},
	{"splitArticleSignatureCommentsDBCSStr", utf8Args, stringArg(func(text string) []any {
		article, signature, comments := splitArticleSignatureCommentsDBCSStr(text)
		return []any{article, signature, comments}
	})},
	{"tryGetSimpleSignatureIdxes", big5Args, bytesArg(func(text []byte) []any { return []any{tryGetSimpleSignatureIdxes(text)} })},
	{"tryGetSimpleSignatureIdxesStr", utf8Args, stringArg(func(text string) []any { return []any{tryGetSimpleSignatureIdxesStr(text)} })},
	{"isSimpleSignatureWithFrom", func(r randomInput) []any {
		text := r.big5()
		if idxes := tryGetSimpleSignatureIdxes(text); len(idxes) > 0 {
			text = text[pick(r, idxes...):]
		}
		return []any{text}
	}, bytesArg(func(text []byte) []any {
		isValid, nBytes := isSimpleSignatureWithFrom(text)
		return []any{isValid, nBytes}
	})},
	{"isSimpleSignatureWithFromStr", func(r randomInput) []any {
		text := r.utf8()
		if idxes := tryGetSimpleSignatureIdxesStr(text); len(idxes) > 0 {
			text = text[pick(r, idxes...):]
		}
		return []any{text}
	}, stringArg(func(text string) []any {
		isValid, nBytes := isSimpleSignatureWithFromStr(text)
		return []any{isValid, nBytes}
	})},
	{"MatchComment", big5Args, bytesArg(func(text []byte) []any { return []any{MatchComment(text)} })},
	{"MatchCommentStr", utf8Args, stringArg(func(text string) []any { return []any{MatchCommentStr(text)} })},
	{"MatchCommentType", big5LineArgs, bytesArg(func(text []byte) []any {
		theType, rest := MatchCommentType(text)
		return []any{theType, string(rest)}
	})},
	{"MatchCommentTypeStr", func(r randomInput) []any { return []any{r.line(r.tokens(utf8Tokens, 6))} }, stringArg(func(text string) []any {
		theType, rest := MatchCommentTypeStr(text)
		return []any{theType, rest}
	})},
	{"dbcsToBig5", big5Args, bytesArg(func(text []byte) []any { return []any{dbcsToBig5(text)} })},
	{"dbcsToBig5PerLine", func(r randomInput) []any { return []any{big5LineArgs(r)[0], r.color()} }, func(args []any) []any {
		line, color := dbcsToBig5PerLine(args[0].([]byte), args[1].(types.Color))
		return []any{line, color}
	}},
	{"dbcsToBig5PurifyColor", big5Args, bytesArg(func(text []byte) []any { return []any{dbcsToBig5PurifyColor(text)} })},
	{"dbcsParseColor", func(r randomInput) []any {
		return []any{[]byte("\x1b" + r.tokens(commonTokens[len(commonTokens)-21:], 5))}
	}, bytesArg(func(text []byte) []any {
		color, nBytes := dbcsParseColor(text)
		return []any{color, nBytes}
	})},
	{"dbcsIntegrateColor", func(r randomInput) []any { return []any{r.color(), r.color()} }, func(args []any) []any {
		return []any{dbcsIntegrateColor(args[0].(types.Color), args[1].(types.Color))}
	}},
	{"dbcsToUtf8", utf8Args, stringArg(func(text string) []any { return []any{dbcsToUtf8(text)} })},
	{"dbcsToUtf8PerLine", func(r randomInput) []any { return []any{r.line(r.utf8()), r.color()} }, func(args []any) []any {
		line, color := dbcsToUtf8PerLine(args[0].(string), args[1].(types.Color))
		return []any{line, color}
	}},
	{"dbcsToUtf8PerLineIndexM", func(r randomInput) []any {
		text := r.tokens(utf8Tokens, 4)
		return []any{text, r.IntN(len(text) + 2)}
	}, func(args []any) []any { return []any{dbcsToUtf8PerLineIndexM(args[0].(string), args[1].(int))} }},
	{"dbcsToUtf8PerLineParseColor", func(r randomInput) []any {
		codes := ""
		for range r.IntN(6) {
			codes += pick(r, ";", "", ";;") + strconv.Itoa(pick(r, 0, 1, 5, r.IntN(160), 99+r.IntN(50)))
		}
		return []any{pick(r, "\x1b["+codes+"m", "\x1b["+codes+"m", r.tokens(commonTokens, 3)), r.color()}
	}, func(args []any) []any {
		color, isColor1, err := dbcsToUtf8PerLineParseColor(args[0].(string), args[1].(types.Color))
		return []any{color, isColor1, err != nil}
	}},
	{"dbcsToUtf8PerLineNextUtf8", utf8LineArgs, stringArg(func(text string) []any { return []any{dbcsToUtf8PerLineNextUtf8(text)} })},
	{"ParseComments", func(r randomInput) []any {
		comments := []byte(pick(r, r.comments(), r.comments(), string(r.big5())))
		all := comments
		switch r.IntN(6) {
		case 0, 1:
			all = append(bytes.Clone(comments), r.comments()...)
		case 2:
			all = comments[:r.IntN(len(comments)+1)]
		}
		return []any{comments, all}
	}, func(args []any) []any { return []any{ParseComments("testOwner", args[0].([]byte), args[1].([]byte))} }},
	{"parseComment", big5LineArgs, bytesArg(func(text []byte) []any { return []any{parseComment(text)} })},
	{"parseCommentEditIPCreateTime", afterMark, bytesArg(func(text []byte) []any {
		ip, host, theDate := parseCommentEditIPCreateTime(text)
		return []any{ip, host, theDate}
	})},
	{"parseCommentForwardContent", afterMark, bytesArg(func(text []byte) []any {
		content, rest := parseCommentForwardContent(text)
		return []any{string(content), string(rest)}
	})},
	{"parseCommentContent", afterMark, bytesArg(func(text []byte) []any {
		content, rest := parseCommentContent(text)
		return []any{string(content), string(rest)}
	})},
	{"parseCommentDefaultIPCreateTime", afterMark, bytesArg(func(text []byte) []any {
		ip, theDate := parseCommentDefaultIPCreateTime(text)
		return []any{ip, theDate}
	})},
	{"parseReply", func(r randomInput) []any { return []any{r.big5(), []byte(r.comments())} }, func(args []any) []any {
		return []any{parseReply(args[0].([]byte), args[1].([]byte), "testOwner")}
	}},
	{"parseReplyUserIPHost", func(r randomInput) []any { return []any{[]byte(r.comments())} }, bytesArg(func(text []byte) []any {
		userID, nanoTS, dateTime, ip, host := parseReplyUserIPHost(text)
		return []any{userID, nanoTS, dateTime, ip, host}
	})},
	{"splitFirstComments", func(r randomInput) []any { return []any{[]byte(r.comments() + pick(r, "", r.comments()))} }, bytesArg(func(text []byte) []any {
		firstComments, theRest := splitFirstComments(text)
		return []any{firstComments, theRest}
	})},
	{"parseSignatureIPHostBBS", func(r randomInput) []any {
		text := pick(r, "", "\n", "\n--\n", "--\n", "\r\n--\r\n") + "※ 發信站: " + pick(r, "", "批踢踢實業坊(ptt.cc)", "abc", r.tokens(utf8Tokens, 2)) +
			pick(r, "", ", 來自: 1.2.3.4", ", 來自: 1.2.3.4 (臺灣)", "\n◆ From: 1.2.3.4", "\n※ 轉錄者: abcd (1.2.3.4), 03/18", "\n※ 轉錄者: abcd (1.2.3.4 臺灣)", "\n※ 轉錄者: ") + r.tokens(utf8Tokens, 2)
		return []any{r.changed(text+pick(r, "", text), utf8Tokens)}
	}, stringArg(func(text string) []any {
		ip, host, bbs := parseSignatureIPHostBBS(dbcsToUtf8(text))
		return []any{ip, host, bbs}
	})},
	{"parseIPHostBBS0", func(r randomInput) []any {
		return []any{pick(r, "", " ") + pick(r, "1.2.3.4", "") + pick(r, " (", "(", ")") + pick(r, "臺灣", "") + pick(r, ")", "", " )", ")(") + r.tokens(utf8Tokens, 2)}
	}, stringArg(func(text string) []any {
		ip, host := parseIPHostBBS0(text)
		return []any{ip, host}
	})},
	{"parseContentPrefix", func(r randomInput) []any {
		return []any{r.changed("作者: abcd\n標題: x\n時間: x\n"+pick(r, "", "\n", "\x1b[m\n", "x\n")+r.tokens(utf8Tokens, 4), []string{"\n", "\x1b[1m", "作者: ", "標題: ", "時間: ", "x"})}
	}, stringArg(func(text string) []any {
		content, prefix := parseContentPrefix(dbcsToUtf8(text))
		return []any{content, prefix}
	})},
	{"Md5sum", big5Args, bytesArg(func(text []byte) []any { return []any{Md5sum(text)} })},
	{"Utf8ToDBCS", func(r randomInput) []any { return []any{r.runes()} }, func(args []any) []any {
		runes := args[0].([][]*types.Rune)
		dbcs := Utf8ToDBCS(runes)
		return []any{dbcs, runes}
	}},
	{"CommentUtf8ToDBCS", func(r randomInput) []any {
		content := r.runes()
		if r.IntN(8) == 0 {
			content = [][]*types.Rune{{{DBCS: MATCH_COMMENT_FORWARD_HIDDEN_BYTES}}}
		}
		return []any{&schema.Comment{
			TheType: ptttype.CommentType(r.IntN(9)), Owner: bbs.UUserID(pick(r, "abcd", "", "\xa4")), IP: pick(r, "", "1.2.3.4"), Host: pick(r, "", "臺灣", "\xa4"),
			Content: content, CreateTime: r.nanoTS(), DBCS: []byte("old"),
		}}
	}, func(args []any) []any {
		comment := args[0].(*schema.Comment)
		CommentUtf8ToDBCS(comment)
		return []any{comment}
	}},
	{"ParseContentBlocks", func(r randomInput) []any {
		return []any{make([][]*types.Rune, pick(r, 0, 1, 49, 50, 51, 99, 100, 101, r.IntN(300))), r.nanoTS()}
	}, func(args []any) []any {
		contentID, blocks := ParseContentBlocks("board", "article", args[0].([][]*types.Rune), "md5", args[1].(types.NanoTS))
		return []any{contentID, blocks}
	}},
	{"calcEDInfos", md5ListArgs, func(args []any) []any {
		return []any{edOps(calcEDInfos(args[0].([]*schema.Comment), args[1].([]*schema.CommentMD5)))}
	}},
	{"appendLinearSpaceEDInfos", md5ListArgs, func(args []any) []any {
		return []any{edOps(appendLinearSpaceEDInfos(nil, args[0].([]*schema.Comment), args[1].([]*schema.CommentMD5)))}
	}},
	{"CalcEDBlocks", func(r randomInput) []any { return append(md5ListArgs(r), r.nanoTS(), r.nanoTS()) }, func(args []any) []any {
		blocks, err := CalcEDBlocks(args[0].([]*schema.Comment), args[1].([]*schema.CommentMD5), args[2].(types.NanoTS), args[3].(types.NanoTS))
		return []any{blocks, err != nil}
	}},
	{"InferTimestamp", func(r randomInput) []any {
		blocks := []*EDBlock{}
		for range r.IntN(4) {
			blocks = append(blocks, r.edBlock())
		}
		createTime := r.nanoTS()
		if len(blocks) > 0 {
			createTime = blocks[0].StartNanoTS - types.NanoTS(pick(r, 0, 0, r.Int64N(4e16)))
		}
		return []any{blocks, r.IntN(2) == 0, r.IntN(2) == 0, createTime}
	}, func(args []any) []any {
		blocks := args[0].([]*EDBlock)
		nBlock := InferTimestamp(blocks, args[1].(bool), args[2].(bool), args[3].(types.NanoTS))
		return []any{nBlock, blocks}
	}},
	{"EDBlock.AlignEndNanoTS", func(r randomInput) []any { return []any{r.edBlock()} }, func(args []any) []any {
		block := args[0].(*EDBlock)
		block.AlignEndNanoTS()
		return []any{block}
	}},
	{"EDBlock.BackwardInferTS", func(r randomInput) []any {
		block := r.edBlock()
		return []any{block, r.IntN(len(block.NewComments) + 1), r.IntN(2) == 0}
	}, func(args []any) []any {
		block := args[0].(*EDBlock)
		block.BackwardInferTS(args[1].(int), args[2].(bool))
		return []any{block}
	}},
	{"forwardInferTSWithYear", dateArgs, func(args []any) []any {
		sortTime, createTime := forwardInferTSWithYear(args[0].(string), args[1].(int), args[2].(types.NanoTS))
		return []any{sortTime, createTime}
	}},
	{"backwardInferTSWithYear", dateArgs, func(args []any) []any {
		sortTime, createTime := backwardInferTSWithYear(args[0].(string), args[1].(int), args[2].(types.NanoTS))
		return []any{sortTime, createTime}
	}},
	{"inferTSWithYear", dateArgs, func(args []any) []any {
		nanoTS, theType := inferTSWithYear(args[0].(string), args[1].(int))
		return []any{nanoTS, uint8(theType)}
	}},
	{"forwardExceedingEndNanoTS", exceedingArgs, func(args []any) []any {
		return []any{forwardExceedingEndNanoTS(args[0].(int), args[1].(int), args[2].(types.NanoTS), args[3].(types.NanoTS))}
	}},
	{"backwardExceedingStartNanoTS", func(r randomInput) []any {
		args := exceedingArgs(r)
		return []any{args[0], args[1], args[3], args[2]}
	}, func(args []any) []any {
		return []any{backwardExceedingStartNanoTS(args[0].(int), args[1].(int), args[2].(types.NanoTS), args[3].(types.NanoTS))}
	}},
	{"IntegrateComments", func(r randomInput) []any {
		versions := []string{r.comments() + r.comments()}
		for range 2 {
			versions = append(versions, r.changed(versions[len(versions)-1]+r.comments(), big5Tokens))
		}
		start := types.NanoTS(1e18 + r.Int64N(8e17))
		articleID := bbs.ArticleID(strconv.FormatUint(r.Uint64(), 36))
		return []any{articleID, versions, start, start + types.NanoTS(r.Int64N(pick(r, int64(1e13), 1e17)))}
	}, func(args []any) []any {
		return storeVersions(args[0].(bbs.ArticleID), args[1].([]string), args[2].(types.NanoTS), args[3].(types.NanoTS))
	}},
}

func md5ListArgs(r randomInput) []any {
	newComments, origComments := r.md5Lists(pick(r, 3, 12, 40))
	return []any{newComments, origComments}
}

func dateArgs(r randomInput) []any {
	nanoTS := r.nanoTS()
	return []any{r.dateNear(nanoTS), nanoTS.ToTime().Year() + pick(r, 0, 0, 0, -1, 1), nanoTS}
}

func exceedingArgs(r randomInput) []any {
	nanoTS := r.nanoTS()
	idx := r.IntN(10)
	return []any{idx, idx + r.IntN(10), nanoTS, nanoTS + types.NanoTS(pick(r, 0, 1, 1000, 1001, 5000, -1, r.Int64N(1e10)))}
}

func edOps(edInfos []*EDInfo) []int {
	ops := []int{}
	for _, each := range edInfos {
		ops = append(ops, int(each.Op))
	}
	return ops
}

// storeVersions does to the database what the queue does when the comments of an article change,
// and returns everything that the functions return.
func storeVersions(article bbs.ArticleID, versions []string, createTime types.NanoTS, mtime types.NanoTS) (results []any) {
	const board = bbs.BBoardID("board")
	md5 := ""
	for idx, version := range versions {
		updateTime := types.NanoTS(2e18 + 10*idx)
		firstComments, firstMD5, theRest, err := ParseFirstComments(board, article, "testOwner", createTime, mtime, []byte(version), md5)
		results = append(results, firstComments, firstMD5, theRest, err != nil)
		md5 = firstMD5
		if schema.UpdateComments(firstComments, updateTime) != nil {
			panic("unable to update the first comments")
		}

		comments := ParseComments("testOwner", []byte(version), []byte(version))
		toAdd, toDelete, err := IntegrateComments(board, article, comments, createTime, mtime, true, false)
		results = append(results, toAdd, toDelete, err != nil)

		comments = ParseComments("testOwner", []byte(version), []byte(version))
		toAdd, toDelete, err = IntegrateComments(board, article, comments, createTime, mtime, false, true)
		results = append(results, toAdd, toDelete, err != nil)
		ids := []types.CommentID{}
		for _, each := range toDelete {
			ids = append(ids, each.CommentID)
		}
		if schema.RemoveCommentIDs(board, article, ids, updateTime+1, "not-in-file") != nil || schema.UpdateComments(toAdd, updateTime+1) != nil {
			panic("unable to update the comments")
		}
	}
	return results
}

// encodeValues writes the type and the BSON of each value.
func encodeValues(values []any) (encoded []byte) {
	for _, each := range values {
		theType, data, err := bson.MarshalValue(each)
		if err != nil {
			panic(fmt.Sprintf("unable to encode %T: %v", each, err))
		}
		encoded = append(append(encoded, byte(theType)), data...)
	}
	return encoded
}

// callEncoded returns nil if the function panics.
func (f rustFunction) callEncoded(args []any) (encoded []byte) {
	results := func() (results []any) {
		defer func() {
			if recover() != nil {
				results = nil
			}
		}()
		return f.call(args)
	}()
	if results == nil {
		return nil
	}
	return encodeValues(results)
}

// encodeCase returns a document with the name of the function, the arguments, and the results or
// their md5. The results are null if the function panics.
func (f rustFunction) encodeCase(args []any, isHashed bool) []byte {
	document := bson.D{{Key: "function", Value: f.name}}
	for idx, arg := range args {
		document = append(document, bson.E{Key: strconv.Itoa(idx), Value: arg})
	}
	// The function may change the arguments.
	arguments, err := bson.Marshal(document)
	if err != nil {
		panic(err)
	}

	name, results := "results", f.callEncoded(args)
	if isHashed && results != nil {
		hash := md5.Sum(results)
		name, results = "md5", hash[:]
	}
	encoded, err := bson.Marshal(bson.D{{Key: "case", Value: bson.Raw(arguments)}, {Key: name, Value: results}})
	if err != nil {
		panic(err)
	}
	return encoded
}

func rustSavedCases() (cases []byte) {
	for idx, each := range rustFunctions {
		r := randomInput{rand.New(rand.NewPCG(0, uint64(idx)))}
		for range 20 {
			cases = append(cases, each.encodeCase(each.args(r), false)...)
		}

		for _, args := range edgeArgs[each.name] {
			cases = append(cases, each.encodeCase(args, false)...)
		}

		args := each.args(r)
		if len(args) != 1 {
			continue
		}
		for _, text := range edgeTexts {
			switch args[0].(type) {
			case []byte:
				cases = append(cases, each.encodeCase([]any{[]byte(text)}, false)...)
			case string:
				cases = append(cases, each.encodeCase([]any{text}, false)...)
			}
		}
	}
	return cases
}

// TestRustCases writes RUST_CASES cases of each function, or of the function RUST_CASES_FUNCTION,
// to the file RUST_CASES_FILE. Among all functions, IntegrateComments gets a tenth of them.
func TestRustCases(t *testing.T) {
	setupTest()
	defer teardownTest()

	n, err := strconv.Atoi(os.Getenv("RUST_CASES"))
	if err != nil {
		t.Fatal(err)
	}
	seed, err := strconv.ParseUint(os.Getenv("RUST_CASES_SEED"), 10, 64)
	if err != nil {
		t.Fatal(err)
	}
	file, err := os.Create(os.Getenv("RUST_CASES_FILE"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	cases := bufio.NewWriter(file)
	defer cases.Flush()

	function := os.Getenv("RUST_CASES_FUNCTION")
	for idx, each := range rustFunctions {
		if function != "" && function != each.name {
			continue
		}
		r := randomInput{rand.New(rand.NewPCG(seed, uint64(idx)))}
		n := n
		if each.name == "IntegrateComments" && function == "" {
			// Each of these is dozens of commands to the database.
			n /= 10
		}
		for range n {
			if _, err := cases.Write(each.encodeCase(each.args(r), function == "")); err != nil {
				t.Fatal(err)
			}
		}
		t.Logf("%s: %d cases", each.name, n)
	}
}
