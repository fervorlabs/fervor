# Issues and bug reports

Read this guide before creating or updating a GitHub issue or bug report.

## Issue and bug-report workflow
- **Mandatory search before filing:** Before running `gh issue create` (or opening a new issue), **always search** open and recently closed issues (`gh issue list -R fervorlabs/fervor --state all --search "<keywords>"`).
- **Append to existing issues instead of opening a new one:** If an open issue matches on repro steps or diagnostic signature (a crash code or GPU symptom alone is a search clue, not a match: `0x887A0006` is both a world-entry crash and a mid-session hang), **post your hardware, build commit, and logs as a comment (`gh issue comment`) on that existing issue** — do NOT open a duplicate.
- **Required fields for bug reports:** Exact **FERVOR version/commit**, **cache state (`fresh cache` vs `existing cache` from which prior version)**, GPU + driver, OS/Proton, profile (`series-s` / `series-x`), env vars/mods, and `bin\fervor-engine.exe zip-logs` (plus `FERVOR_D3D12_DRED=1` for `0x887A0005` / `0x887A0006` GPU hangs).
- **Diagnostics are the user's to publish:** an agent posts a log, `zip-logs` archive or settings file only with the user's explicit approval to post that specific file to that specific issue or PR; inspecting or redacting it first is necessary but is not that approval (the archive carries settings, and its redaction covers only a few Windows profile-path patterns). Ask for the relevant env vars, not the whole environment.
- **Stay strictly on-topic:** No speculative threads, off-topic chat, or logless one-liners.
