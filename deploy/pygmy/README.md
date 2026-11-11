# Pygmy API credentials

The deployed service loads `BAILEYS_AUTH_USERNAME` and `BAILEYS_AUTH_PASSWORD`
from `/etc/baileys-j2me/auth.env` (root-owned, mode 600), using
`/etc/systemd/system/baileys-j2me.service.d/auth.conf`.

Do not commit the credential file. Enter the same credentials in Members when
compiling WhatsApp J2ME: HTTPS, `bridge.orbit.lacorte.dev`, port 443, API path `/`.
The phone must trust the Orbit Bridge root certificate.

Authentication runs inside Baileys, before device API handlers. Missing or wrong
credentials return HTTP 401 and a Basic challenge. All aliases forwarded to this
service receive the same protection. The root metadata and `/healthz` are public;
Orbit catalog, installers, certificates and the website are separate services.

After changing the private credential file, restart `baileys-j2me`. Apps compiled
with older credentials must be recompiled. Device keys continue to protect the
per-device protocol and are independent of this shared API login.
