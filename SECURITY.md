# Security Policy

## Supported builds

Security fixes land on `main` and in the official releases at
[github.com/fervorlabs/fervor/releases](https://github.com/fervorlabs/fervor/releases).
Source builds from other branches or forks and repacks are not covered by this
policy.

## Reporting a vulnerability

**Do not open a public issue containing exploit details, tokens, personal data,
or a binary attachment.**

Submit a report with GitHub's **Report a vulnerability** control on the
[Security advisories page](https://github.com/fervorlabs/fervor/security/advisories).
Reports submitted there are not public.

Please include the exact commit, tag or release asset and its SHA-256, your
GPU and driver, the smallest reproduction (or the affected file and line), and
the impact you believe it has. Never attach game files, saves, personal data or
a prebuilt binary.

## Scope

In scope: the Fervor source tree, build scripts, CI workflows, release
packaging and the official release assets.

Out of scope: game files and saves, third-party launchers, repacks, mods,
anti-cheat or DRM bypasses, and issues that need a pirated or modified game
copy.

## Verifying a download

Official assets are the files attached to a release at
[github.com/fervorlabs/fervor/releases](https://github.com/fervorlabs/fervor/releases).
Hash the downloaded **archive before extracting** it (`Get-FileHash
fervor-X.Y.Z.zip -Algorithm SHA256` in PowerShell) and compare it with the
digest GitHub shows for the asset. The zip also carries
`fervor-engine.exe.sha256`, the engine's own hash.
