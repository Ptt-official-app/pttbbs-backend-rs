package dbcs

import (
	"math/rand"
	randv2 "math/rand/v2"
	"strconv"

	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"go.mongodb.org/mongo-driver/bson"
)

// rustAlignments returns the inputs of the tests that compare 20000 pairs of random md5 lists, and
// what they expect. The md5s are single digits. A record is the two lengths, the digits of both
// lists and the expected value, where four digits or operations are packed into a byte.
func rustAlignments() bson.D {
	return bson.D{
		{Key: "Test_calcEDInfos_sameAsFullDP", Value: sameAsFullDPAlignments()},
		{Key: "Test_appendLinearSpaceEDInfos_sameEditDistanceAsFullDP", Value: linearSpaceAlignments()},
	}
}

func packDigits(record []byte, digits []byte) []byte {
	for start := 0; start < len(digits); start += 4 {
		var packed byte
		for idx, digit := range digits[start:min(start+4, len(digits))] {
			packed |= digit << (2 * idx)
		}
		record = append(record, packed)
	}
	return record
}

func randomMD5s(nNew int, nOrig int, digit func() int) (digits []byte, newComments []*schema.Comment, origComments []*schema.CommentMD5) {
	for range nNew {
		value := digit()
		digits = append(digits, byte(value))
		newComments = append(newComments, &schema.Comment{MD5: strconv.Itoa(value)})
	}
	for range nOrig {
		value := digit()
		digits = append(digits, byte(value))
		origComments = append(origComments, &schema.CommentMD5{MD5: strconv.Itoa(value), SortTime: 1})
	}
	return digits, newComments, origComments
}

func sameAsFullDPAlignments() (records []byte) {
	r := rand.New(rand.NewSource(1))
	for range 20000 {
		nNew, nOrig := 1+r.Intn(7), 1+r.Intn(7)
		nAlphabet := 1 + r.Intn(3)
		digits, newComments, origComments := randomMD5s(nNew, nOrig, func() int { return r.Intn(nAlphabet) })

		ops := []byte{}
		for _, each := range calcEditDistanceBacktracking(calcEditDistance(newComments, origComments), newComments, origComments) {
			ops = append(ops, byte(each.Op))
		}
		records = append(records, byte(nNew), byte(nOrig), byte(len(ops)))
		records = packDigits(records, digits)
		records = packDigits(records, ops)
	}
	return records
}

func linearSpaceAlignments() (records []byte) {
	r := randv2.New(randv2.NewPCG(1, 2))
	for range 20000 {
		nNew, nOrig := 1+r.IntN(9), 1+r.IntN(9)
		nAlphabet := 1 + r.IntN(4)
		digits, newComments, origComments := randomMD5s(nNew, nOrig, func() int { return r.IntN(nAlphabet) })

		scoreMat := calcEditDistance(newComments, origComments)
		expectedNSame := (nNew + nOrig - int(scoreMat[nNew][nOrig])) / 2
		records = append(records, byte(nNew), byte(nOrig), byte(expectedNSame))
		records = packDigits(records, digits)
	}
	return records
}
