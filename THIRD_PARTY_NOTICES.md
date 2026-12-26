# Third-party notices

This file lists the code and files in this repository that come from other projects. The license texts are in [`licenses/`](licenses). The libraries that Cargo downloads are not part of the repository and not listed here; `Cargo.lock` names them.

"Ported" means that the Rust code follows the source of the other project, or may do so in part. What only behaves like another project is listed at the end.

## The Go version and PttBBS

### pttbbs-backend

- Source: <https://github.com/Ptt-official-app/pttbbs-backend>, commit `9ca41f3`
- License: AGPL-3.0, [LICENSE](LICENSE)
- Copyright notice: none in the source
- Ported: all of `src/`, except where a section below names another source, and the test data and expected values in the tests
- Copied: `docs/config/`, `docs/etc/`, `docs/examples/`, `testcase/` and `types/`. The accounts in ten pages of `docs/examples/static/ptt_cc_websites/` were replaced with made-up ones.
- `tests/fixtures/`: the articles in `boardd/` and `mand/`, `api/testcases.bson`, and the variables in `schema/` and `dbcs/` are the test data of the Go version. The other files are what the Go version answered or stored when `tools/export-fixtures` ran it. `tests/go-tests` has the names of its tests.

### go-pttbbs

- Source: <https://github.com/Ptt-official-app/go-pttbbs>, v0.26.13
- License: GPL-3.0, [licenses/GPL-3.0.txt](licenses/GPL-3.0.txt)
- Copyright notice: none in the source
- Ported: `src/pttbbs/`, and `ParseJwt` in `src/gocompat/jwt.rs`
- Copied, by way of pttbbs-backend: `docs/config/00-config-production.go.template`, `emailtoken.template` and `idemailtoken.template` in `docs/etc/` and `testcase/etc/`, and `testcase/etc/attemptregister.template`

### PttBBS

- Source: <https://github.com/ptt/pttbbs>, commit `a9cb22a`
- License: its README names `LICENSE`, "GPL v2", for the files that do not name another one: [licenses/GPL-2.0.txt](licenses/GPL-2.0.txt)
- Copyright notice: none in the files below, other than those of the next two sections
- Ported, by way of the Go version, which links to the C source: `src/api/user_board_perm.rs` (`mbbsd/board.c`, `cache.c`, `acl.c`, `cal.c` and `bbs.c`), `src/api/board_utils.rs` (`mbbsd/board.c`), `src/fav/fav.rs` and `src/fav/fav_mut.rs` (`mbbsd/fav.c`), and the constants and types in `src/pttbbs/`, by way of go-pttbbs

### boardd of PttBBS

- Source: `daemon/boardd/convert.c` of the same commit
- License: BSD 2-Clause, [licenses/pttbbs-boardd.txt](licenses/pttbbs-boardd.txt)
- Copyright (c) 2010-2011, Chen-Yu Tsai
- Ported, by way of the Go version: `src/dbcs/dbcs_utf8.rs`

### pfterm of PttBBS

- Source: `mbbsd/pfterm.c` of the same commit
- License: "a Non-Commercial 4clause-BSD alike license", [licenses/pttbbs-pfterm.txt](licenses/pttbbs-pfterm.txt)
- Copyright (c) 2007-2008 Hung-Te Lin
- `dbcs_to_big5_per_line` in `src/dbcs/dbcs.rs` is ported from the Go version, whose comment says "Inspired by" line 838 of that file. The comment does not say whether code was taken over.

### Protocol definitions of PttBBS

- Source: `daemon/boardd/board.proto` and `daemon/mand/man.proto` of the same commit
- License: MIT. The files only name the license; its text is in [licenses/pttbbs-proto.txt](licenses/pttbbs-proto.txt).
- Copyright (c) 2016, 2017, Robert Wang
- Copied: `proto/board.proto` and `proto/man.proto`

## Go and its libraries

These are ported in part, to get the same answers, errors and stored data.

### Go standard library and golang.org/x/text

- Source: <https://go.dev>, Go 1.26.12, and <https://golang.org/x/text>, v0.44.0
- License: BSD 3-Clause, [licenses/go.txt](licenses/go.txt), the same text for both
- Copyright 2009 The Go Authors
- Ported: `src/gin/` (`net/http`, `mime`), `src/gocompat/` (`encoding/json`, `encoding/base64`, `encoding/pem`, `strconv`, `time`, `net/url`), `src/oidcop/op/form.rs`, `form_post.rs`, `media_type.rs`, `multipart.rs`, `response.rs` and `url.rs`, `src/utils/url.rs`, `client.rs`, `email.rs` and `net.rs`, `src/zk/reverse_proxy.rs` and `upload.rs`, and `src/oidc/language.rs` (`x/text/language`)

### zitadel/oidc

- Source: <https://github.com/zitadel/oidc>, v3.55.1
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); its NOTICE is [licenses/zitadel-oidc-NOTICE.txt](licenses/zitadel-oidc-NOTICE.txt)
- Copyright The zitadel/oidc Contributors
- Ported: `src/oidc/` and `src/oidcop/op/`. The storage in `src/oidcop/`, and the documents in `src/schema/` that it stores, come from the Go version, which has them from `example/server/storage` of this project.

### zitadel/schema

- Source: <https://github.com/zitadel/schema>, v1.3.2
- License: BSD 3-Clause, [licenses/zitadel-schema.txt](licenses/zitadel-schema.txt)
- Copyright (c) 2023 The Gorilla Authors
- Ported: `src/oidcop/op/schema.rs`

### rs/cors

- Source: <https://github.com/rs/cors>, v1.11.1
- License: MIT, [licenses/rs-cors.txt](licenses/rs-cors.txt)
- Copyright (c) 2014 Olivier Poitrey
- Ported: `src/oidcop/op/cors.rs`

### gin

- Source: <https://github.com/gin-gonic/gin>, v1.12.0
- License: MIT, [licenses/gin.txt](licenses/gin.txt)
- Copyright (c) 2014 Manuel Martínez-Almeida
- Ported: `src/gin/client_ip.rs`, `engine.rs`, `logger.rs`, `redirect.rs` and `static_files.rs`, `src/gocompat/binding.rs` and `validate.rs`

### gin-contrib/cors

- Source: <https://github.com/gin-contrib/cors>, v1.7.11
- License: MIT, [licenses/gin-contrib-cors.txt](licenses/gin-contrib-cors.txt)
- Copyright (c) 2016 Gin-Gonic
- Ported: `src/gin/cors.rs`

### appleboy/graceful

- Source: <https://github.com/appleboy/graceful>, v1.3.0
- License: MIT, [licenses/appleboy-graceful.txt](licenses/appleboy-graceful.txt)
- Copyright (c) 2022 Bo-Yi Wu
- Ported: `src/app/graceful.rs` and `signals.rs`

### validator

- Source: <https://github.com/go-playground/validator>, v10.30.5
- License: MIT, [licenses/go-playground-validator.txt](licenses/go-playground-validator.txt)
- Copyright (c) 2015 Dean Karn
- Ported: `src/gocompat/validate.rs`

### go-querystring

- Source: <https://github.com/google/go-querystring>, v1.2.0
- License: BSD 3-Clause, [licenses/go-querystring.txt](licenses/go-querystring.txt)
- Copyright (c) 2013 Google
- Ported: `src/gocompat/query.rs`

### viper, cast and the ini codec of viper

- Source: <https://github.com/spf13/viper>, v1.21.0, <https://github.com/spf13/cast>, v1.10.0, and <https://github.com/go-viper/encoding>, ini/v0.1.1
- License: MIT, [licenses/spf13-viper.txt](licenses/spf13-viper.txt), [licenses/spf13-cast.txt](licenses/spf13-cast.txt) and [licenses/go-viper-encoding.txt](licenses/go-viper-encoding.txt)
- Copyright (c) 2014 Steve Francia
- Ported: `src/configutil/viper.rs`

### go-ini

- Source: <https://gopkg.in/ini.v1>, v1.67.3
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); it has no NOTICE
- Copyright 2014 Unknwon
- Ported: `src/configutil/ini.rs`

### logrus

- Source: <https://github.com/sirupsen/logrus>, v1.10.2
- License: MIT, [licenses/logrus.txt](licenses/logrus.txt)
- Copyright (c) 2014 Simon Eskildsen
- Ported: the format of the log lines in `src/app/log.rs`

### go-jose

- Source: <https://github.com/go-jose/go-jose>, v4.1.9
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); it has no NOTICE
- Copyright 2014 Square Inc.
- Ported: `src/oidcop/op/jws.rs` and `crypto.rs`

### mongo-driver

- Source: <https://github.com/mongodb/mongo-go-driver>, v1.17.10
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); it has no NOTICE. Its `THIRD-PARTY-NOTICES` names `gopkg.in/mgo.v2/bson` (Copyright (c) 2010-2013 - Gustavo Niemeyer), BSD 2-Clause: [licenses/mgo-bson.txt](licenses/mgo-bson.txt)
- Copyright (C) MongoDB, Inc. 2017-present
- Ported: `src/gocompat/bson.rs` and `any.rs`

### go-redis

- Source: <https://github.com/redis/go-redis>, v8.11.5
- License: BSD 2-Clause, [licenses/go-redis.txt](licenses/go-redis.txt)
- Copyright (c) 2013 The github.com/go-redis/redis Authors
- Ported: the rules for the pool and for new attempts in `src/db/redis_client.rs` and `redis_pool.rs`

### Prometheus

- Source: <https://github.com/prometheus/client_golang>, v1.25.0, and <https://github.com/prometheus/procfs>, v0.22.0
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); their NOTICE files are [licenses/prometheus-client_golang-NOTICE.txt](licenses/prometheus-client_golang-NOTICE.txt) and [licenses/prometheus-procfs-NOTICE.txt](licenses/prometheus-procfs-NOTICE.txt)
- Copyright 2012-2015 and 2014-2015 The Prometheus Authors
- Ported: `src/metrics/process.rs` and `server.rs`

### grpc-go

- Source: <https://github.com/grpc/grpc-go>, v1.85.1
- License: Apache-2.0, [licenses/Apache-2.0.txt](licenses/Apache-2.0.txt); its NOTICE is [licenses/grpc-go-NOTICE.txt](licenses/grpc-go-NOTICE.txt)
- Copyright 2014 gRPC authors
- Ported: the names of the status codes in `src/metrics/grpc.rs` and error texts in `src/utils/grpc.rs`

### muhlemmer/gu

- Source: <https://github.com/muhlemmer/gu>, v0.3.1
- License: Unlicense, [licenses/muhlemmer-gu.txt](licenses/muhlemmer-gu.txt)
- Ported: `strings` in `src/oidc/oidc/claims.rs`

### go-zkid-verifier

- Source: <https://github.com/privacy-ethereum/go-zkid-verifier>. The Go version links to the branch `main` and names no version.
- License: MIT or Apache-2.0; the text of the MIT license is [licenses/go-zkid-verifier-MIT.txt](licenses/go-zkid-verifier-MIT.txt)
- Copyright (c) 2026 Ethereum Foundation
- Ported, by way of the Go version: the types in `src/zk/types.rs`

## Files without a known origin

These were taken from the Go version, which does not say where they come from or under which license they are:

- the Big5 tables `uao250-b2u.big5.txt`, `uao250-u2b.big5.txt` and `ambcjk.big5.txt` in `types/`, `docs/etc/` and `docs/examples/etc/`
- the pages in `docs/examples/static/ptt_cc_websites/`. They look like pages saved from <https://www.ptt.cc>.
- the articles and comments in `tests/fixtures/` and in the tests
- the mail headers in `src/utils/email.rs`: the Go version names <https://gist.github.com/andelf/5004821> for them, which states no license

## Same behavior, written anew

No code of these projects is in the repository. The Rust code has its own implementation, or uses a crate, and behaves like them:

- the route tree of gin, which comes from <https://github.com/julienschmidt/httprouter> (BSD 3-Clause): `src/gin/route.rs`
- <https://github.com/golang-queue/queue> v0.6.2 (MIT): `src/queue/queue.rs`, with one error text of that project
- <https://github.com/go-chi/chi> v5.5.0 (MIT): the methods in `src/oidcop/op/provider.rs`
- <https://github.com/golang-jwt/jwt> v5.4.0 (MIT): `src/gocompat/jwt.rs`, with the crate `jsonwebtoken`
