# Security Policy

LTX handles trading keys and signs transactions, so security reports are taken seriously.

## Reporting a vulnerability

Please do **not** open a public issue for security problems. Use GitHub's
[private vulnerability reporting](../../security/advisories/new) for this repository instead.

Include what you found, how to reproduce it and the potential impact. You will get a response as soon as possible.

## Scope

- Key handling (Keychain, agent keys, API wallet import, Ledger, Phantom bridge)
- Signing and signature verification
- Risk engine bypasses (orders signed without passing the risk check)
- Network access outside the documented allowlist
- Anything that could leak secrets into logs, the database or the web view

## Supported versions

Only the latest release receives security fixes.
