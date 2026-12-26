# Noise Launcher — Security Controls Summary

- **Tauri 2 Least Privilege**: `withGlobalTauri: false`, strict CSP in `tauri.conf.json`, minimal capabilities (`core:default`, `core:event:default`).
- **WAM-Only Premium Auth**: MSAL.NET + `Microsoft.Identity.Client.Broker` via `NoiseAuthBridge.exe` over a current-user-SID ACL Windows Named Pipe. No PKCE/device-code/browser fallback, no credential extraction.
- **Token Isolation**: Minecraft tokens stored in OS credential manager (`keyring`), never sent to React, never logged, never stored in PostgreSQL.
- **Integrity & Path Safety**: Streaming SHA-256 verification for all downloads; `resolve_safe_path` and Zip-Slip checks on all modpack paths and ZIP extractions; DTO regex validation on backend file paths.
- **Admin Protection**: Timing-safe `x-admin-key` verification (`AdminKeyGuard`), global `ValidationPipe` (`whitelist: true`, `forbidNonWhitelisted: true`), rate limiting (`@nestjs/throttler`), and `AuditLog` entries.
