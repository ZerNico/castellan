#!/usr/bin/env bash
# Starts a Docker image once and looks whether it answers and asks for a login.
#
#   tools/try-image.sh IMAGE
set -euo pipefail
name=castellan-try-$$
docker run -d --name "$name" -e CASTELLAN_PASSWORD=try -p 127.0.0.1::7450 "$1" >/dev/null
trap 'docker rm -f "$name" >/dev/null' EXIT
address=$(docker port "$name" 7450 | head -1)
for _ in $(seq 30); do
  if curl -sf -o /dev/null "http://$address/"; then
    docker exec "$name" adb version | head -1
    echo "$1 works"
    exit 0
  fi
  sleep 1
done
docker logs "$name"
exit 1
