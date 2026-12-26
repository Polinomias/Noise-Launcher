import { Controller, Get, Query } from "@nestjs/common";
import { ApiTags } from "@nestjs/swagger";
import { COLLECTIONS, FirebaseService } from "../firebase/firebase.service";

const ADMIN_USERNAME = "xpolinomias";
const NOT_INVITED_MESSAGE = "No has sido invitado a participar en alguna serie de Noise";

@ApiTags("auth")
@Controller("auth/whitelist")
export class WhitelistController {
  constructor(private readonly firebase: FirebaseService) {}

  @Get("check")
  async check(@Query("username") username?: string) {
    const clean = (username ?? "").trim();
    if (!clean) {
      return {
        allowed: false,
        username: "",
        message: NOT_INVITED_MESSAGE,
      };
    }

    const lower = clean.toLowerCase();
    if (lower === ADMIN_USERNAME) {
      return { allowed: true, username: clean };
    }

    const snap = await this.firebase.db
      .collection(COLLECTIONS.whitelist)
      .where("usernameLower", "==", lower)
      .limit(1)
      .get();

    if (snap.empty) {
      return {
        allowed: false,
        username: clean,
        message: NOT_INVITED_MESSAGE,
      };
    }

    const doc = snap.docs[0]?.data() as { notes?: string | null } | undefined;
    return { allowed: true, username: clean, note: doc?.notes ?? null };
  }
}
