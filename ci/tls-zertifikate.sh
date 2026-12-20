#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Test certificates for the TLS tests of the database (tests only; in operation
# Let's Encrypt, ADR-15). Legt in <ordner> an:
#   ca.pem, server.pem, server.key (server for localhost and 127.0.0.1) foreign-ca.pem (second CA
#   that does not trust the server)
set -euo pipefail
D="${1:?Aufruf: ci/tls-zertifikate.sh <ordner>}"
mkdir -p "$D"
cd "$D"
ec() { openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$1" 2>/dev/null; }

ec ca.key
openssl req -x509 -new -key ca.key -sha256 -days 2 -subj "/CN=PPCShop Test-CA" \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" -out ca.pem
ec fremd-ca.key
openssl req -x509 -new -key fremd-ca.key -sha256 -days 2 -subj "/CN=Fremde Test-CA" \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" -out fremd-ca.pem

ec server.key
openssl req -new -key server.key -subj "/CN=localhost" -out server.csr
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=critical,CA:FALSE\n' > server.ext
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -sha256 \
  -extfile server.ext -out server.pem 2>/dev/null
chmod 600 server.key
rm -f server.csr server.ext ca.srl
