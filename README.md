# Noise Launcher

A modular, Rust-powered Minecraft Launcher ecosystem built with **Tauri 2**, **React**, **TypeScript**, **NestJS**, and **MSAL.NET (WAM)**.

## Monorepo Structure

```text
noise-launcher/
├── apps/
│   ├── desktop/        # Tauri 2 + React + TypeScript desktop launcher
│   ├── auth-bridge/    # (Phase 3) Native C# MSAL.NET + WAM authentication bridge
│   ├── backend/        # (Phase 6) NestJS + Prisma + PostgreSQL API
│   └── admin/          # (Phase 7) React + TypeScript administration dashboard
├── packages/
│   └── shared-types/   # Shared TypeScript contracts & schemas
├── infrastructure/     # Deployment & CI/CD configs
└── docs/               # Architecture & protocol documentation
```

## Prerequisites (Windows 10/11)

- **Rust** (`rustup` + `cargo`, stable MSVC toolchain)
- **Visual Studio 2022 Build Tools** (Desktop development with C++)
- **Node.js** >= 20 and **pnpm** >= 9
- **WebView2 Runtime** (pre-installed on Windows 11, evergreen on Windows 10)
- **.NET 8 SDK** (for `auth-bridge` in Phase 3)

## Development

```powershell
# Install JS dependencies
pnpm install

# Run frontend typecheck & Vite build
pnpm typecheck
pnpm build:desktop

# Run full Tauri desktop app (requires Rust + MSVC)
pnpm tauri:dev
```
