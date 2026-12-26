# The environment of one side: the libraries of go-pttbbs and the backend, and the daemons boardd
# and mand. No published image has the two daemons, so they are built from the pttbbs source that
# comes with imageptt.
FROM bbsdocker/imageptt:latest AS source

FROM debian:trixie AS daemons
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        bmake g++ gcc libc6-dev libevent-dev libgflags-dev libgrpc++-dev libprotobuf-dev perl pkg-config \
        protobuf-compiler protobuf-compiler-grpc
COPY --from=source /home/bbs/pttbbs /build/pttbbs
WORKDIR /build/pttbbs
# go-pttbbs creates the shared memory that the daemons attach to, so the sizes have to be those of
# its `docker` build tag. The daemons stop when the layout differs.
# The source is older than GCC 14, which rejects some of its pointer conversions by default,
# and than the strlcpy of glibc, which has to be declared before the one of pttbbs.
RUN export LC_ALL=C && \
    sed -i -E \
        -e 's/^#define[ \t]+MAX_USERS.*/#define MAX_USERS (2000)/' \
        -e 's/^#define[ \t]+MAX_ACTIVE.*/#define MAX_ACTIVE (512)/' \
        -e 's/^#define[ \t]+MAX_BOARD.*/#define MAX_BOARD (20000)/' \
        pttbbs.conf && \
    printf '%s\n' '#define HOTBOARDCACHE (128)' '#define USE_EDIT_HISTORY' \
        '#define SAFE_ARTICLE_DELETE' '#define NOKILLWATERBALL' >>pttbbs.conf && \
    export BBSHOME=/home/bbs EXT_CFLAGS=-fpermissive 'EXT_CXXFLAGS=-include string.h' && \
    bmake -C common all && \
    bmake -C util util_var.o && \
    bmake -C daemon/boardd boardd && \
    bmake -C daemon/mand mand && \
    install -D -t /opt/bbs/bin daemon/boardd/boardd daemon/mand/mand

FROM debian:trixie
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        ca-certificates libevent-2.1-7t64 libevent-pthreads-2.1-7t64 libgflags2.2 libgrpc++1.51t64 libprotobuf32t64 && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --gid 99 bbs && \
    useradd --create-home --gid bbs --uid 9999 bbs && \
    ln -sf /usr/share/zoneinfo/Asia/Taipei /etc/localtime
COPY --from=daemons /opt/bbs/bin /opt/bbs/bin
