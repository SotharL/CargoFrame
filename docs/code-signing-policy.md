# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

_Status: applied for. Until the project is accepted, the Windows installer is not signed (Windows says the publisher
is unknown); this page says what will be signed and how, and applies from the first signed release._

## What is signed

| File | Signed | Publisher shown by Windows |
|------|--------|----------------------------|
| `CargoFrame-Setup.exe` and its copy with the version in the name (`CargoFrame-<version>-windows-x64-setup.exe`) | Yes | SignPath Foundation |
| `CargoFrame.exe`, the program inside the installer | Yes | SignPath Foundation |
| The Linux package (`CargoFrame-<version>-linux-x64.tar.gz`, its AppImage and scripts) | No: check it against `SHA256SUMS.txt` in the same release | — |

Only CargoFrame's own programs are signed with this certificate, built from this repository's own source. Libraries
built into the program keep their own licenses ([third-party licenses](third-party-licenses.md)); programs CargoFrame
can download for you (ffmpeg, the Claude app) are not part of the release and are not signed by this project.

## How a release is signed

1. A release is built by the [release workflow](../.github/workflows/release.yml) on GitHub's own runners, from a
   commit of the `main` branch of [SotharL/CargoFrame](https://github.com/SotharL/CargoFrame). Nothing built on a
   personal computer is ever signed.
2. The workflow sends the built files to SignPath, which checks that they come from that workflow and repository.
3. An approver approves the signing request in SignPath, for each release by hand.
4. The signed files are checked (signature present and valid) and put in a **draft** release with
   `SHA256SUMS.txt`. A person reads the draft and publishes it.

## Team roles

| Role | Who | Does |
|------|-----|------|
| Author (committer) | [SotharL](https://github.com/SotharL) | Changes the source; trusted without further review |
| Reviewer | [SotharL](https://github.com/SotharL) | Reviews every change from someone else (a pull request) before it is merged |
| Approver | [SotharL](https://github.com/SotharL) | Approves each signing request |

Changes written with an AI coding assistant are made at the owner's request, pass the same checks
([AGENTS.md](../AGENTS.md), `scripts/dev/check.sh all` and CI on Windows and Linux), and are merged under the owner's
account. Everyone with one of these roles uses two-factor authentication on GitHub and on SignPath.

## Privacy

CargoFrame sends nothing to any computer that you did not set up, and nothing at all until you press a button that
sends it. What it sends, to whom and when, what it keeps, and the changes it makes to your system:
[privacy policy](privacy.md).

## Reporting a problem

A signed file that seems wrong, or a misuse of the certificate: report it privately as
[`.github/SECURITY.md`](../.github/SECURITY.md) says, or to SignPath Foundation.
