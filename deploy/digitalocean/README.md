# DigitalOcean Droplet / Marketplace candidate

This API needs persistent WhatsApp authentication files. Use a Droplet with
Docker volumes. App Platform's ephemeral filesystem is unsuitable for the current
storage implementation. This package is a candidate, not a published Marketplace app.

## Install on a fresh Ubuntu 24.04 Droplet

Publish these repository changes first. Copy `install.sh` onto the Droplet, then:

```sh
sudo env SOURCE_REF=FULL_PUBLISHED_COMMIT_SHA bash install.sh
```

The installer builds the locked Rust and Node dependencies, starts one API
instance, enables the SSH firewall rule, and retains sessions in a Docker volume.
Re-run with a new published commit to upgrade. Never run `docker compose down -v`
unless you intend to delete all WhatsApp sessions. Back up the sessions volume
while the API is stopped. Droplet deletion also deletes its local volumes.

From your workstation:

```sh
ssh -L 8085:127.0.0.1:8085 root@DROPLET_IP
curl http://localhost:8085/healthz
```

For physical handset access, configure Nginx with authentication and TLS using
the main README as a compatibility reference. The API currently has no built-in
access control; device IDs alone are not credentials. Do not expose port 8085
publicly. The supplied installer deliberately provides private access initially.
The health endpoint checks HTTP availability; it does not verify WhatsApp pairing.

## Build a Marketplace snapshot candidate

Requires Packer, a DigitalOcean account and a token in `DIGITALOCEAN_TOKEN`.
Packer creates a billable temporary Droplet and a retained snapshot.
Run from the repository root, after publishing the changes:

```sh
packer init deploy/digitalocean/baileys.pkr.hcl
packer fmt -check deploy/digitalocean/baileys.pkr.hcl
packer validate -var "source_ref=$(git rev-parse HEAD)" deploy/digitalocean/baileys.pkr.hcl
packer build -var "source_ref=$(git rev-parse HEAD)" deploy/digitalocean/baileys.pkr.hcl
```

The snapshot is only a candidate. Before submitting, integrate and run the current
DigitalOcean partner cleanup and image validation scripts from
https://github.com/digitalocean/marketplace-partners. Ensure the final snapshot
contains no SSH credentials, build credentials, WhatsApp sessions, or personal
logs. Test a fresh Droplet from the sanitized snapshot, including reboot,
health endpoint, pairing, and session persistence. Never pair a WhatsApp account
on the image that will be submitted.

Register at https://marketplace.digitalocean.com/vendors and submit the validated
snapshot through the Vendor Portal. The first listing requires DigitalOcean's
vendor review. A snapshot build does not create a public listing.

## Listing draft

- Name: Baileys-J2ME Multi-Device Bridge
- Summary: Self-hosted bridge connecting J2ME and BlackBerry clients to WhatsApp.
- Base OS: Ubuntu 24.04 LTS
- Components: Rust API, Node.js 24, Baileys, Docker; Nginx installed for proxy setup.
- Storage: Persistent local Docker volume for WhatsApp credentials and history.
- Initial access: SSH tunnel; authenticated TLS proxy required for remote clients.
- Suggested starting size: 2 vCPU / 4 GiB; capacity must be measured per workload.

Before submission supply a license for the repository, vendor/company identity,
support contact, privacy policy, product logo and public documentation URL.
The package does not claim affiliation with WhatsApp or Meta.
