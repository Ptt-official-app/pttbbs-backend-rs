package schema

import (
	"context"
	"math/rand"
	"reflect"

	"github.com/Ptt-official-app/go-pttbbs/bbs"
	pttbbsfav "github.com/Ptt-official-app/go-pttbbs/ptt/fav"
	"github.com/Ptt-official-app/go-pttbbs/ptttype"
	"github.com/Ptt-official-app/pttbbs-backend/boardd"
	"github.com/Ptt-official-app/pttbbs-backend/fav"
	"github.com/Ptt-official-app/pttbbs-backend/types"
	"go.mongodb.org/mongo-driver/bson"
)

const rustRandomConversions = 15

const rustRandomUpdates = 250

// rustPBBoard has the fields of boardd.Board that NewBoardSummaryFromPBBoard reads.
type rustPBBoard struct {
	Bid           uint32 `bson:"bid"`
	Name          string `bson:"name"`
	Title         string `bson:"title"`
	Bclass        string `bson:"bclass"`
	RawModerators string `bson:"raw_moderators"`
	Parent        uint32 `bson:"parent"`
	NumUsers      uint32 `bson:"num_users"`
	NumPosts      uint32 `bson:"num_posts"`
	Attributes    uint32 `bson:"attributes"`
}

func rustNewBoardSummaryFromPBBoard(b *rustPBBoard, updateNanoTS types.NanoTS) *BoardSummary {
	return NewBoardSummaryFromPBBoard(&boardd.Board{
		Bid: b.Bid, Name: b.Name, Title: b.Title, Bclass: b.Bclass, RawModerators: b.RawModerators, Parent: b.Parent,
		NumUsers: b.NumUsers, NumPosts: b.NumPosts, Attributes: b.Attributes,
	}, updateNanoTS)
}

// rustFav is a fav.Fav without the pointers to its parents.
type rustFav struct {
	FavNum   int            `bson:"fav_num"`
	Depth    int            `bson:"depth"`
	IsRoot   bool           `bson:"is_root"`
	NBoards  int16          `bson:"n_boards"`
	NLines   int8           `bson:"n_lines"`
	NFolders int8           `bson:"n_folders"`
	LineID   int8           `bson:"line_id"`
	FolderID int8           `bson:"folder_id"`
	Favh     []*rustFavType `bson:"favh"`
}

type rustFavType struct {
	FavIdx     int      `bson:"fav_idx"`
	TheType    int8     `bson:"the_type"`
	Attr       int8     `bson:"attr"`
	Kind       string   `bson:"kind"`
	ID         int32    `bson:"id"`
	Title      string   `bson:"title"`
	ThisFolder *rustFav `bson:"this_folder"`
}

func (f *rustFav) toFav() *fav.Fav {
	if f == nil {
		return nil
	}
	result := &fav.Fav{
		FavNum: f.FavNum, Depth: f.Depth, NBoards: f.NBoards, NLines: f.NLines, NFolders: f.NFolders,
		LineID: pttbbsfav.Lid(f.LineID), FolderID: pttbbsfav.Fid(f.FolderID),
	}
	if f.IsRoot {
		result.Root = result
	}
	for _, each := range f.Favh {
		favType := &fav.FavType{FavIdx: each.FavIdx, TheType: pttbbsfav.FavT(each.TheType), Attr: pttbbsfav.Favh(each.Attr)}
		switch each.Kind {
		case "board":
			favType.Fp = &fav.FavBoard{Bid: ptttype.Bid(each.ID)}
		case "line":
			favType.Fp = &fav.FavLine{Lid: pttbbsfav.Lid(each.ID)}
		case "folder":
			favType.Fp = &fav.FavFolder{Fid: pttbbsfav.Fid(each.ID), Title: each.Title, ThisFolder: each.ThisFolder.toFav()}
		}
		result.Favh = append(result.Favh, favType)
	}
	return result
}

func toRustFav(f *fav.Fav) *rustFav {
	if f == nil {
		return nil
	}
	result := &rustFav{
		FavNum: f.FavNum, Depth: f.Depth, IsRoot: f.Root == f, NBoards: f.NBoards, NLines: f.NLines, NFolders: f.NFolders,
		LineID: int8(f.LineID), FolderID: int8(f.FolderID), Favh: []*rustFavType{},
	}
	for _, each := range f.Favh {
		favType := &rustFavType{FavIdx: each.FavIdx, TheType: int8(each.TheType), Attr: int8(each.Attr)}
		switch fp := each.Fp.(type) {
		case *fav.FavBoard:
			favType.Kind, favType.ID = "board", int32(fp.Bid)
		case *fav.FavLine:
			favType.Kind, favType.ID = "line", int32(fp.Lid)
		case *fav.FavFolder:
			favType.Kind, favType.ID, favType.Title, favType.ThisFolder = "folder", int32(fp.Fid), fp.Title, toRustFav(fp.ThisFolder)
		}
		result.Favh = append(result.Favh, favType)
	}
	return result
}

func rustFavToUserFavorites(f *rustFav, userID bbs.UUserID, doubleBufferIdx int, updateNanoTS types.NanoTS, mTime types.NanoTS) (*UserFavoritesMeta, []*UserFavorites, *rustFav) {
	theFav := f.toFav()
	meta, favorites := FavToUserFavorites(theFav, userID, doubleBufferIdx, updateNanoTS, mTime)
	return meta, favorites, toRustFav(theFav)
}

// rustUserFavoritesToFav also returns the favorites, which UserFavoritesToFav sorts.
func rustUserFavoritesToFav(meta *FolderMeta, favorites []*UserFavorites, depth int) (*rustFav, []*UserFavorites, string) {
	f, err := UserFavoritesToFav(meta, favorites, depth)
	if err != nil {
		return nil, favorites, err.Error()
	}
	return toRustFav(f), favorites, ""
}

// rustRandomFav keeps the numbers of a folder right, except in some.
func rustRandomFav(random *rand.Rand, depth int, isWrong bool) *rustFav {
	f := &rustFav{Depth: depth, IsRoot: random.Intn(2) == 0, Favh: []*rustFavType{}, LineID: int8(random.Intn(256) - 128), FolderID: int8(random.Intn(256) - 128)}
	for range random.Intn(7) {
		each := &rustFavType{FavIdx: random.Intn(9), Attr: int8(random.Intn(256) - 128), ID: int32(rustInt(random))}
		switch kind := random.Intn(5); {
		case kind < 2:
			each.TheType, each.Kind = 1, "board"
			f.NBoards++
		case kind == 2:
			each.TheType, each.Kind = 3, "line"
			f.NLines++
		case depth < 3:
			each.TheType, each.Kind, each.Title = 2, "folder", rustPick(random, []string{"a", "標題", " ", "<"}, 3)
			each.ThisFolder = rustRandomFav(random, depth+1, isWrong)
			f.FavNum += each.ThisFolder.FavNum
			f.NFolders++
		}
		if each.Kind == "line" || each.Kind == "folder" {
			each.ID = int32(int8(each.ID))
		}
		if isWrong && random.Intn(12) == 0 {
			each.TheType = int8(random.Intn(5) - 1)
		}
		if isWrong && random.Intn(20) == 0 {
			each.ThisFolder = nil
		}
		f.FavNum++
		f.Favh = append(f.Favh, each)
	}
	if isWrong && random.Intn(15) == 0 {
		f.FavNum = random.Intn(12) - 3
	}
	return f
}

// rustFill gives every field of a struct a random value.
func rustFill[T any](random *rand.Rand, value *T) *T {
	fields := reflect.ValueOf(value).Elem()
	for i := range fields.NumField() {
		field := fields.Field(i)
		switch {
		case field.CanInt() || field.CanUint():
			field.Set(reflect.ValueOf(rustInt(random)).Convert(field.Type()))
		case field.Kind() == reflect.Bool:
			field.SetBool(random.Intn(2) == 0)
		case field.Kind() == reflect.String:
			field.SetString(rustPick(random, []string{"a", "測試", " ", "\x00"}, 3))
		default:
			switch items := field.Addr().Interface().(type) {
			case *[]byte:
				*items = rustBig5(random)
			case *[][]byte:
				for range random.Intn(9) {
					*items = append(*items, rustBig5(random))
				}
			case *[]bool:
				*items = []bool{true, false}[:random.Intn(3)]
			case *[]bbs.UUserID:
				*items = []bbs.UUserID{"SYSOP", ""}[:random.Intn(3)]
			default:
				panic(field.Type().String())
			}
		}
	}
	return value
}

// recordConversions records the functions that only read the database, with random arguments.
func (r *rustRecorder) recordConversions() {
	random := rand.New(rand.NewSource(2))
	r.callWithoutProfile(r.rustStore, "board", bson.D{{Key: "bid", Value: "2_parent"}, {Key: "pttbid", Value: 2}})
	gids := []ptttype.Bid{0, 1, 2, 3, -1}
	for range rustRandomConversions {
		summary := rustFill(random, &bbs.BoardSummary{})
		summary.Gid = gids[random.Intn(len(gids))]
		r.callWithoutProfile(NewBoardSummary, summary, rustInt(random))
		detail := rustFill(random, &bbs.BoardDetail{})
		detail.Gid = gids[random.Intn(len(gids))]
		r.callWithoutProfile(NewBoardDetail, detail, rustInt(random))
		board := &rustPBBoard{
			Bid: uint32(rustInt(random)), Name: rustPick(random, []string{"a", "B", ".", "_", "-", "0", "Zz"}, 9),
			Title: rustPick(random, []string{"[閒聊]", " ", "\u3000", "a"}, 5), Bclass: rustPick(random, []string{"閒聊", "a", " ", "é"}, 4),
			RawModerators: rustPick(random, []string{"/", "/", "SYSOP", " ", "a", "\u3000", "\u0085", "\u200b", "\t"}, 9), Parent: uint32(gids[random.Intn(len(gids))]),
			NumUsers: uint32(rustInt(random)), NumPosts: uint32(rustInt(random)), Attributes: uint32(random.Uint64()),
		}
		r.callWithoutProfile(rustNewBoardSummaryFromPBBoard, board, rustInt(random))
		r.callWithoutProfile(NewUserDetail, rustFill(random, &bbs.Userec{}), rustInt(random))
	}
	r.callWithoutProfile(NewBoardSummaryFromPttWeb, "name", "title", "◎", "class", 1, 2, 3, true, 4, 5)
	r.callWithoutProfile(NewBoardSummaryFromPttWeb, "", "", "", "", -1, -2, -3, false, 0, -5)
	r.callWithoutProfile(NewUserDetailGuest, 5)
	for _, postType := range [][][]byte{nil, {}, {{}}, {[]byte(" "), []byte("\xa1@")}, {[]byte("\x00a"), []byte("  ")}, {[]byte(" a "), {}}} {
		r.callWithoutProfile(NewBoardDetail, &bbs.BoardDetail{Gid: 1, PostType: postType}, 1)
	}
	for _, idx := range []int{0, 12, -1} {
		r.callWithoutProfile(SetLevelIdx, "", idx)
		r.callWithoutProfile(SetLevelIdx, ":3", idx)
	}

	for i := range 4 * rustRandomConversions {
		isWrong := i%2 == 1
		f := rustRandomFav(random, 0, isWrong)
		r.callWithoutProfile(rustFavToUserFavorites, f, "SYSOP", 1, 5, 6)
		if isWrong {
			f = rustRandomFav(random, 0, false)
		}
		meta, favorites := FavToUserFavorites(f.toFav(), "SYSOP", 1, 5, 6)
		random.Shuffle(len(favorites), reflect.Swapper(favorites))
		if isWrong {
			r.disturb(random, &meta.FolderMeta, favorites)
		}
		r.callWithoutProfile(rustUserFavoritesToFav, &meta.FolderMeta, favorites, i%6)
	}
	// The numbers do not fit the types of fav.Fav.
	for _, n := range []int{127, 128, 300} {
		favorites := []*UserFavorites{}
		for i := range n {
			favorites = append(favorites, &UserFavorites{FavIdx: i, TheType: 3, TheID: i})
		}
		r.callWithoutProfile(rustUserFavoritesToFav, &FolderMeta{FavNum: n, NLines: n}, favorites, 0)
	}
	r.callWithoutProfile(rustUserFavoritesToFav, &FolderMeta{}, nil, 0)
	r.callWithoutProfile(rustUserFavoritesToFav, &FolderMeta{FavNum: 1}, nil, 9)
	for range rustRandomConversions {
		var favorites []*UserFavorites
		for idx := range random.Intn(20) {
			favorites = append(favorites, &UserFavorites{FavIdx: random.Intn(5) - 1, Idx: idx})
		}
		r.callWithoutProfile(SortUserFavoritesByFavIdx, favorites, random.Intn(2) == 0)
	}
	r.recordTypes()
}

// disturb makes some numbers wrong.
func (r *rustRecorder) disturb(random *rand.Rand, meta *FolderMeta, favorites []*UserFavorites) {
	for _, number := range []*int{&meta.FavNum, &meta.NLines, &meta.NBoards, &meta.NFolders} {
		if random.Intn(8) == 0 {
			*number += random.Intn(5) - 2
		}
	}
	for _, each := range favorites {
		if each.FolderMeta != nil && random.Intn(4) == 0 {
			each.FolderMeta.FavNum += random.Intn(5) - 2
		}
		if each.FolderMeta != nil && random.Intn(4) == 0 {
			each.FolderMeta.NBoards += random.Intn(3) - 1
		}
		if random.Intn(20) == 0 {
			each.FolderMeta = nil
		}
		if random.Intn(20) == 0 {
			each.TheType = pttbbsfav.FavT(random.Intn(5))
		}
		if random.Intn(20) == 0 {
			each.FavIdx = random.Intn(5)
		}
		if random.Intn(5) == 0 {
			each.TheID = int(rustInt(random))
		}
	}
}

// recordTypes records the fields of every type, and how the empty value is stored.
func (r *rustRecorder) recordTypes() {
	for _, value := range []any{
		Board{}, BoardQuery{}, BoardBanUser{}, BoardBid{}, BoardDetail{}, BoardFriend{}, BoardID{}, BoardIsPopular{}, BoardLemmyInfo{}, BoardPermInfo{}, BoardSummary{},
		User{}, UserQuery{}, UserAloha{}, UserBoard{}, UserDetail{}, UserEmail{}, UserFavoriteID{}, UserFavorites{}, UserFavoritesQuery{}, FolderMeta{},
		UserFavoritesMeta{}, UserFavoritesMetaSummary{}, UserFavoritesNanoTS{}, UserFriend{}, UserIDEmail{}, UserInfoSummary{}, UserIsGovernmentID{},
		UserIsGovernmentIDOver18{}, UserNameInfo{}, UserNewInfo{}, UserPermInfo{}, UserPosttime{}, UserProfile{}, UserReadArticle{}, UserReadArticleQuery{},
		UserReadBoard{}, UserReadBoardQuery{}, UserReject{}, UserUsername{}, UserUsernameOver18{}, UserVisit{},
	} {
		tags := []string{}
		for _, field := range reflect.VisibleFields(reflect.TypeOf(value)) {
			tags = append(tags, field.Name+" "+field.Tag.Get("bson"))
		}
		r.calls = append(r.calls, bson.D{
			{Key: "name", Value: "type " + reflect.TypeOf(value).Name()}, {Key: "args", Value: bson.A{}}, {Key: "error", Value: ""},
			{Key: "results", Value: bson.A{tags, value}},
		})
	}
}

// recordRandomUpdates makes updates that often meet, in any order.
func (r *rustRecorder) recordRandomUpdates() {
	random := rand.New(rand.NewSource(3))
	for _, collection := range []string{"board", "user", "user_email", "user_id_email", "user_read_board", "user_read_article", "user_favorites", "user_favorites_meta"} {
		_, err := r.database.Collection(collection).DeleteMany(context.Background(), bson.D{})
		if err != nil {
			panic(err)
		}
		r.calls = append(r.calls, bson.D{{Key: "name", Value: "rustEmpty"}, {Key: "args", Value: bson.A{collection}}, {Key: "error", Value: ""}, {Key: "results", Value: bson.A{}}})
	}
	rustProfile(r.t, r.database)

	isSet, isNotSet := rustIDEmailExpirations()
	pick := func(items ...string) string { return items[random.Intn(len(items))] }
	user := func() string { return pick("a", "b", "c") }
	email := func() string { return pick("x@example.com", "y@example.com", "z@example.com") }
	now := func() types.NanoTS { return types.NanoTS(random.Intn(8)) }
	for i := range rustRandomUpdates {
		later := types.NanoTS(i) * isNotSet / 3
		if random.Intn(6) == 0 {
			later += isSet
		}
		switch random.Intn(14) {
		case 0:
			r.call(CreateUserIDEmail, user(), email(), later)
			r.stored("user_id_email")
		case 1:
			r.call(UpdateUserIDEmailIsSet, user(), email(), random.Intn(3) > 0, later)
			r.stored("user_id_email")
		case 2:
			r.call(GetUserIDEmailByUserID, user(), later)
			r.stored("user_id_email")
		case 3:
			r.call(GetUserIDEmailByEmail, email(), later)
			r.stored("user_id_email")
		case 4:
			r.call(CreateUserEmail, user(), email(), random.Intn(2) == 0, now())
			r.stored("user_email")
		case 5:
			r.call(UpdateUserEmailIsDefault, user(), email(), random.Intn(2) == 0, now())
			r.stored("user_email")
		case 6:
			r.call(UpdateUserDetail, &UserDetail{UserID: bbs.UUserID(user()), Username: pick("A", "B", "C"), Over18: random.Intn(2) == 0, UpdateNanoTS: now()})
			r.stored("user")
		case 7:
			r.call(CreateUsername, user(), pick("A", "B", "C"), now())
			r.stored("user")
		case 8:
			r.call(UpdateUserIsGovernmentID, user(), random.Intn(2) == 0, now())
			r.call(SetUserIsGovernmentIDOver18, user(), now())
			r.stored("user")
		case 9:
			boards := []*UserReadBoard{}
			for range random.Intn(4) {
				boards = append(boards, &UserReadBoard{UserID: bbs.UUserID(user()), BBoardID: bbs.BBoardID(pick("1_a", "2_b")), ReadUpdateNanoTS: now()})
			}
			r.call(UpdateUserReadBoards, boards, now())
			r.stored("user_read_board")
		case 10:
			articles := []*UserReadArticle{}
			for range random.Intn(4) {
				articles = append(articles, &UserReadArticle{UserID: "a", BoardID: bbs.BBoardID(pick("1_a", "2_b")), ArticleID: bbs.ArticleID(pick("x", "y")), ReadUpdateNanoTS: now()})
			}
			r.call(UpdateUserReadArticles, articles, now())
			r.stored("user_read_article")
		case 11:
			summaries := []*BoardSummary{}
			for range random.Intn(4) {
				summaries = append(summaries, rustBoardSummaries(now(), bbs.BBoardID(pick("1_a", "2_b", "3_c")))...)
			}
			r.call(UpdateBoardSummaries, summaries, now())
			r.stored("board")
		case 12:
			favorites := []*UserFavorites{}
			for range random.Intn(4) {
				favorites = append(favorites, &UserFavorites{UserID: bbs.UUserID(pick("a", "a", "b")), FavIdx: random.Intn(3), MTime: now()})
			}
			r.call(UpdateUserFavorites, "a", 0, favorites, now(), now())
			r.stored("user_favorites")
		case 13:
			r.call(UpdateUserFavoritesMeta, &UserFavoritesMeta{UserID: bbs.UUserID(user()), DoubleBufferIdx: random.Intn(2), MTime: now(), UpdateNanoTS: now()})
			r.stored("user_favorites_meta")
		}
	}
}
