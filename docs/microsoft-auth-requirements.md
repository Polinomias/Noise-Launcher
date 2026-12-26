# Microsoft Premium Authentication Requirements (Noise Launcher)

## 1. Architecture Overview

Noise Launcher implements Microsoft Premium authentication using:

1. **Windows Web Account Manager (WAM)** via **MSAL.NET** (`Microsoft.Identity.Client` + `Microsoft.Identity.Client.Broker`) in `apps/auth-bridge` (`NoiseAuthBridge.exe`).
2. **Restricted Local Named Pipe IPC** between the Rust core (`apps/desktop/src-tauri`) and `NoiseAuthBridge.exe`, secured with a `PipeSecurity` ACL allowing access **only** to the current Windows user SID (`CurrentUserOnly`).
3. **Xbox Live & XSTS Exchange** in Rust (`apps/desktop/src-tauri/src/auth/xbox.rs`).
4. **Minecraft Services Authentication, Entitlement Verification & Profile** in Rust (`apps/desktop/src-tauri/src/auth/minecraft_services.rs`).

## 2. Microsoft Entra ID (Azure AD) App Registration Requirements

- **Supported Account Types**: Personal Microsoft accounts (`consumers` authority).
- **Platform**: Mobile and desktop applications.
- **Redirect URI**: `ms-appx-web://microsoft.aad.brokerplugin/<CLIENT_ID>` (required by WAM).
- **Delegated Permissions / Scopes**: `XboxLive.signin` (and `offline_access` handled by MSAL).
- **Configuration**: Pass your registered Client ID via `NOISE_MS_CLIENT_ID` (never embed or reuse private credentials from other launchers).

## 3. Critical Mojang / Microsoft Allowlist Requirement

Per Mojang/Microsoft policy:

- Standard Microsoft Entra ID app registrations **can** complete WAM login, Xbox Live authentication (`user.auth.xboxlive.com`), and XSTS authorization (`xsts.auth.xboxlive.com`).
- However, `POST https://api.minecraftservices.com/authentication/login_with_xbox` enforces an **application allowlist**. Unapproved Client IDs receive `HTTP 403 Forbidden` (`Invalid app registration, see https://aka.ms/AppRegInfo`).
- Before Premium login can be used in production, the Noise Launcher Entra `ClientId` must be submitted and approved via Mojang's official application review (`https://aka.ms/mce-reviewappid`).

## 4. Explicit Security Rules

- **WAM Exclusively**: No PKCE browser fallback, no Device Code Flow, no embedded WebView login, no localhost redirect server, and no token extraction from the official Minecraft Launcher.
- **No Token Exposure**: Access tokens are never sent to the React frontend, never logged, and never persisted in plain text.
