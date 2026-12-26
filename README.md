# pttbbs-backend-rs

[English](README.md) | [正體中文](README.zh-TW.md)

The middleware between PTT clients and PttBBS, written in Rust. It serves the HTTP API of boards, articles, comments and users, stores what it knows in MongoDB and Redis, and gets the rest from [go-pttbbs](https://github.com/Ptt-official-app/go-pttbbs).

It is a port of [pttbbs-backend](https://github.com/Ptt-official-app/pttbbs-backend), the Go version, at commit [`9ca41f3`](https://github.com/Ptt-official-app/pttbbs-backend/commit/9ca41f340b5d151b80c09ce53547cfee0b247d6b) (four commits after `v0.45.5`). It has the same routes and answers, reads the same ini files, and uses the same data in MongoDB and Redis. [docs/differences.md](docs/differences.md) lists where the two behave differently.

## Requirements

To build it, you need Linux, [rustup](https://rustup.rs) and a C compiler. rustup installs the version of Rust in `rust-toolchain.toml`.

To run it, you need:

- go-pttbbs, with PttBBS behind it
- MongoDB 4.4 or newer
- Redis
- boardd and mand of [pttbbs](https://github.com/ptt/pttbbs), for the articles and digests that the backend loads over gRPC
- an SMTP server, for the mails about registration and login

The backend starts as soon as MongoDB answers. A request or background job that needs one of the others fails until that one is up.

## Build

```sh
cargo build --release
```

This builds three programs in `target/release`:

| Program | What it does |
| --- | --- |
| `pttbbs-backend` | the server |
| `mandloadmanarticles` | prints the entries of a directory in the digest of a board, as mand returns them |
| `boarddreadcontent` | prints an article, as boardd returns it |

Each of them prints its options with `-h`.

## Configuration

`-ini <filename>` names the config file. The backend looks for it in `/etc/go-pttbbs`, then in the current directory. It also searches `/etc/pttbbs-backend`, but a file that is only there is not enough, because the sections `[go-pttbbs:...]` are not read from it. `docs/config` has two files to start from:

| File | For |
| --- | --- |
| `docs/config/02-config.run.ini` | running the backend on your machine, with the other services on localhost, except boardd |
| `docs/config/01-config.docker.ini` | running it in Docker, where the other services have host names such as `mongo` and `redis` |

### Secrets

A secret that the config file does not set has the default in the source code, which everyone can read. Neither file sets all of them, so replacing the values that are there is not enough. Set these before anyone else can reach the server:

| Setting | Section | What it is for |
| --- | --- | --- |
| `OIDC_OP_KEY` | `[pttbbs-backend:types]` | encrypts the codes and tokens of the OIDC login |
| `CSRF_SECRET` | `[pttbbs-backend:types]` | signs the CSRF tokens |
| `EMAIL_JWT_SECRET` | `[go-pttbbs:api]` | signs the links in the mails about a change of email. go-pttbbs signs and checks them, so set it in the config of go-pttbbs, and to the same value here |
| `LEMMY_ADMIN_PASSWORD` | `[pttbbs-backend:types]` | the password of the account `LEMMY_ADMIN`, if you use Lemmy |
| `OIDC_OP_SIGNING_KEY_FILE` | `[pttbbs-backend:types]` | the file with the key that signs access tokens. Without it, every start makes a new key, and the tokens from before are no longer valid |

In the config file they look like this. Add the lines to the sections that the file already has, and replace those that are there:

```ini
[pttbbs-backend:types]
OIDC_OP_KEY = <random value>
CSRF_SECRET = <random value>
LEMMY_ADMIN_PASSWORD = <password of the Lemmy account>
OIDC_OP_SIGNING_KEY_FILE = /etc/pttbbs-backend/oidc-signing.pem

[go-pttbbs:api]
EMAIL_JWT_SECRET = <random value>
```

These commands make a random value and the signing key:

```sh
openssl rand -hex 32
openssl genpkey -algorithm ed25519 -out oidc-signing.pem
```

The backend does not use `JWT_SECRET`, `REFRESH_JWT_SECRET`, `ACCESS_TOKEN_SECRET` and `REFRESH_TOKEN_SECRET`. go-pttbbs has a `JWT_SECRET` of its own, which has to be changed there. The other values in the sections `[go-pttbbs:...]` have to be those of go-pttbbs as well.

### Addresses of the other services

The address of go-pttbbs is `GO_PTTBBS_PREFIX` in `[pttbbs-backend:types]`, by default `http://localhost:3456/v1`. Neither file sets it, so add this line to that section for Docker:

```ini
GO_PTTBBS_PREFIX = http://go-pttbbs:3456/v1
```

boardd and mand each have a section with their address, by default `localhost:5150` and `localhost:5151`. Both files set boardd to `go-pttbbs:5150`, and neither has a section for mand. For `02-config.run.ini`, change the address of boardd:

```ini
[pttbbs-backend:boardd]
GRPC_HOST = localhost:5150
```

For Docker, add a section for mand, with the host name that mand has in your network. If it is `go-pttbbs`, like that of boardd:

```ini
[pttbbs-backend:mand]
GRPC_HOST = go-pttbbs:5151
```

### Paths and ports

Relative paths in a config file start at the current directory, so run the backend with `02-config.run.ini` in the root of the repository. The address of the server is `HTTP_HOST` in `[pttbbs-backend:types]`, port 3457 in both files. When `METRICS_HOST` is set, Prometheus metrics are at `/metrics` on that address.

## Run

On your machine, with MongoDB and Redis on their usual ports:

```sh
target/release/pttbbs-backend -ini docs/config/02-config.run.ini
```

Then the API answers on port 3457. This request works without go-pttbbs:

```sh
curl http://localhost:3457/api/
```

SIGINT and SIGTERM stop the server after the requests that are under way.

### Docker

```sh
docker build --file docker/Dockerfile --tag pttbbs-backend-rs \
    --build-arg VERSION="$(git describe --tags --always)" \
    --build-arg GIT_VERSION="$(git rev-parse --short HEAD)" .
```

Both build arguments are optional. `/api/version` shows them, next to the version of go-pttbbs.

The image contains `docs/config/01-config.docker.ini` as `/etc/pttbbs-backend/production.ini`, and `/etc/go-pttbbs` is a link to that directory. To use your own copy, mount it in its place, on a network where the host names in it exist:

```sh
docker run --rm --name pttbbs-backend --network <network> --publish 127.0.0.1:3457:3457 \
    --volume "$PWD/production.ini:/etc/pttbbs-backend/production.ini:ro" pttbbs-backend-rs
```

The backend runs as the user 10001, who has to be able to read the file. Mount the file of `OIDC_OP_SIGNING_KEY_FILE` in the same way. openssl makes it readable for its owner only, so give it to that user (`sudo chown 10001 oidc-signing.pem`). Static files are served from `/static`, which is empty in the image. The other programs are in the working directory: `docker run --rm pttbbs-backend-rs ./boarddreadcontent -h`.

This repository has no Compose file. That of the Go version, [`docker/docker-compose.dev.yaml`](https://github.com/Ptt-official-app/pttbbs-backend/blob/main/docker/docker-compose.dev.yaml), starts go-pttbbs, PttBBS, MongoDB, Redis and an SMTP server. boardd and mand are not in it.

## Test

`scripts/check.sh` runs the formatter, the linter and all tests, as CI does. It needs MongoDB 8.2.12 as a replica set on `127.0.0.1:27017` and Redis on `127.0.0.1:6379`, because the tests use real databases. One test reads the MIME types of the system, so the package `shared-mime-info` has to be installed. If you have Docker and both ports are free, this starts them:

```sh
scripts/test-databases start
```

Some tests run the Go version next to the Rust version, so the script also needs Go 1.26 and the source of the Go version:

```sh
git clone https://github.com/Ptt-official-app/pttbbs-backend ~/.cache/pttbbs-rs-ref/pttbbs-backend
git -C ~/.cache/pttbbs-rs-ref/pttbbs-backend checkout 9ca41f3
```

Then run everything:

```sh
GO=go scripts/check.sh
```

`GO` is the path of the Go binary, and `GO_BACKEND_DIR` that of the source if you keep it elsewhere.

Without Go, run the other tests, or some of them:

```sh
scripts/test-env cargo test
scripts/test-env cargo test --lib schema::
```

`scripts/test-env` gives each run its own database in MongoDB and Redis, and its own build directory below `~/.cache/pttbbs-backend-rs`. `scripts/test-databases stop` removes the two containers and their data.

[AGENTS.md](AGENTS.md) describes how the code is organized and what a change has to come with.

## Compare with the Go version

`scripts/compare` starts both versions in Docker, each with its own PttBBS and databases, sends them the same requests and reports every difference in what they answer, store and send. It also needs the source of go-pttbbs:

```sh
git clone --branch v0.26.13 https://github.com/Ptt-official-app/go-pttbbs ~/.cache/pttbbs-rs-ref/go-pttbbs
```

`/api/version` answers with the version that was built in, so build the Rust version with that of the Go checkout:

```sh
cd ~/.cache/pttbbs-rs-ref/pttbbs-backend
export PTTBBS_BACKEND_VERSION=$(git describe --tags --always) PTTBBS_BACKEND_GIT_VERSION=$(git rev-parse --short HEAD)
cd -
cargo build --locked --release --bins
```

Then compare:

```sh
GO=go scripts/compare run --b "$PWD/target/release/pttbbs-backend"   # Go against Rust
GO=go scripts/compare run                                            # Go against Go
GO=go scripts/compare exchange --b "$PWD/target/release/pttbbs-backend"   # the two take turns on the same databases
GO=go scripts/compare routes                                         # the routes that are covered
```

The executable has to run on Debian trixie. [tools/compare/README.md](tools/compare/README.md) explains the options and the report.

## License

GNU Affero General Public License, version 3 only (`AGPL-3.0-only`), see [LICENSE](LICENSE). The Go version, from which this code is derived, is under the AGPL-3.0 as well. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists the code and files that come from other projects, with their licenses.
