#!/bin/env bash
# Runs in the environment image: an example BBSHOME, go-pttbbs, and the daemons that read the
# shared memory that go-pttbbs creates.
set -euo pipefail
mode=$1

tar -xzf /seed/bbs.tar.gz -C /home
cd /home/bbs
# In the example the archive (man) of every board is empty, which would leave the archive jobs of the
# backend without work. An article of the board itself fills one.
board=boards/W/WhoAmI
cp -a "$board/M.1672871565.A.6F9" "$board/.DIR" "man/$board/"
# The articles of the example have neither comments nor a place at the bottom of the board.
cp --preserve=timestamps /articles/M.* "$board/"
cat /articles/list >>"$board/.DIR"
cp /articles/bottom "$board/.DIR.bottom"
# A directory of the archive has them as well, for the jobs that go into directories.
entry=$(echo /articles/D.*)
directory=man/$board/$(basename "$entry")
mkdir "$directory"
cp --preserve=timestamps /articles/M.* "$directory/"
cp /articles/list "$directory/.DIR"
cat "$entry" >>"man/$board/.DIR"
chown -R bbs:bbs /home/bbs

as_bbs() { setpriv --reuid bbs --regid bbs --init-groups "$@"; }

as_bbs /opt/go-pttbbs/go-pttbbs -ini production.ini &
if [ "$mode" = full ]; then
    # The daemons end at once when there is no shared memory yet.
    until (exec 3<>/dev/tcp/127.0.0.1/3456) 2>/dev/null; do sleep 0.2; done
    as_bbs /opt/bbs/bin/boardd -D -l 0.0.0.0:5150 &
    as_bbs /opt/bbs/bin/mand --address 0.0.0.0:5151 &
fi
wait
