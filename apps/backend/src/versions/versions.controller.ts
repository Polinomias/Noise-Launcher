import { Controller, Get, Param, ParseUUIDPipe } from "@nestjs/common";
import { ApiTags } from "@nestjs/swagger";
import { VersionsService } from "./versions.service";

@ApiTags("versions")
@Controller("versions")
export class VersionsController {
  constructor(private readonly versions: VersionsService) {}

  @Get()
  list() {
    return this.versions.listPublished();
  }

  @Get(":id")
  getOne(@Param("id", new ParseUUIDPipe()) id: string) {
    return this.versions.getById(id);
  }

  @Get(":id/manifest")
  getManifest(@Param("id", new ParseUUIDPipe()) id: string) {
    return this.versions.getManifest(id);
  }

  @Get(":id/changelog")
  async getChangelog(@Param("id", new ParseUUIDPipe()) id: string) {
    const v = await this.versions.getById(id);
    return { id: v.id, version: v.version, changelog: v.changelog };
  }
}
