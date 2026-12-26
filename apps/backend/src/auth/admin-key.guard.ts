import {
  CanActivate,
  ExecutionContext,
  Injectable,
  UnauthorizedException,
} from "@nestjs/common";
import { timingSafeEqual } from "node:crypto";
import type { Request } from "express";

@Injectable()
export class AdminKeyGuard implements CanActivate {
  canActivate(context: ExecutionContext): boolean {
    const req = context.switchToHttp().getRequest<Request>();
    const expected = process.env.ADMIN_API_KEY;
    if (!expected) {
      throw new UnauthorizedException("ADMIN_API_KEY is not configured.");
    }

    const provided = req.header("x-admin-key");
    if (!provided) {
      throw new UnauthorizedException("Missing x-admin-key header.");
    }

    const a = Buffer.from(provided);
    const b = Buffer.from(expected);
    if (a.length !== b.length || !timingSafeEqual(a, b)) {
      throw new UnauthorizedException("Invalid admin credentials.");
    }

    return true;
  }
}
