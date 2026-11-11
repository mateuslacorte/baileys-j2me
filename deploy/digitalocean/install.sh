#!/usr/bin/env bash
set -euo pipefail
[[ $(id -u) == 0 ]] || { echo "Run as root" >&2; exit 1; }
: "${SOURCE_REF:?Set SOURCE_REF to the full published Git commit SHA}"
[[ "$SOURCE_REF" =~ ^[0-9a-f]{40}$ ]] || exit 1
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y docker.io docker-compose-v2 git nginx ufw
systemctl enable --now docker
if [[ ! -d /opt/baileys-j2me/.git ]]; then
  git clone https://github.com/mateuslacorte/baileys-j2me.git /opt/baileys-j2me
fi
cd /opt/baileys-j2me
git fetch origin "$SOURCE_REF"
git checkout --detach "$SOURCE_REF"
docker compose build
# Keep public access closed; customers may use an SSH tunnel immediately.
# docker's published port is explicitly bound to loopback in compose.yaml.
docker compose up -d --wait --wait-timeout 120
curl --fail http://127.0.0.1:8085/healthz
ufw allow OpenSSH
ufw --force enable
cat > /etc/motd <<'EOF'
Baileys-J2ME API
API listens privately on 127.0.0.1:8085. From your computer:
  ssh -L 8085:127.0.0.1:8085 root@DROPLET_IP
Then open http://localhost:8085/healthz
For handset access, configure an authenticated TLS reverse proxy first.
Docs: /opt/baileys-j2me/deploy/digitalocean/README.md
EOF
