package schema

import (
	"fmt"
	"os"
	"regexp"
	"strconv"

	"github.com/Ptt-official-app/pttbbs-backend/db"
	redis "github.com/go-redis/redis/v8"
)

// ConnectRustSlot runs Init on the databases of the slot of scripts/test-env.
func ConnectRustSlot() error {
	db.REDIS_TIMEOUT_MILLI_TS = db.TEST_REDIS_TIMEOUT_MILLI_TS
	REDIS_TIMEOUT_MILLI_TS = db.TEST_REDIS_TIMEOUT_MILLI_TS
	MONGO_HOST = "127.0.0.1"
	MONGO_DBNAME = os.Getenv("PTTBBS_TEST_MONGO_DBNAME")
	if !regexp.MustCompile("^devptt_test_").MatchString(MONGO_DBNAME) {
		return fmt.Errorf("not a test database: %q", MONGO_DBNAME)
	}
	redisDB, err := strconv.Atoi(os.Getenv("PTTBBS_TEST_REDIS_DB"))
	if err != nil || redisDB == 0 {
		return fmt.Errorf("not a test database: %v %v", redisDB, err)
	}
	if err := Init(); err != nil {
		return err
	}
	rdb = redis.NewClient(&redis.Options{Addr: "127.0.0.1:6379", DB: redisDB})
	return nil
}
