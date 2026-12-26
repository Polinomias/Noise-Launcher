import {
  Controller,
  Get,
  NotFoundException,
  Param,
  ParseUUIDPipe,
} from "@nestjs/common";
import { ApiTags } from "@nestjs/swagger";
import { COLLECTIONS, FirebaseService } from "../firebase/firebase.service";
import type { NewsPostDoc } from "../firebase/firestore.types";

@ApiTags("news")
@Controller("news")
export class NewsController {
  constructor(private readonly firebase: FirebaseService) {}

  @Get()
  async list() {
    const snap = await this.firebase.db
      .collection(COLLECTIONS.newsPosts)
      .limit(50)
      .get();

    const posts = snap.docs
      .map((d) => d.data() as NewsPostDoc)
      .filter((p) => p.publishedAt !== null);
    return posts.sort((a, b) => {
      const pinDiff = Number(b.pinned) - Number(a.pinned);
      if (pinDiff !== 0) return pinDiff;
      return (b.publishedAt ?? "").localeCompare(a.publishedAt ?? "");
    });
  }

  @Get(":id")
  async getOne(@Param("id", new ParseUUIDPipe()) id: string) {
    const doc = await this.firebase.db
      .collection(COLLECTIONS.newsPosts)
      .doc(id)
      .get();
    if (!doc.exists) throw new NotFoundException("News post not found");
    return doc.data() as NewsPostDoc;
  }
}
