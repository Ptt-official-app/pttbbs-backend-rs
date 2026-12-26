# compare

Runs two backends side by side in Docker, sends both the same requests and compares everything that can be seen from the outside. It exits with 0 when there is no difference, 1 when there is one and 2 when the run failed. Each difference is printed with its case, step and field. When side b has no value for a `save`, or nothing that `prepare` could change, that is a difference too: the steps that need it are skipped and listed at the end, and the others still run. When side a lacks it, the case itself is wrong and the run fails, unless a step was skipped before.

```sh
scripts/compare run --b /path/to/pttbbs-backend   # Go version against that executable
scripts/compare run                               # Go version against itself
scripts/compare exchange --b /path/to/pttbbs-backend  # do the two read what the other one wrote?
scripts/compare self-test                         # does it find what it should?
scripts/compare routes                            # what the cases cover
```

`--mode core`, `full` or `guest` runs one choice of settings (4 to 7 minutes) and not all three. The self-test takes about 20 minutes. `--show` prints the answers of side a. `--keep` leaves the containers running, the agent included; `scripts/compare clean <run>` removes them and the files of the run. A run writes to a directory of its own in `~/.cache/pttbbs-rs-compare/runs`, which stays when the run failed or found something. Each difference goes to `differences.txt` there at once, so a run that is interrupted still shows what it had found. The logs of the containers follow at the end. Those of the agents have the commands and the sizes of the answers, not what is in them.

An executable has to be called `pttbbs-backend`, run on Debian trixie, and have `mandloadmanarticles` and `boarddreadcontent` next to it. `/api/version` answers with the version that was built in, so the Rust version needs the one of the Go checkout:

```sh
cd ~/.cache/pttbbs-rs-ref/pttbbs-backend
export PTTBBS_BACKEND_VERSION=$(git describe --tags --always) PTTBBS_BACKEND_GIT_VERSION=$(git rev-parse --short HEAD)
cd -
cargo build --locked --release --bins
scripts/compare run --b "$PWD/target/release/pttbbs-backend"
```

## Requirements

- Docker. The user can be in the `docker` group without having logged in again.
- About 4 GB of free memory. The containers of a run may take 2.4 GB together, or 2.9 GB for `exchange`, and use about 1 GB. `scripts/compare` limits the tool to 1 GB of its own, so it fails before the machine runs out. After such a failure `scripts/compare clean <run>` removes what is left; the first line of a run has its name.
- Go 1.26, by default `~/.local/go1.26.12/bin/go` (`GO`).
- Checkouts of the Go backend and of go-pttbbs, by default in `~/.cache/pttbbs-rs-ref` (`GO_BACKEND_DIR`, `GO_PTTBBS_DIR`). They are read and never changed.

The first run builds an image with boardd and mand, which takes a few minutes and needs the network.

## The environment

Each side has its own MongoDB, Redis, BBSHOME, go-pttbbs, boardd and mand, on a Docker network without a way out. Both sides use the same host names, configuration and data. `articles.json` has the articles that are added to the example data of the BBS, with comments of every kind and one that is always at the bottom. The *agent* is this tool in a container on that network. It sends the requests, and the backend reaches everything except the databases through it:

| Host | What it is |
| --- | --- |
| `go-pttbbs:3456`, `:5150`, `:5151` | recording proxies for go-pttbbs, boardd and mand |
| `web` | saved pages of the PTT web site |
| `lemmy`, `pttbbs-lemmy`, `zk` | stand-ins with fixed answers |
| `mail` | an SMTP server that keeps the mails |

`TRUSTED_PROXIES` has the address of the agent. A second, small container next to it, the *outsider*, sends the requests of the steps with `"outside": true`. The backend does not trust its address.

The modes differ in `IS_ALL_GUEST`:

| Mode | Backend | go-pttbbs | What it is for |
| --- | --- | --- | --- |
| `core` | false | true | the published example settings |
| `full` | false | false | boardd, mand, the list of all boards, the extra binaries |
| `guest` | true | true | the routes for guests only |

The Go versions of the extra binaries cannot read an ini file, so they get the same settings as JSON. Another executable gets the ini file.

## Cases

The files in `cases/` run in the order of their names and share one database. A step is a request, a look at `/metrics` (`"metrics": true`), a new start of the backends (`"restart": true`) or a call of an extra binary (`"run"`, which stops the backend first). `status` is the status that both sides have to answer with, or the exit status of an extra binary. Every step needs it except a restart. A successful answer with an empty `list`, `content` or `keys` is a difference as well, because two empty lists say nothing about how they were made. A step whose list has to be empty says so with `"empty": true`, and the other way round it is a difference when there is something in it. Only an entry in `allowed.json` lets side b answer with another one. `save` keeps a part of the answer, of a mail or of the payload of a token, and `{{name}}` puts it into a later step. After every step the tool compares the answer, the requests to other servers, the mails, all documents and indexes in MongoDB, and all keys in Redis with their time to live.

The path of a request is sent as it is written, so it can be one that is wrong. `headers` takes a string, or a list for several headers of the same name. An empty list leaves out a header that the tool sends by itself, such as `X-Forwarded-For`, whose value is `client` or an address of the case's own.

A step can change something before its request:

- `mint` signs a token with the header and payload given and saves it. `key` is `oidc` or `csrf` for the keys of the backend, `stranger` for another one, or empty for no signature. `"{{in_an_hour}}"` and `"{{an_hour_ago}}"` become numbers.
- `prepare` changes one document (`collection` and `filter` with `set` or `delete`), adds one (`collection` and `insert`), or changes one Redis key (`key` with `pattern` and `with`, or `delete`), for what would otherwise take time or another program. It has to find exactly one. In `full` a background job loads all boards once a minute, but keeps those with a later `update_nano_ts`. A case that needs its change to a board of go-pttbbs for longer than one step sets that to a time in the future, and to 0 in its last step.
- `upstream` has another server fail until the step is over: `answer` with a `status` and `body`, `cut` the body, `close` the connection, `hang`, or `refuse` connections. `method` and `path` limit it to some requests. In a step with `restart` or `run` it is for the background jobs and the extra binaries. How long the backend waited for a server that hangs is compared.
- `padding` puts that many spaces before the `json`, for a large request.

Registering and logging in have limits for each address and user, which are part of what the cases test. Each case has an address of its own for this reason. Only `core` and `full` have the endpoints for accounts. The OIDC flows and the failures of the other servers are in `core`, and the unusual requests in `full` and `guest`.

The background jobs run before the first case. How often a job runs depends on when the run ends, so one side may send the same request more often than the other: by one, or by less than twice as many. `minimum.json` says what the jobs have to leave behind in each mode, as documents and as requests that succeeded. Less than that is a failed run (2), because two sides that do nothing are equal.

`scripts/compare routes` lists the routes that lack a case with success (a status below 400, and not a list that is meant to be empty) or one with failure, for each value of `IS_ALL_GUEST`. The endpoints of the OIDC provider are listed one by one. A route that cannot have both is in `uncovered.json` with the reason. The command exits with 1 when there is a gap without a reason, or a reason without a gap.

## Differences

`rules.json` lists the values that may differ, such as times and random tokens. A rule names the field, the pattern of the value, and the reason. Its kinds are:

- `time` and `number`: the two values may be `within` that distance (seconds for a time). A time also needs the same format, time zone and precision on both sides. With `jobs`, a time that a background job wrote may be from any of the starts before the first case, because chance decides which start gets to it.
- `random`: each value has one partner on the other side for the whole run. A token in an answer therefore has to be the one in Redis and in the mail.
- `jwt`: the content and the signing key are compared, with rules of their own.
- `jwe`: an encrypted token, such as the code of an OIDC login. The header and the lengths of the parts are compared, and the whole token is a random value.
- `hash`: the hash, made as `of` says, of a random value or token. The values that it was made of have to have stood in the same place on both sides.
- `prototext`: one or two spaces between the fields of a message are the same. Go varies them on purpose. Spaces inside a string are compared.

The numbers in `/metrics` are ignored; names, labels, types and help texts are compared.

`allowed.json` lists intended differences between the Go and the Rust version, each with a case (`*` stands for anything), a path, a reason, and the values `a` and `b`. `step` limits an entry to one step of the case; the databases keep a difference for the rest of the run, so it is not for them. For values that change with each run there are `pattern_a` and `pattern_b`, and `note` has to repeat the line that the report prints below the two values. This entry covers a time in UTC, and still reports one that is an hour off:

```json
{"case": "*", "path": "redis.oprefresh.value.exp", "pattern_a": "\".*\\+08:00\"", "pattern_b": "\".*Z\"", "note": "another time zone", "reason": "..."}
```

A run of a backend against itself does not use the file. An entry that no longer occurs fails a run of all modes.

An answer that is in chunks on side a, and has a `Content-Length` with the size of its body on side b, is one difference, `response#framing` or `metrics#framing`. Anything else about these two headers is reported for each of them.

`selftest.json` lists changes that the self-test makes on side b in `core` and `full`, and where each one has to be reported. `later` is for what a change leads to in other steps of the case, with `skipped` for one that cannot run any more. A changed time to live has to end less than 10 seconds before the real one, unless a later step takes the key away: longer than that, and the missing key is a difference too. The self-test then runs `guest` with a go-pttbbs address where nobody listens, on both sides. That run has to fail.

## Exchange

`scripts/compare exchange` starts two backends on each side, which share the databases, the signing key and the key for the codes of the OIDC provider. They take turns with the steps of `core`: two Go versions on side a, and on side b the Go version and the executable. Everything but the requests of the background jobs is compared as in `run`. It then runs once more with the two on side b in the other order.

`exchange.json` lists what one of them has to write (`writes`: `mongo.<collection>` or `redis.<kind of key>`) in the step `write` of a case, and in which step (of `read_case`, when that is another case) the other one has to `read` it. `writes` is empty for a token that no database knows. The turns are chosen to fit. The command prints who wrote and who read each entry, and exits with 1 when one of them did not happen. The progress shows what each step changed, which helps with new entries.

## What is not compared

- The case of header names and the order of different headers.
- The order of the requests to other servers within a step.
- What the extra binaries write to stderr.
- How far apart two times are, up to the `within` of their rule. Two waits for a server that hangs may differ by 1.5 seconds, so a timeout of 10 seconds is not taken for one of 8.
- The default timeout of Redis. The settings use `REDIS_TIMEOUT_MILLI_TS` = 5000 so that a slow machine causes no differences.
