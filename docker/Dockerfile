FROM rust:1.100.1-slim-trixie@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS build
WORKDIR /build

# The version of Rust comes from this file, whatever the image has.
COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY . .
# What /version answers. There is no .git here, so they have to be given.
ARG VERSION=
ARG GIT_VERSION=
RUN PTTBBS_BACKEND_VERSION=${VERSION} PTTBBS_BACKEND_GIT_VERSION=${GIT_VERSION} \
    cargo build --locked --release --bins

# The sections for go-pttbbs are only looked up in /etc/go-pttbbs, and the config names files in both
# directories. One directory with two names lets a file that is mounted there count for everything.
FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
RUN apt-get update && \
    apt-get install --yes --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin pttbbs-backend && \
    mkdir /static /etc/pttbbs-backend && \
    ln -s pttbbs-backend /etc/go-pttbbs

WORKDIR /srv/pttbbs-backend
COPY LICENSE ./
# The templates of the mails are read from docs/etc unless the config names others.
COPY docs/etc docs/etc
COPY docs/etc /etc/pttbbs-backend
COPY docs/config/01-config.docker.ini /etc/pttbbs-backend/production.ini
COPY --from=build \
    /build/target/release/pttbbs-backend \
    /build/target/release/mandloadmanarticles \
    /build/target/release/boarddreadcontent \
    ./

USER 10001
CMD ["/srv/pttbbs-backend/pttbbs-backend", "-ini", "production.ini"]
EXPOSE 3457
