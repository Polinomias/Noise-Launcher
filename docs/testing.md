# Noise Launcher — Testing Guide

## 1. Frontend & Shared Types
```powershell
pnpm typecheck
pnpm build:desktop
pnpm --filter @noise/admin build
```

## 2. Backend (NestJS + Prisma)
```powershell
pnpm --filter @noise/backend prisma:generate
pnpm --filter @noise/backend build
node --test apps/backend/test/admin.spec.ts
```

## 3. .NET 8 Authentication Bridge
```powershell
dotnet build apps/auth-bridge/NoiseAuthBridge.csproj -c Release
```

## 4. Rust Core & Tauri Desktop (requires Rust + MSVC Build Tools)
```powershell
cargo test --workspace
pnpm tauri:dev
```
