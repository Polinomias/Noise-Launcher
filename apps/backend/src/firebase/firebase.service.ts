import { Injectable, Logger, OnModuleInit } from "@nestjs/common";
import { readFileSync } from "node:fs";
import {
  applicationDefault,
  cert,
  getApps,
  initializeApp,
  type App,
  type ServiceAccount,
} from "firebase-admin/app";
import { getFirestore, type Firestore } from "firebase-admin/firestore";

export const COLLECTIONS = {
  users: "users",
  modpacks: "modpacks",
  modpackVersions: "modpackVersions",
  versionFiles: "versionFiles",
  newsPosts: "newsPosts",
  launcherReleases: "launcherReleases",
  auditLogs: "auditLogs",
  whitelist: "whitelist",
} as const;

@Injectable()
export class FirebaseService implements OnModuleInit {
  private readonly logger = new Logger(FirebaseService.name);
  private app!: App;
  private firestore!: Firestore;

  onModuleInit(): void {
    this.ensureInitialized();
  }

  private ensureInitialized(): void {
    if (this.firestore) return;

    if (getApps().length > 0) {
      this.app = getApps()[0]!;
    } else {
      const projectId = process.env.FIREBASE_PROJECT_ID;
      const serviceAccountJson = process.env.FIREBASE_SERVICE_ACCOUNT_JSON;
      const serviceAccountPath = process.env.FIREBASE_SERVICE_ACCOUNT_PATH;

      if (serviceAccountJson && serviceAccountJson.trim().length > 0) {
        const parsed = JSON.parse(serviceAccountJson) as ServiceAccount;
        this.app = initializeApp({
          credential: cert(parsed),
          projectId: projectId ?? parsed.projectId,
        });
      } else if (serviceAccountPath && serviceAccountPath.trim().length > 0) {
        const raw = readFileSync(serviceAccountPath, "utf8");
        const parsed = JSON.parse(raw) as ServiceAccount;
        this.app = initializeApp({
          credential: cert(parsed),
          projectId: projectId ?? parsed.projectId,
        });
      } else if (process.env.FIRESTORE_EMULATOR_HOST) {
        this.app = initializeApp({
          projectId: projectId ?? "noise-launcher-dev",
        });
        this.logger.warn(
          `Using Firestore Emulator at ${process.env.FIRESTORE_EMULATOR_HOST}`,
        );
      } else {
        this.app = initializeApp({
          credential: applicationDefault(),
          ...(projectId ? { projectId } : {}),
        });
      }
    }

    this.firestore = getFirestore(this.app);
    this.firestore.settings({ ignoreUndefinedProperties: true });
    this.logger.log("Firebase Firestore initialized");
  }

  get db(): Firestore {
    this.ensureInitialized();
    return this.firestore;
  }
}
