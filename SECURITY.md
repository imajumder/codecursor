# Security Policy

## Supported versions

CodeCursor is pre-1.0. Security fixes are applied to the latest release only.

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it privately through the repository security
advisory, or contact the maintainers directly. Include the affected version, a description of the issue, and a
reproduction if you have one. You can expect an acknowledgement within five working days.

## Design properties that matter for security

**Local first.** CodeCursor has no server component. It never sends data anywhere unless you explicitly enable an AI
provider, and the only network traffic it can make is an HTTP request to the base URL you configure. There is no
telemetry, no crash reporting and no update check.

**Read-only repository access.** CodeCursor never writes to the analysed repository. The scanner reads file metadata and
contents; the git integration runs the git executable with a fixed argument list and only read-only commands (`log`).

**Constrained command execution.** The git integration spawns `git` directly with an argument vector, never through a
shell, so repository paths cannot inject commands. Environment variables are set explicitly to disable pagers.

**Path containment.** Reading source text for the viewer resolves the requested path against the stored repository root
and rejects anything that escapes it, so a tampered database row cannot read arbitrary files. Reads are capped at 4 MiB
and 20000 lines.

**Index integrity.** An unresolved or ambiguous import is stored as such; nothing can promote a guess to a resolved
edge, so the graph cannot claim a relationship the resolver did not establish.

## Known limitations

1. **TLS.** The assistant transport uses rustls with the Mozilla root store for `https://` endpoints and plain HTTP
   for local runtimes. Certificates are always validated; there is no insecure mode or certificate-bypass option.
2. **API keys at rest.** On Windows a provider key is encrypted with DPAPI (bound to the current user account) before
   it is stored in the settings table, and decrypted only in memory. Other platforms store it as provided, protected
   by the file system permissions of your user profile.
3. **Prompt content.** When a provider is enabled, the context bundle (file paths, symbol names, imports, findings) is
   sent to that provider. Do not enable a remote provider for a repository whose paths or contents are confidential.
4. **No code signing.** Release artifacts are not code signed, so Windows SmartScreen may warn on first run. Verify the
   published SHA-256 checksum before installing.
5. **SQLite engine.** Persistence uses the SQLite library shipped with Windows (`winsqlite3.dll`). Its version follows
   the operating system, so the database engine is not pinned by the application.
