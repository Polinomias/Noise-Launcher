import {
  Controller,
  Get,
  HttpStatus,
  NotFoundException,
  Param,
  Query,
  Res,
} from "@nestjs/common";
import { ApiTags } from "@nestjs/swagger";
import type { Response } from "express";
import { COLLECTIONS, FirebaseService } from "../firebase/firebase.service";
import {
  UpdateChannel,
  type LauncherReleaseDoc,
} from "../firebase/firestore.types";

@ApiTags("launcher-releases")
@Controller("launcher/releases")
export class LauncherReleasesController {
  constructor(private readonly firebase: FirebaseService) {}

  @Get("tauri/:target/:arch/:currentVersion")
  async tauriCheck(
    @Param("target") target: string,
    @Param("arch") arch: string,
    @Param("currentVersion") currentVersion: string,
    @Res() res: Response,
    @Query("channel") channelParam?: string,
  ) {
    const channel = parseChannel(channelParam);
    const snap = await this.firebase.db
      .collection(COLLECTIONS.launcherReleases)
      .where("channel", "==", channel)
      .get();

    const platformKey = `${target}-${arch}`.toLowerCase();
    const targetLower = target.toLowerCase();

    const candidate = snap.docs
      .map((doc) => doc.data() as LauncherReleaseDoc)
      .sort((a, b) => (b.publishedAt ?? "").localeCompare(a.publishedAt ?? ""))
      .find((release) => {
        const relPlatform = (release.platform ?? "").toLowerCase();
        const matchesPlatform =
          !relPlatform ||
          relPlatform === "all" ||
          relPlatform === targetLower ||
          relPlatform === platformKey;

        return (
          matchesPlatform &&
          Boolean(release.installerUrl) &&
          Boolean(release.signature) &&
          isNewerSemver(release.version, currentVersion)
        );
      });

    if (!candidate) {
      return res.status(HttpStatus.NO_CONTENT).send();
    }

    return res.status(HttpStatus.OK).json({
      version: candidate.version,
      notes: candidate.releaseNotes,
      pub_date: candidate.publishedAt,
      url: candidate.installerUrl,
      signature: candidate.signature,
    });
  }

  @Get("latest")
  async latest(@Query("channel") channelParam?: string) {
    const channel = parseChannel(channelParam);
    const snap = await this.firebase.db
      .collection(COLLECTIONS.launcherReleases)
      .where("channel", "==", channel)
      .get();

    const doc = snap.docs
      .map((d) => d.data() as LauncherReleaseDoc)
      .sort((a, b) => (b.publishedAt ?? "").localeCompare(a.publishedAt ?? ""))[0];
    if (!doc) {
      throw new NotFoundException(`No launcher release found for ${channel}`);
    }
    return doc;
  }

  @Get(":version")
  async byVersion(@Param("version") version: string) {
    const snap = await this.firebase.db
      .collection(COLLECTIONS.launcherReleases)
      .where("version", "==", version)
      .limit(1)
      .get();

    const doc = snap.docs[0];
    if (!doc) {
      throw new NotFoundException(`Launcher release ${version} not found`);
    }
    return doc.data() as LauncherReleaseDoc;
  }
}

function parseChannel(raw?: string): UpdateChannel {
  switch (raw?.toLowerCase()) {
    case "beta":
      return UpdateChannel.BETA;
    case "development":
      return UpdateChannel.DEVELOPMENT;
    default:
      return UpdateChannel.STABLE;
  }
}

function isNewerSemver(candidate: string, current: string): boolean {
  const parse = (v: string) =>
    (v.replace(/^v/i, "").split("-")[0] ?? "")
      .split(".")
      .map((n) => Number.parseInt(n, 10) || 0);

  const a = parse(candidate);
  const b = parse(current);
  const len = Math.max(a.length, b.length, 3);
  for (let i = 0; i < len; i++) {
    const av = a[i] ?? 0;
    const bv = b[i] ?? 0;
    if (av > bv) return true;
    if (av < bv) return false;
  }
  return false;
}
