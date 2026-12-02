# Signing

Two separate keys are involved. Both are created on **your** machine, never in this repository
and never by an automated session.

| Key | Purpose | Where the private part lives | Public part |
|-----|---------|------------------------------|-------------|
| Code-signing certificate (`.pfx`) | Signs the Windows installer and app | Repository secrets `WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD`, plus your offline backup | `.cer`, given to testers if they want to trust it |
| Update-signing key pair (Tauri) | **Not used yet.** The updater checks the SHA-256 in the release's `SHA256SUMS.txt`. Reserved for a signed update manifest | Repository secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, plus your offline backup | `.pub` file, copied into `tauri.conf.json` and committed |

## The certificate: SignPath Foundation (Dec 2026)

Publicly trusted code-signing keys must stay on a hardware or cloud key store, so a `.pfx` in a repository secret
works only with a self-signed certificate, which Windows still calls unknown. The project applied to
[SignPath Foundation](https://signpath.org/), which signs open-source releases for free: the certificate is issued
to SignPath Foundation (the publisher Windows shows), the files are built by the release workflow and sent to
SignPath, and the owner approves each release there. The rules the project keeps for it are in the
[code signing policy](code-signing-policy.md) and the [privacy policy](privacy.md). Azure Artifact Signing (your own
name as publisher, about $10 a month) is open only to individuals in the USA and Canada and to organisations in some
countries; a certificate bought from a certificate authority needs a cloud key store to sign on GitHub's runners.

Once accepted, the workflow change is: build `CargoFrame.exe`, have it signed, pack the installer, have the
installer signed (two approvals per release), then the checks and the draft as today. `sign.ps1` and its `.pfx`
secrets stay for a self-signed test certificate.

## What is signed

- The **installer** is signed by the release workflow (`scripts/windows/sign.ps1`) when the
  secrets `WINDOWS_CERT_PFX_BASE64` and `WINDOWS_CERT_PASSWORD` exist. Without them the workflow
  still builds an unsigned installer and says so in the log.
- The **program inside the installer** (`CargoFrame.exe`) is **not signed yet**. Windows shows the
  publisher on the installer, but SmartScreen and security tools may still treat the installed
  program as unknown. Signing it means signing before the installer is packed; that is the first
  thing to add when a trusted certificate replaces the self-signed one.
- The Linux package is not signed. Publish `SHA256SUMS.txt` (the release draft includes it).
- None of this has run with a real certificate yet.

## Now

- The installers are not signed yet. Windows shows an "unknown publisher" warning (*More info*, *Run anyway*); the
  release publishes `SHA256SUMS.txt` to check a download against.
- "Check for updates" (Settings, System) reads the public releases with no token (a private copy needs a read-only
  token, kept in the credential store). The daily automatic check is **off** by default. Running a newer installer by
  hand also upgrades in place and keeps the settings.
- Generate both with `scripts/windows/new-signing-material.ps1`, then run the `gh secret set`
  commands it prints.

## The update key cannot be replaced casually

The public key is built into every installed copy. If the private key is lost or leaked, copies
already installed can no longer be updated automatically and testers must reinstall. Keep an
offline, encrypted backup, and do not paste the key into chats, tickets or issues.

## Still to do

The repository is public (26 Nov 2026): its history was scanned for secrets and personal paths (none), OAuth clients
use PKCE with no secret, `.github/SECURITY.md` is there and the project is open source (MIT OR Apache-2.0). What remains:

1. A publicly trusted code-signing certificate in place of none, and the program inside the installer signed too.
2. A signed update manifest on top of the checksum file.
