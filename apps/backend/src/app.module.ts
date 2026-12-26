import { Module } from "@nestjs/common";
import { APP_GUARD } from "@nestjs/core";
import { ThrottlerGuard, ThrottlerModule } from "@nestjs/throttler";
import { AdminModule } from "./admin/admin.module";
import { WhitelistController } from "./auth/whitelist.controller";
import { FirebaseModule } from "./firebase/firebase.module";
import { LauncherReleasesModule } from "./launcher-releases/launcher-releases.module";
import { NewsModule } from "./news/news.module";
import { VersionsModule } from "./versions/versions.module";

@Module({
  imports: [
    ThrottlerModule.forRoot([{ ttl: 60_000, limit: 120 }]),
    FirebaseModule,
    VersionsModule,
    NewsModule,
    LauncherReleasesModule,
    AdminModule,
  ],
  controllers: [WhitelistController],
  providers: [{ provide: APP_GUARD, useClass: ThrottlerGuard }],
})
export class AppModule {}
