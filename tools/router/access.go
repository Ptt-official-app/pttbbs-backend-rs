package api

import (
	"context"

	"github.com/Ptt-official-app/pttbbs-backend/schema"
	"github.com/Ptt-official-app/pttbbs-backend/types"

	pttbbstypes "github.com/Ptt-official-app/go-pttbbs/types"
)

// rustClientID is not that of the web client, which has to send a CSRF token too.
const rustClientID = "test-app"

// RustLogIn stores the user SYSOP and returns an access token of the user. It needs the OpenID
// provider.
func RustLogIn() (string, error) {
	user := &schema.UserDetail{UserID: "SYSOP", Username: "SYSOP", Over18: true}
	if err := schema.UpdateUserDetail(user); err != nil {
		return "", err
	}
	client := &schema.Client{ClientID: rustClientID, ClientType: types.CLIENT_TYPE_APP, RemoteAddr: "localhost"}
	if err := schema.UpdateClient(client); err != nil {
		return "", err
	}
	accessToken, _, _, err := genAccessAndRefreshTokens(context.Background(), "SYSOP", rustClientID, "")
	return accessToken, err
}

// RustSetAllGuest is enableAllGuestMode.
func RustSetAllGuest(isAllGuest bool) {
	types.IS_ALL_GUEST, pttbbstypes.IS_ALL_GUEST = isAllGuest, isAllGuest
	BRDNAME_WHITE_LIST_MAP.Store(nil)
	BRDNAME_BLACK_LIST_MAP.Store(nil)
}
