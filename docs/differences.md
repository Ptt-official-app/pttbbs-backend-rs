# Differences from the Go version

Everything not listed here behaves like the Go version, including its bugs.

The reference is the Go version built with `-tags docker`. The tag selects the PttBBS constants of go-pttbbs, for example `MAX_BOARD`: 20000 with the tag and 100 without it. Build a Go binary that is compared with the Rust version with the same tag.

## Text and lists

- `Utf8ToBig5`: a character that Big5 does not have, including invalid UTF-8, becomes `0xFF 0xFD`.
- The number of articles or comments of a user that are read at once may differ.

## Limits of the Go-compatible encoding

None of these happens with a request or document that the frontend, PttBBS or the Go version produces.

- Invalid UTF-8 in a query string, form or path becomes U+FFFD when it is decoded. Go keeps the bytes.
- When a board name is longer than 13 bytes and the cut falls inside a multi-byte character, the incomplete bytes in the board id become U+FFFD.
- A malformed `Content-Type` or multipart body gets a different error message.
- Hexadecimal floats in a query or form are rejected.
- The `ui_locales` of an OIDC request are only checked for their form. Go also drops codes that are not registered and replaces outdated ones, such as `iw` with `he`. Nothing reads the stored value.
- A map is stored in MongoDB with sorted keys. The Go order is random.
- A value of a type that holds any JSON (`any` in Go) may have 128 levels of arrays and objects, counted from the outermost one. A deeper one is the error `invalid character '[' exceeded max depth` when read from JSON, and `exceeded max depth` when read from or written as BSON or written as JSON. Go reads 10,000 levels of JSON and has no other limit; Rust would overflow its stack and end the process. MongoDB stores 100 levels at most. Fields that the backend does not know may have 10,000 levels in both versions.
- Two parameters of an OIDC request whose names only differ in their case, such as `state` and `STATE`: the last one in byte order counts. In Go it is a random one. Of `token` and `RevocationRequest.token`, which Go takes for the same field, the first counts unless it is empty.
- The errors about the time of an OIDC client assertion print times in UTC. Go prints them in the time zone of the server, and wraps the years of times that are out of the range of its clock.
- The error about a stored OIDC redirect URI with a malformed IPv6 address always ends with `unable to parse IP`. Go names the problem.
- Of the keys that can be embedded in the header of an OIDC token (`jwk`), only public Ed25519 keys are accepted, and `x5c` must be empty. Nothing uses either.
- A `multipart/form-data` body may have 42 MiB. Go writes larger files to the disk.
- When the user info endpoint fails because of the storage, the answer of the Rust version is `{}`. That of Go has other content.
- NaN and infinity in a stored field of such a type are errors when they are read. Go reads them, and only fails when it writes them as JSON.

- An invalid file in `OIDC_OP_SIGNING_KEY_FILE` stops the start as in Go, but the error has another text when the content is a PEM block without a readable PKCS#8 key.
- When an OIDC request ends in a panic, the 500 has none of the headers that the endpoint had set before.

## Limits of the config file

- Only ini files are read. Go would also accept the other formats of viper, such as YAML and TOML.
- Two sections or keys with the same name in a different case, a section named `[default]`, and a section or key with a dot in its name are only supported as long as they do not overlap with another entry.
- The files of the board lists (`BRDNAME_WHITE_LIST_MAP_FILENAME` and `BRDNAME_BLACK_LIST_MAP_FILENAME`) may only contain numbers as YAML 1.2 writes them. A file with one like `010` or `1_000` is refused.
- `EMAIL_JWT_SECRET` and `CSRF_SECRET` must not be empty. The Rust version accepts no token when the secret for it is empty. Both have a default.
- `MAX_2FA_TOKEN_STR_PROMPT` may contain the verb `%d`, also with a width such as `%06d`. Other verbs of Go are not supported.
- `%(name)s` references that form a circle stop after a number of steps.

## Other programs

- The usage that `-h` or a wrong flag prints, also that of `pttbbs-backend`, is one line that starts with `usage: `.
- `mandloadmanarticles` and `boarddreadcontent` read an ini file, like `pttbbs-backend`, and look for it in the same directories.
- `mandloadmanarticles` always puts one space between the fields of an entry.
- `boarddreadcontent` tells what is wrong with a `-file` without a `/`. The exit status is 2 in both versions, but the text differs.

## Metrics

- There are no `go_*` metrics, because there is no Go runtime to report on.
- `/metrics` always answers in the text format, uncompressed. It ignores the formats, the escaping and the compression that the client asks for. Large numbers are written without an exponent.

## Requests

None of these happens with a complete request of a browser.

- **Refused targets**: `<`, `>` or a backtick in a path, `"`, `<` or `>` in a query, and bytes that are not UTF-8 are status 400 with an empty body, unless they are percent-encoded. Such a request is not in the access log or the metrics, like the others that are refused because they are not valid HTTP. The bodies of these answers are always empty.
- **Other refused requests**, also with status 400: an HTTP version other than 1.0 and 1.1 (505 in Go), a header that goes on in the next line, a `Transfer-Encoding` in HTTP/1.0 or one that does not end with `chunked` (501 in Go), and the targets `http:///x`, `http:/x`, `x:/x` and `a.example:80`.
- **Accepted requests**: empty lines before a request are skipped, and an `Expect` other than `100-continue` is ignored. Go answers with 400 and 417.
- **Status lines**: the text after the status 416 is always the name of the status. The body still has the reason.
- **Limits**: a request may have 100 headers and about 400 KB of them (status 431), and 65,534 bytes of path and query (status 414). A `Content-Length` from 2^63 to 2^64 - 1, which is a 400 in Go, is accepted or a 431.
- **Other targets**: a `#` and what follows it are dropped. An absolute URL without a path, such as `GET http://example.com`, gets the answer for `/`.
- **Broken bodies**: when the connection or the encoding of a body breaks, the status is 400, and the connection ends after the answer even if that does not say `Connection: close`. When the client has closed its sending side, the answer says so and Go's does not. The error text of a body that takes too long is only `i/o timeout`, without the addresses. When the chunks of a body are malformed, the `Msg` of the 400 is always `error reading a body from connection`; that of Go names the problem, such as `invalid byte in chunk length`. Go stops reading at the end of a JSON value, and answers a login with a broken body with 401.
- **Both `Content-Length` and `Transfer-Encoding: chunked`**: the body is read as chunks in both versions. The Rust version closes the connection after the answer, which says `Connection: close`; Go keeps it open.
- `CONNECT` gets no body.
- **Large answers**: an answer of more than 2048 bytes has a `Content-Length`. Go sends it in chunks. The answer to a `HEAD` request for a page of that size has it too; that of Go has no length.
- **Incomplete requests**: when the client closes its sending side before the headers are complete, or a first line is still incomplete when the time for the request is over, the connection ends without an answer. Go answers with 400.
- **Time for a request**: the time for the next request starts again with the first bytes that arrive after an answer, also when the request had begun to arrive before that answer. A body that has arrived in time can still be read after the time is over; Go reports `i/o timeout`.
- **Unread bodies**: when more than 256 KB of a body are left and the next request follows it, the connection is closed at once. Go waits 500 ms before it closes the connection.
- **Static files** whose names are not valid UTF-8 are not served. The outdated date format of RFC 850 has to end with `GMT` or `UTC` in `If-Modified-Since`, `If-Unmodified-Since` and `If-Range`.
- **Regular expressions** in `ALLOW_ORIGINS` have the syntax of the Rust crate `regex`. `\d`, `\w` and `\b` also know the digits and letters outside of ASCII; `[0-9]` and `[0-9a-z_]` are the same in both versions.

## Log

- Neither the log nor the access log has colors, also in a terminal.
- A panic is one line in the log, with the place in the source and the message. Go adds the stack, and the request when a handler panics.
- The time of a request in the access log and the metrics ends when the answer begins. Go also counts the time to send the body.
- The record of a login has its time as RFC 3339, such as `2026-01-02T03:04:05.678+08:00`. Go writes `2026-01-02 03:04:05.678 +0800 CST`.

- The messages about signals, panics of a background job and the shutdown have the same format as the others. Go writes them with its package `log`, such as `INFO: 2026/01/02 03:04:05 logger.go:28: All jobs completed successfully`.

## Start and shutdown

- `HTTP_HOST` and `METRICS_HOST` need a number as the port. Go also accepts names such as `http`. The error about an unknown host does not name the DNS server.
- An address for all interfaces, such as `:3457`, only accepts IPv4 and IPv6 when the system lets an IPv6 socket do both, which is the default of Linux (`net.ipv6.bindv6only`).
- After SIGTERM or SIGINT, a connection that has not sent anything yet is closed at once, so the program can end up to 5 seconds earlier than the Go version. A connection whose first request has only partly arrived still gets its answer. Go closes it.

## MongoDB and Redis

- **Error texts**: an unreachable MongoDB or Redis, a lost connection and a timeout of the driver have other texts. When MongoDB refuses a document, the details of the validation are not in the text.
- **Text that is not valid UTF-8** can be written to MongoDB and read back, but a filter to find, count or delete documents that contains it is an error. In a value from Redis, it becomes U+FFFD.
- **Times in Redis** that the backend takes from its clock are written in UTC, not in the time zone of the server. Both versions read either.
- **MongoDB version**: 4.4 or newer is required.
- **Redis connections**: when a command times out while it waits for a new connection, connecting goes on for up to a second, and the connection is kept for the next command. When all connections are in use and commands have waited for most of `REDIS_TIMEOUT_MILLI_TS`, those that still have time left go first. After many failed attempts to connect, the client keeps trying for every command. `REDIS_HOST` has to be `host:port` with a number as the port.

## Requests to upstream servers

- **HTTP requests** to go-pttbbs, Lemmy and the PTT website have the additional header `Accept: */*`.
- **Refused URLs**: a URL with a `.` or `..` path segment, or with characters that the HTTP client would encode in another way, is not sent. The result is status 500 with `unsupported path or query in URL`.
- **HTTP connections**: a GET is sent again when the connection closes before the response headers are complete, at most three times in all and within the usual timeout. Go only does so on a connection that it has used before, so a server that closes every connection sees up to three requests instead of one.
- **HTTP redirects**: `Authorization` is not sent on to another port or scheme of the same host, nor to a subdomain. A GET after a 301, 302 or 303 keeps the `Content-Type` header.
- **Unusual HTTP responses** are handled differently: more than 100 headers or about 600 KB of them, the version `HTTP/2.0` in the status line, invalid headers, an upper-case `Content-Encoding`, gzip in several members, and an invalid `Location`.
- **HTTP error texts**: an unknown host is reported without the DNS server, a failed read without the addresses, and too many redirects with the first URL instead of the last one. A malformed response has another text.
- **Proxy to the ZK verifier**: the additional `Accept: */*`, the refused URLs, the repeated GET and the unusual responses are as described above, but every failure is status 502 with an empty body. Trailers and interim responses such as 103 are not passed on, and a protocol switch (101) is a 502. A response without a `Content-Type` stays without one. The status line of a status that HTTP does not define ends with `<none>`, and that of 203, 413, 414 and 416 has another text. The body of a request with `Expect: 100-continue` is sent without waiting for the verifier to ask for it. When the verifier answers before it has the whole body, the client gets the answer at once; Go first reads up to 256 KB of what the client still sends. If more than that is left, the connection is closed without announcing it with `Connection: close`. It may stay open when up to about 1.5 MB are left and arrive quickly. An unusable `ZK_PREFIX` can be a 502 where Go answers 500. When the client closes its sending side or goes away before the answer, the request to the verifier goes on, and a client that still reads gets its answer; Go cancels the request and answers with 502.
- **gRPC connections** to boardd and mand: the `user-agent` is `tonic/...` and not `grpc-go/...`. After a failed connection, the next call connects again at once; Go waits first. `HTTPS_PROXY` is not used. `GRPC_HOST` has to be `host` or `host:port`, without a scheme such as `dns:///`.
- **gRPC errors**: a lost connection, a timeout while connecting and an answer that is not gRPC have other texts, and the last one can have another code.
- **E-mail**: `EMAIL_SERVER` has to be `host:port` with a number as the port. The mail server has to end its lines with CRLF; after a line that ends with LF alone, the Rust version keeps waiting. STARTTLS checks the certificate of the mail server against the Mozilla root certificates in the binary, not those of the system, so a private CA is not accepted. A server that does not know `EHLO` is not greeted with `HELO`. The lines of a refusal may be joined with spaces in the error text.
