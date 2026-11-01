#!/bin/zsh
# Makes the code-signing identity "SlideGlance E2E" in the login keychain, once per Mac. The
# desktop scenarios sign their scratch app bundle with it on every run (desktop/app.mjs), so that
# macOS sees the same client across builds and keeps the permissions the person gave it (the
# Automation prompt for QuickTime Player, for one). The private key is made in a folder of its own,
# imported into the keychain and deleted; it never enters a repository or a release.
# Importing the key into the login keychain, and the first `codesign` use of it, ask the person
# for the keychain password once.
set -eu
NAME="SlideGlance E2E"
if security find-identity -p codesigning | grep -q "\"$NAME\""; then
  echo "the identity \"$NAME\" already exists"
  exit 0
fi
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
cat > "$work/openssl.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
subjectKeyIdentifier = hash
CNF
pass=$(/usr/bin/openssl rand -hex 16)
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/openssl.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem"
/usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
  -out "$work/identity.p12" -passout "pass:$pass"
security import "$work/identity.p12" -k "$HOME/Library/Keychains/login.keychain-db" \
  -P "$pass" -T /usr/bin/codesign
echo "made the identity \"$NAME\""
