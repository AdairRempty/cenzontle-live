#!/usr/bin/env bash
# Checks the container image, on its own and behind Caddy with HTTPS.
#   docker build -t tts:test . && bash tests/container.sh
set -euo pipefail
cd "$(dirname "$0")/.."
export TTS_PASSWORD='una contraseña de prueba' DOMAIN=localhost
composed() { docker compose -p tts-test -f compose.yml -f tests/compose.yml "$@"; }
certificate=$(mktemp)
on_exit() {
  [ $? = 0 ] || { docker logs tts-alone || true; composed logs || true; }
  docker rm -f tts-alone > /dev/null 2>&1 || true
  composed down -v > /dev/null 2>&1
  rm -f "$certificate"
}
trap on_exit EXIT

if docker run --rm -e TTS_PASSWORD= tts:test; then echo "FAILED: it opens without a password"; exit 1; fi

# On its own, with the port the hosting service says.
docker run -d --name tts-alone -e PORT=9999 -e TTS_PASSWORD --health-interval 1s tts:test > /dev/null
for _ in {1..20}; do
  health=$(docker inspect -f '{{.State.Health.Status}}' tts-alone)
  [ "$health" = healthy ] && break
  sleep 1
done
[ "$health" = healthy ] || { echo "FAILED: the container does not report itself healthy"; exit 1; }
echo "ok: the container reports itself healthy with PORT=9999"
docker exec tts-alone cenzontle-live --test "Hola a todos" --voice robot --save /tmp/a.wav

# With the real compose.yml. For “localhost”, Caddy signs with an authority of its own.
composed up -d
for _ in {1..20}; do
  # The certificate shows up a moment before Caddy answers: wait for an answer.
  composed cp caddy:/data/caddy/pki/authorities/local/root.crt "$certificate" 2> /dev/null \
    && curl -s -o /dev/null --cacert "$certificate" https://localhost:8813 && break
  sleep 1
done
SSL_CERT_FILE=$certificate python3 tests/server.py https://localhost:8813 "$TTS_PASSWORD"
echo "All good."
