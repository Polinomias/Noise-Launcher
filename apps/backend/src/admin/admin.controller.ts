import {
  Body,
  ConflictException,
  Controller,
  Delete,
  Get,
  NotFoundException,
  Param,
  ParseUUIDPipe,
  Post,
  UseGuards,
} from "@nestjs/common";
import { randomUUID } from "node:crypto";
import { ApiSecurity, ApiTags } from "@nestjs/swagger";
import { AdminKeyGuard } from "../auth/admin-key.guard";
import { COLLECTIONS, FirebaseService } from "../firebase/firebase.service";
import {
  VersionStatus,
  type AuditLogDoc,
  type LauncherReleaseDoc,
  type ModpackDoc,
  type ModpackVersionDoc,
  type NewsPostDoc,
  type UserDoc,
  type VersionFileDoc,
  type WhitelistEntryDoc,
} from "../firebase/firestore.types";
import {
  AddVersionFileDto,
  AddWhitelistDto,
  CreateLauncherReleaseDto,
  CreateModpackDto,
  CreateNewsDto,
  CreateVersionDto,
} from "./admin.dto";

@ApiTags("admin")
@ApiSecurity("admin-key")
@UseGuards(AdminKeyGuard)
@Controller("admin")
export class AdminController {
  constructor(private readonly firebase: FirebaseService) {}

  @Get("overview")
  async overview() {
    const db = this.firebase.db;
    const [mpSnap, verSnap, fileSnap, newsSnap, userSnap, relSnap] =
      await Promise.all([
        db.collection(COLLECTIONS.modpacks).orderBy("createdAt", "desc").get(),
        db
          .collection(COLLECTIONS.modpackVersions)
          .orderBy("createdAt", "desc")
          .get(),
        db.collection(COLLECTIONS.versionFiles).get(),
        db.collection(COLLECTIONS.newsPosts).orderBy("createdAt", "desc").get(),
        db.collection(COLLECTIONS.users).orderBy("createdAt", "desc").get(),
        db
          .collection(COLLECTIONS.launcherReleases)
          .orderBy("publishedAt", "desc")
          .get(),
      ]);

    const modpacks = mpSnap.docs.map((d) => d.data() as ModpackDoc);
    const modpackMap = new Map(modpacks.map((m) => [m.id, m]));

    const fileCounts = new Map<string, number>();
    for (const fDoc of fileSnap.docs) {
      const f = fDoc.data() as VersionFileDoc;
      fileCounts.set(f.versionId, (fileCounts.get(f.versionId) ?? 0) + 1);
    }

    const versions = verSnap.docs.map((d) => {
      const v = d.data() as ModpackVersionDoc;
      const mp = modpackMap.get(v.modpackId);
      return {
        ...v,
        modpack: mp
          ? { name: mp.name, slug: mp.slug }
          : { name: "Unknown", slug: "unknown" },
        _count: { files: fileCounts.get(v.id) ?? 0 },
      };
    });

    return {
      modpacks,
      versions,
      news: newsSnap.docs.map((d) => d.data() as NewsPostDoc),
      users: userSnap.docs.map((d) => d.data() as UserDoc),
      releases: relSnap.docs.map((d) => d.data() as LauncherReleaseDoc),
    };
  }

  @Post("modpacks")
  async createModpack(@Body() dto: CreateModpackDto) {
    const db = this.firebase.db;
    const existing = await db
      .collection(COLLECTIONS.modpacks)
      .where("slug", "==", dto.slug)
      .limit(1)
      .get();
    if (!existing.empty) {
      throw new ConflictException(`Modpack slug '${dto.slug}' already exists.`);
    }

    const now = new Date().toISOString();
    const doc: ModpackDoc = {
      id: randomUUID(),
      slug: dto.slug,
      name: dto.name,
      description: dto.description,
      thumbnail: dto.thumbnail ?? null,
      bannerUrl: dto.bannerUrl ?? null,
      createdAt: now,
      updatedAt: now,
    };
    await db.collection(COLLECTIONS.modpacks).doc(doc.id).set(doc);
    await this.recordAudit("CREATE_MODPACK", doc.id);
    return doc;
  }

  @Post("versions")
  async createVersion(@Body() dto: CreateVersionDto) {
    const db = this.firebase.db;
    const modpack = await db
      .collection(COLLECTIONS.modpacks)
      .doc(dto.modpackId)
      .get();
    if (!modpack.exists) {
      throw new NotFoundException(`Modpack ${dto.modpackId} not found.`);
    }

    const now = new Date().toISOString();
    const doc: ModpackVersionDoc = {
      id: randomUUID(),
      modpackId: dto.modpackId,
      version: dto.version,
      minecraftVersion: dto.minecraftVersion,
      loaderType: dto.loaderType,
      loaderVersion: dto.loaderVersion,
      requiredJavaMajor: dto.requiredJavaMajor,
      changelog: dto.changelog,
      status: VersionStatus.DRAFT,
      publishedAt: null,
      createdAt: now,
      updatedAt: now,
    };
    await db.collection(COLLECTIONS.modpackVersions).doc(doc.id).set(doc);
    await this.recordAudit("CREATE_VERSION", doc.id);
    return doc;
  }

  @Post("versions/:id/publish")
  async publishVersion(@Param("id", new ParseUUIDPipe()) id: string) {
    const ref = this.firebase.db.collection(COLLECTIONS.modpackVersions).doc(id);
    const snap = await ref.get();
    if (!snap.exists) throw new NotFoundException(`Version ${id} not found.`);

    const now = new Date().toISOString();
    await ref.update({
      status: VersionStatus.PUBLISHED,
      publishedAt: now,
      updatedAt: now,
    });
    await this.recordAudit("PUBLISH_VERSION", id);
    return (await ref.get()).data();
  }

  @Post("versions/:id/unpublish")
  async unpublishVersion(@Param("id", new ParseUUIDPipe()) id: string) {
    const ref = this.firebase.db.collection(COLLECTIONS.modpackVersions).doc(id);
    const snap = await ref.get();
    if (!snap.exists) throw new NotFoundException(`Version ${id} not found.`);

    const now = new Date().toISOString();
    await ref.update({
      status: VersionStatus.UNPUBLISHED,
      updatedAt: now,
    });
    await this.recordAudit("UNPUBLISH_VERSION", id);
    return (await ref.get()).data();
  }

  @Post("versions/:id/files")
  async addVersionFile(
    @Param("id", new ParseUUIDPipe()) id: string,
    @Body() dto: AddVersionFileDto,
  ) {
    const db = this.firebase.db;
    const versionSnap = await db
      .collection(COLLECTIONS.modpackVersions)
      .doc(id)
      .get();
    if (!versionSnap.exists) {
      throw new NotFoundException(`Version ${id} not found.`);
    }

    const doc: VersionFileDoc = {
      id: randomUUID(),
      versionId: id,
      path: dto.path,
      sha256: dto.sha256.toLowerCase(),
      sizeBytes: dto.sizeBytes,
      storageKey: dto.storageKey,
      downloadUrl: dto.downloadUrl,
      required: dto.required,
      createdAt: new Date().toISOString(),
    };
    await db.collection(COLLECTIONS.versionFiles).doc(doc.id).set(doc);
    await this.recordAudit("ADD_VERSION_FILE", `${id}:${dto.path}`);
    return doc;
  }

  @Post("news")
  async createNews(@Body() dto: CreateNewsDto) {
    const now = new Date().toISOString();
    const doc: NewsPostDoc = {
      id: randomUUID(),
      title: dto.title,
      body: dto.body,
      imageUrl: dto.imageUrl ?? null,
      pinned: dto.pinned,
      publishedAt: dto.publishNow ? now : null,
      createdAt: now,
      updatedAt: now,
    };
    await this.firebase.db.collection(COLLECTIONS.newsPosts).doc(doc.id).set(doc);
    await this.recordAudit("CREATE_NEWS", doc.id);
    return doc;
  }

  @Post("launcher/releases")
  async createLauncherRelease(@Body() dto: CreateLauncherReleaseDto) {
    const now = new Date().toISOString();
    const doc: LauncherReleaseDoc = {
      id: randomUUID(),
      version: dto.version,
      channel: dto.channel,
      platform: "windows-x86_64",
      releaseNotes: dto.releaseNotes,
      installerUrl: dto.installerUrl,
      signature: dto.signature,
      mandatory: dto.mandatory,
      publishedAt: now,
      createdAt: now,
    };
    await this.firebase.db
      .collection(COLLECTIONS.launcherReleases)
      .doc(doc.id)
      .set(doc);
    await this.recordAudit("CREATE_LAUNCHER_RELEASE", doc.version);
    return doc;
  }

  @Get("whitelist")
  async listWhitelist() {
    const snap = await this.firebase.db
      .collection(COLLECTIONS.whitelist)
      .orderBy("createdAt", "desc")
      .get();
    return snap.docs.map((d) => d.data() as WhitelistEntryDoc);
  }

  @Post("whitelist")
  async addWhitelist(@Body() dto: AddWhitelistDto) {
    const lower = dto.username.trim().toLowerCase();
    const existing = await this.firebase.db
      .collection(COLLECTIONS.whitelist)
      .where("usernameLower", "==", lower)
      .limit(1)
      .get();
    if (!existing.empty) {
      return existing.docs[0]!.data() as WhitelistEntryDoc;
    }

    const doc: WhitelistEntryDoc = {
      id: randomUUID(),
      username: dto.username.trim(),
      usernameLower: lower,
      notes: dto.notes?.trim() || null,
      addedBy: "xPolinomias",
      createdAt: new Date().toISOString(),
    };
    await this.firebase.db.collection(COLLECTIONS.whitelist).doc(doc.id).set(doc);
    await this.recordAudit("ADD_WHITELIST", doc.username);
    return doc;
  }

  @Delete("whitelist/:id")
  async removeWhitelist(@Param("id", new ParseUUIDPipe()) id: string) {
    const ref = this.firebase.db.collection(COLLECTIONS.whitelist).doc(id);
    const snap = await ref.get();
    if (!snap.exists) {
      throw new NotFoundException("Whitelist entry not found");
    }
    await ref.delete();
    await this.recordAudit("REMOVE_WHITELIST", id);
    return { deleted: true };
  }

  private async recordAudit(action: string, target: string): Promise<void> {
    const log: AuditLogDoc = {
      id: randomUUID(),
      actorId: null,
      action,
      target,
      createdAt: new Date().toISOString(),
    };
    await this.firebase.db.collection(COLLECTIONS.auditLogs).doc(log.id).set(log);
  }
}
