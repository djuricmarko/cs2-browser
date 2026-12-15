# Security Policy

## Supported versions

Only the latest release receives security fixes.

| Version | Supported |
|---|---|
| Latest release | ✅ |
| Older releases | ❌ |

## Reporting a vulnerability

Please **do not** report security vulnerabilities through public issues, discussions or pull requests.

Report them privately through GitHub instead:
[**Report a vulnerability**](https://github.com/djuricmarko/cs2-browser/security/advisories/new)
(Security tab → *Report a vulnerability*).

Please include:

- what the issue is and what an attacker could do with it,
- steps to reproduce, or a proof of concept,
- the version and operating system you tested on.

You should receive a first response within 7 days. Once the issue is confirmed, a fix is prepared in
a private advisory and released as soon as possible. You will be credited in the advisory unless you
prefer otherwise.

## Scope

Things that are especially relevant for this project:

- crafted A2S responses from a malicious game server (parsing, memory or resource exhaustion),
- handling of the Steam Web API key stored in `config.toml`,
- the `steam://connect` links the app opens.
