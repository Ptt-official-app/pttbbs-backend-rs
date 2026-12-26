# pttbbs-backend-rs

[English](README.md) | [正體中文](README.zh-TW.md)

用 Rust 寫的 PTT 中介應用層，位在用戶端與 PttBBS 之間。它提供看板、文章、推文和使用者的 HTTP API，把已知的資料存在 MongoDB 與 Redis，其餘的向 [go-pttbbs](https://github.com/Ptt-official-app/go-pttbbs) 取得。

這個專案移植自 Go 版的 [pttbbs-backend](https://github.com/Ptt-official-app/pttbbs-backend)，對應的 commit 是 [`9ca41f3`](https://github.com/Ptt-official-app/pttbbs-backend/commit/9ca41f340b5d151b80c09ce53547cfee0b247d6b)（`v0.45.5` 之後四個 commit）。兩版的路由和回應相同，讀同樣的 ini 設定檔，MongoDB 與 Redis 裡的資料也能共用。行為不同的地方列在 [docs/differences.md](docs/differences.md)（英文）。

## 需要的東西

建置需要 Linux、[rustup](https://rustup.rs) 和 C 編譯器。rustup 會安裝 `rust-toolchain.toml` 指定的 Rust 版本。

執行需要：

- go-pttbbs，以及它後面的 PttBBS
- MongoDB 4.4 以上
- Redis
- [pttbbs](https://github.com/ptt/pttbbs) 的 boardd 和 mand，後端透過 gRPC 向它們載入文章與精華區
- SMTP 伺服器，用來寄註冊和登入的信

MongoDB 有回應，後端就能啟動。其他服務還沒起來時，用到它的請求或背景工作會失敗，等服務起來就恢復。

## 建置

```sh
cargo build --release
```

完成後 `target/release` 裡有三支程式：

| 程式 | 用途 |
| --- | --- |
| `pttbbs-backend` | 伺服器 |
| `mandloadmanarticles` | 印出 mand 回傳的精華區目錄內容 |
| `boarddreadcontent` | 印出 boardd 回傳的文章 |

每支程式都可以用 `-h` 查看參數。

## 設定

用 `-ini <檔名>` 指定設定檔。後端先找 `/etc/go-pttbbs`，再找目前目錄。它也會找 `/etc/pttbbs-backend`，但檔案不能只放在這裡，因為 `[go-pttbbs:...]` 各區段不會從這個目錄讀取。`docs/config` 裡有兩份可以拿來改：

| 檔案 | 適用情況 |
| --- | --- |
| `docs/config/02-config.run.ini` | 在本機執行，除了 boardd，其他服務也在 localhost |
| `docs/config/01-config.docker.ini` | 在 Docker 裡執行，其他服務的主機名稱是 `mongo`、`redis` 等 |

### 密鑰

設定檔沒有設定的密鑰，會用原始碼裡公開的預設值。兩份檔案都沒有設定全部的密鑰，所以只換掉檔案裡現有的值並不夠。開放給別人連線之前，要自己設定：

| 設定 | 區段 | 用途 |
| --- | --- | --- |
| `OIDC_OP_KEY` | `[pttbbs-backend:types]` | 加密 OIDC 登入的 code 和 token |
| `CSRF_SECRET` | `[pttbbs-backend:types]` | 簽署 CSRF token |
| `EMAIL_JWT_SECRET` | `[go-pttbbs:api]` | 簽署更改 email 信件裡的連結。簽署和驗證都由 go-pttbbs 負責，所以要在 go-pttbbs 的設定裡更換，這裡填同樣的值 |
| `LEMMY_ADMIN_PASSWORD` | `[pttbbs-backend:types]` | 使用 Lemmy 時，`LEMMY_ADMIN` 這個帳號的密碼 |
| `OIDC_OP_SIGNING_KEY_FILE` | `[pttbbs-backend:types]` | 簽署 access token 的金鑰檔。沒有設定時，每次啟動都會產生新的金鑰，之前發出的 token 就會失效 |

在設定檔裡的寫法如下。請把這些行加進檔案現有的區段，已經有的就直接換掉：

```ini
[pttbbs-backend:types]
OIDC_OP_KEY = <隨機值>
CSRF_SECRET = <隨機值>
LEMMY_ADMIN_PASSWORD = <Lemmy 帳號的密碼>
OIDC_OP_SIGNING_KEY_FILE = /etc/pttbbs-backend/oidc-signing.pem

[go-pttbbs:api]
EMAIL_JWT_SECRET = <隨機值>
```

產生隨機值和簽章金鑰的指令：

```sh
openssl rand -hex 32
openssl genpkey -algorithm ed25519 -out oidc-signing.pem
```

後端沒有用到 `JWT_SECRET`、`REFRESH_JWT_SECRET`、`ACCESS_TOKEN_SECRET` 和 `REFRESH_TOKEN_SECRET`。go-pttbbs 有自己的 `JWT_SECRET`，要在 go-pttbbs 那邊更換。`[go-pttbbs:...]` 各區段的其他值也要跟 go-pttbbs 的設定一致。

### 其他服務的位址

go-pttbbs 的位址是 `[pttbbs-backend:types]` 的 `GO_PTTBBS_PREFIX`，預設是 `http://localhost:3456/v1`。兩份檔案都沒有設定它，在 Docker 裡執行時要在該區段加上這一行：

```ini
GO_PTTBBS_PREFIX = http://go-pttbbs:3456/v1
```

boardd 和 mand 的位址各有自己的區段，預設是 `localhost:5150` 和 `localhost:5151`。兩份檔案都把 boardd 設成 `go-pttbbs:5150`，也都沒有 mand 的區段。使用 `02-config.run.ini` 時，要改 boardd 的位址：

```ini
[pttbbs-backend:boardd]
GRPC_HOST = localhost:5150
```

在 Docker 裡執行時，要加上 mand 的區段，填 mand 在網路裡的主機名稱。如果跟 boardd 一樣是 `go-pttbbs`：

```ini
[pttbbs-backend:mand]
GRPC_HOST = go-pttbbs:5151
```

### 路徑和 port

設定檔裡的相對路徑從目前目錄算起，所以使用 `02-config.run.ini` 時，要在 repo 的根目錄執行。伺服器的位址是 `[pttbbs-backend:types]` 的 `HTTP_HOST`，兩份檔案都用 port 3457。有設定 `METRICS_HOST` 時，可以從該位址的 `/metrics` 取得 Prometheus 指標。

## 執行

在本機執行時，MongoDB 和 Redis 要開在各自的預設 port：

```sh
target/release/pttbbs-backend -ini docs/config/02-config.run.ini
```

API 開在 port 3457。下面這個請求不需要 go-pttbbs：

```sh
curl http://localhost:3457/api/
```

收到 SIGINT 或 SIGTERM 時，伺服器會先處理完進行中的請求再結束。

### Docker

```sh
docker build --file docker/Dockerfile --tag pttbbs-backend-rs \
    --build-arg VERSION="$(git describe --tags --always)" \
    --build-arg GIT_VERSION="$(git rev-parse --short HEAD)" .
```

兩個建置參數都可以省略，它們的值會跟 go-pttbbs 的版本一起出現在 `/api/version`。

Image 裡的 `/etc/pttbbs-backend/production.ini` 就是 `docs/config/01-config.docker.ini`，`/etc/go-pttbbs` 則是指向同一個目錄的連結。要用自己的設定，就把檔案掛載到同一個位置，並接上找得到那些主機名稱的網路：

```sh
docker run --rm --name pttbbs-backend --network <network> --publish 127.0.0.1:3457:3457 \
    --volume "$PWD/production.ini:/etc/pttbbs-backend/production.ini:ro" pttbbs-backend-rs
```

後端以 UID 10001 的使用者執行，設定檔要讓它讀得到。`OIDC_OP_SIGNING_KEY_FILE` 的檔案也用同樣的方式掛載；openssl 產生的檔案只有擁有者能讀，所以要改成由這個使用者擁有（`sudo chown 10001 oidc-signing.pem`）。靜態檔案從 `/static` 提供，image 裡的這個目錄是空的。另外兩支程式在工作目錄，例如 `docker run --rm pttbbs-backend-rs ./boarddreadcontent -h`。

這個 repo 沒有 Compose 檔。Go 版的 [`docker/docker-compose.dev.yaml`](https://github.com/Ptt-official-app/pttbbs-backend/blob/main/docker/docker-compose.dev.yaml) 可以啟動 go-pttbbs、PttBBS、MongoDB、Redis 和 SMTP 伺服器，但不含 boardd 和 mand。

## 測試

`scripts/check.sh` 會檢查格式、跑 lint 和全部測試，CI 跑的也是它。測試使用真的資料庫：`127.0.0.1:27017` 要有設成 replica set 的 MongoDB 8.2.12，`127.0.0.1:6379` 要有 Redis。有一個測試會讀系統的 MIME 類型，所以要安裝 `shared-mime-info` 套件。有 Docker，而且這兩個 port 沒被占用時，可以這樣啟動：

```sh
scripts/test-databases start
```

有些測試會同時執行 Go 版來比對，所以還需要 Go 1.26 和 Go 版的原始碼：

```sh
git clone https://github.com/Ptt-official-app/pttbbs-backend ~/.cache/pttbbs-rs-ref/pttbbs-backend
git -C ~/.cache/pttbbs-rs-ref/pttbbs-backend checkout 9ca41f3
```

接著跑全部的檢查：

```sh
GO=go scripts/check.sh
```

`GO` 是 Go 執行檔的路徑。原始碼放在別處時，用 `GO_BACKEND_DIR` 指定。

沒有 Go 也可以跑其餘的測試，或只跑其中一部分：

```sh
scripts/test-env cargo test
scripts/test-env cargo test --lib schema::
```

`scripts/test-env` 讓每次執行都有自己的 MongoDB 與 Redis 資料庫，建置目錄也分開，放在 `~/.cache/pttbbs-backend-rs`。用完後，`scripts/test-databases stop` 會移除那兩個容器和裡面的資料。

程式碼的架構和修改時要遵守的事項寫在 [AGENTS.md](AGENTS.md)（英文）。

## 跟 Go 版比對

`scripts/compare` 在 Docker 裡啟動兩個版本，各有自己的 PttBBS 和資料庫。它送出相同的請求，再列出兩邊在回應、儲存的資料和對外請求上的差異。除了 Go 版的原始碼，還需要 go-pttbbs 的：

```sh
git clone --branch v0.26.13 https://github.com/Ptt-official-app/go-pttbbs ~/.cache/pttbbs-rs-ref/go-pttbbs
```

`/api/version` 會回傳建置時寫入的版本，所以建置 Rust 版時要填 Go 版原始碼的版本：

```sh
cd ~/.cache/pttbbs-rs-ref/pttbbs-backend
export PTTBBS_BACKEND_VERSION=$(git describe --tags --always) PTTBBS_BACKEND_GIT_VERSION=$(git rev-parse --short HEAD)
cd -
cargo build --locked --release --bins
```

接著執行比對：

```sh
GO=go scripts/compare run --b "$PWD/target/release/pttbbs-backend"   # Go 版對 Rust 版
GO=go scripts/compare run                                            # Go 版對 Go 版
GO=go scripts/compare exchange --b "$PWD/target/release/pttbbs-backend"   # 兩版輪流讀寫同一組資料庫
GO=go scripts/compare routes                                         # 比對涵蓋的路由
```

執行檔要能在 Debian trixie 上執行。參數和報告的說明在 [tools/compare/README.md](tools/compare/README.md)（英文）。

## 授權

GNU Affero General Public License 第 3 版（`AGPL-3.0-only`），全文在 [LICENSE](LICENSE)。本專案衍生自 Go 版，Go 版同樣採用 AGPL-3.0。取自其他專案的程式碼和檔案，以及它們的授權，列在 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)（英文）。
