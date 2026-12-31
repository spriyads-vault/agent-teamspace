#!/bin/sh
# Starts Teamspace on a server, or updates it. It is safe to run again.
#
#   ./start.sh                      uses an address made from this server's IP
#   ./start.sh team.example.com     uses your own domain
#
# Point your domain at this server first, so that it can get a certificate.
set -eu
cd "$(dirname "$0")"
umask 077

[ -e database.sh ] || cp ../database.sh .
if [ ! -e .env ]; then
  # Made here, on the server, so that no other place ever holds them.
  {
    echo "TEAMSPACE_SECRET_KEY=$(openssl rand -base64 32)"
    echo "POSTGRES_PASSWORD=$(openssl rand -hex 24)"
    echo "TEAMSPACE_DB_PASSWORD=$(openssl rand -hex 24)"
    # Only someone with this can create the first company here.
    echo "TEAMSPACE_SETUP_CODE=${TEAMSPACE_SETUP_CODE:-$(openssl rand -hex 12)}"
  } > .env
fi

if [ -n "${TEAMSPACE_IMAGE:-}" ] && ! grep -q "^TEAMSPACE_IMAGE=" .env; then
  echo "TEAMSPACE_IMAGE=$TEAMSPACE_IMAGE" >> .env
fi

domain=${1:-$(sed -n 's/^DOMAIN=//p' .env)}
if [ -z "$domain" ]; then
  ip=$(curl -fsS --max-time 10 https://api.ipify.org)
  domain="$(echo "$ip" | tr . -).sslip.io"
fi
grep -v '^DOMAIN=' .env > .env.new
echo "DOMAIN=$domain" >> .env.new
mv .env.new .env

docker compose pull --quiet
docker compose up --detach --remove-orphans
echo "Teamspace is starting at https://$domain"
echo "If this server is new, create your company here. Do not share this link:"
echo "  https://$domain/#/signup/$(sed -n 's/^TEAMSPACE_SETUP_CODE=//p' .env)"
