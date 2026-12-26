# Noise Launcher — Production Deployment & Operations Guide

## 1. Infrastructure Components
- **Firebase Cloud Firestore**: Stores users, modpacks, version manifests, file hashes, news, launcher releases, and audit logs (never binary mod files or auth tokens). Direct client access is locked down via `infrastructure/firebase/firestore.rules`.
- **Cloudflare R2 + CDN**: Stores mod JARs, config archives, thumbnails, and signed launcher installers behind HTTPS.
- **NestJS Backend (`apps/backend`)**: Deployed behind HTTPS reverse proxy (Caddy/Nginx/Cloudflare) with `ADMIN_API_KEY`, `FIREBASE_PROJECT_ID`, `FIREBASE_SERVICE_ACCOUNT_PATH`/`JSON`, and `CORS_ORIGIN` configured.
- **Admin Dashboard (`apps/admin`)**: Static Vite bundle hosted on Cloudflare Pages or Nginx.

## 2. Firestore Rules & Indexes
```powershell
firebase deploy --only firestore:rules,firestore:indexes
```

## 3. Backups
- Schedule daily `pg_dump` backups encrypted at rest to off-site object storage.
- Enable R2 object versioning for published modpack artifacts and launcher installers.

## 4. Desktop Release Signing
- Sign `NoiseLauncher` Windows installers and updater payloads using Tauri's Ed25519 signing keys (`TAURI_SIGNING_PRIVATE_KEY`), and publish the corresponding signature in `POST /admin/launcher/releases`.
