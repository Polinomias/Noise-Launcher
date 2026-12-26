import { Injectable, NotFoundException } from "@nestjs/common";
import { COLLECTIONS, FirebaseService } from "../firebase/firebase.service";
import {
  VersionStatus,
  type ModpackDoc,
  type ModpackVersionDoc,
  type VersionFileDoc,
} from "../firebase/firestore.types";

@Injectable()
export class VersionsService {
  constructor(private readonly firebase: FirebaseService) {}

  async listPublished() {
    const snap = await this.firebase.db
      .collection(COLLECTIONS.modpackVersions)
      .where("status", "==", VersionStatus.PUBLISHED)
      .get();

    const versions = snap.docs
      .map((d) => d.data() as ModpackVersionDoc)
      .sort((a, b) =>
        (b.publishedAt ?? b.createdAt).localeCompare(a.publishedAt ?? a.createdAt),
      );
    const modpacks = await this.loadModpackMap(
      versions.map((v) => v.modpackId),
    );

    return versions.map((v) => ({
      ...v,
      modpack: modpacks.get(v.modpackId) ?? null,
    }));
  }

  async getById(id: string) {
    const doc = await this.firebase.db
      .collection(COLLECTIONS.modpackVersions)
      .doc(id)
      .get();

    if (!doc.exists) {
      throw new NotFoundException(`Version ${id} not found`);
    }

    const version = doc.data() as ModpackVersionDoc;
    const [modpackSnap, filesSnap] = await Promise.all([
      this.firebase.db
        .collection(COLLECTIONS.modpacks)
        .doc(version.modpackId)
        .get(),
      this.firebase.db
        .collection(COLLECTIONS.versionFiles)
        .where("versionId", "==", id)
        .get(),
    ]);

    if (!modpackSnap.exists) {
      throw new NotFoundException(`Modpack ${version.modpackId} not found`);
    }

    return {
      ...version,
      modpack: modpackSnap.data() as ModpackDoc,
      files: filesSnap.docs.map((f) => f.data() as VersionFileDoc),
    };
  }

  async getManifest(id: string) {
    const v = await this.getById(id);
    return {
      id: v.modpack.slug,
      name: v.modpack.name,
      version: v.version,
      minecraftVersion: v.minecraftVersion,
      loader: {
        type: v.loaderType.toLowerCase(),
        version: v.loaderVersion,
      },
      java: {
        majorVersion: v.requiredJavaMajor,
      },
      description: v.modpack.description,
      thumbnailUrl: v.modpack.thumbnail,
      publishedAt: v.publishedAt ?? v.createdAt,
      changelog: v.changelog,
      files: v.files.map((f) => ({
        path: f.path,
        sha256: f.sha256,
        sizeBytes: f.sizeBytes,
        url: f.downloadUrl,
        required: f.required,
      })),
      status: v.status.toLowerCase(),
    };
  }

  private async loadModpackMap(ids: string[]): Promise<Map<string, ModpackDoc>> {
    const unique = [...new Set(ids)];
    const map = new Map<string, ModpackDoc>();
    if (unique.length === 0) return map;

    const refs = unique.map((id) =>
      this.firebase.db.collection(COLLECTIONS.modpacks).doc(id),
    );
    const docs = await this.firebase.db.getAll(...refs);
    for (const d of docs) {
      if (d.exists) {
        const data = d.data() as ModpackDoc;
        map.set(data.id, data);
      }
    }
    return map;
  }
}
