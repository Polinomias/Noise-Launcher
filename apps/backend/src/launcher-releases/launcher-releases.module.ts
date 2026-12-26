import { Module } from "@nestjs/common";
import { LauncherReleasesController } from "./launcher-releases.controller";

@Module({
  controllers: [LauncherReleasesController],
})
export class LauncherReleasesModule {}
