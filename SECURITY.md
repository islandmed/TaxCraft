# Security

TaxCraft handles sensitive financial information, so it is built to keep that information on your device.

## Reporting a problem

**Please don't open a public issue for a security problem.** Use GitHub's private reporting instead:
**Security > Advisories > Report a vulnerability**. Include the version, the steps to reproduce it, and what it could
expose. Never include a real SSN, SIN or tax slip.

## How it's built

- **Your data stays local.** The desktop app and command line tool make no network connections. The web app calculates
  everything in your browser, and its content security policy blocks it from contacting any other site. It sends only
  anonymous visit counts to taxcraft.app (see [PRIVACY.md](PRIVACY.md)).
- **Memory-safe code.** Every crate uses `#![forbid(unsafe_code)]`.
- **Exact money.** Amounts are whole cents, never floating point.
- **Careful with files.** Slips are limited to 25 MiB, symbolic links are refused, and temporary images are deleted right
  after reading.
- **Private saves.** On Linux and macOS, saved returns are readable only by you. You can also encrypt them with a
  passphrase (Argon2id and AES-256-GCM).
- **Dependency rules.** [deny.toml](deny.toml) lists the licences and sources allowed, for use with `cargo-deny`.
