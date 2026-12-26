export enum AdminRole {
  OWNER = "OWNER",
  ADMINISTRATOR = "ADMINISTRATOR",
  CONTENT_MANAGER = "CONTENT_MANAGER",
  MODERATOR = "MODERATOR",
}

export enum AccountKind {
  PREMIUM = "PREMIUM",
  OFFLINE = "OFFLINE",
}

export enum ModLoader {
  VANILLA = "VANILLA",
  FORGE = "FORGE",
  FABRIC = "FABRIC",
  NEOFORGE = "NEOFORGE",
}

export enum VersionStatus {
  DRAFT = "DRAFT",
  PUBLISHED = "PUBLISHED",
  UNPUBLISHED = "UNPUBLISHED",
  ARCHIVED = "ARCHIVED",
}

export enum UpdateChannel {
  STABLE = "STABLE",
  BETA = "BETA",
  DEVELOPMENT = "DEVELOPMENT",
}

export interface ModpackDoc {
  id: string;
  slug: string;
  name: string;
  description: string;
  thumbnail: string | null;
  bannerUrl: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ModpackVersionDoc {
  id: string;
  modpackId: string;
  version: string;
  minecraftVersion: string;
  loaderType: ModLoader;
  loaderVersion: string;
  requiredJavaMajor: number;
  changelog: string;
  status: VersionStatus;
  publishedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface VersionFileDoc {
  id: string;
  versionId: string;
  path: string;
  sha256: string;
  sizeBytes: number;
  storageKey: string;
  downloadUrl: string;
  required: boolean;
  createdAt: string;
}

export interface NewsPostDoc {
  id: string;
  title: string;
  body: string;
  imageUrl: string | null;
  pinned: boolean;
  publishedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface LauncherReleaseDoc {
  id: string;
  version: string;
  channel: UpdateChannel;
  platform: string;
  releaseNotes: string;
  installerUrl: string;
  signature: string;
  mandatory: boolean;
  publishedAt: string;
  createdAt: string;
}

export interface UserDoc {
  id: string;
  username: string;
  accountKind: AccountKind;
  role: AdminRole | null;
  active: boolean;
  lastActiveAt: string | null;
  createdAt: string;
}

export interface AuditLogDoc {
  id: string;
  actorId: string | null;
  action: string;
  target: string;
  createdAt: string;
}

export interface WhitelistEntryDoc {
  id: string;
  username: string;
  usernameLower: string;
  notes: string | null;
  addedBy: string;
  createdAt: string;
}
