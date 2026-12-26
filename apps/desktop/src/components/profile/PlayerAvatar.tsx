import type { AccountType } from "@noise/shared-types";
import { cn } from "@/lib/utils";

interface PlayerAvatarProps {
  username: string;
  accountType: AccountType;
  avatarUrl?: string | null;
  uuid?: string;
  size?: number;
  className?: string;
}

function pickOfflineVariant(seed: string): "steve" | "alex" {
  let hash = 0;
  for (let i = 0; i < seed.length; i += 1) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  return Math.abs(hash) % 2 === 0 ? "steve" : "alex";
}

function OfflineHeadSvg({
  variant,
  size,
}: {
  variant: "steve" | "alex";
  size: number;
}) {
  if (variant === "alex") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 8 8"
        shapeRendering="crispEdges"
        aria-label="Alex avatar"
      >
        <rect width="8" height="8" fill="#f3c5a2" />
        {/* Hair */}
        <rect x="0" y="0" width="8" height="2" fill="#d46b27" />
        <rect x="0" y="2" width="1" height="2" fill="#d46b27" />
        <rect x="7" y="2" width="1" height="3" fill="#d46b27" />
        <rect x="1" y="2" width="1" height="1" fill="#e07b35" />
        {/* Eyes */}
        <rect x="1" y="4" width="1" height="1" fill="#ffffff" />
        <rect x="2" y="4" width="1" height="1" fill="#4f7c37" />
        <rect x="5" y="4" width="1" height="1" fill="#4f7c37" />
        <rect x="6" y="4" width="1" height="1" fill="#ffffff" />
        {/* Mouth */}
        <rect x="3" y="6" width="2" height="1" fill="#d88d73" />
      </svg>
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 8 8"
      shapeRendering="crispEdges"
      aria-label="Steve avatar"
    >
      <rect width="8" height="8" fill="#d29c78" />
      {/* Hair */}
      <rect x="0" y="0" width="8" height="2" fill="#3b2618" />
      <rect x="0" y="2" width="1" height="1" fill="#3b2618" />
      <rect x="7" y="2" width="1" height="1" fill="#3b2618" />
      {/* Eyes */}
      <rect x="1" y="4" width="1" height="1" fill="#ffffff" />
      <rect x="2" y="4" width="1" height="1" fill="#4b3e96" />
      <rect x="5" y="4" width="1" height="1" fill="#4b3e96" />
      <rect x="6" y="4" width="1" height="1" fill="#ffffff" />
      {/* Nose & beard */}
      <rect x="3" y="5" width="2" height="1" fill="#b47b59" />
      <rect x="2" y="6" width="4" height="2" fill="#5e3a24" />
      <rect x="3" y="6" width="2" height="1" fill="#8b5539" />
    </svg>
  );
}

/**
 * Renders the player's skin head:
 * - Premium accounts: crops the 8x8 head + hat overlay directly from `avatarUrl` (textures.minecraft.net).
 * - Offline accounts: renders a crisp local Steve or Alex head.
 */
export function PlayerAvatar({
  username,
  accountType,
  avatarUrl,
  uuid,
  size = 36,
  className,
}: PlayerAvatarProps) {
  const safeAvatarUrl =
    avatarUrl?.trim().replace(/^http:\/\//i, "https://") ?? "";
  const resolvedPremiumUrl =
    safeAvatarUrl ||
    (accountType === "premium" && username
      ? `https://mc-heads.net/skin/${encodeURIComponent(username)}`
      : "");
  const isPremiumWithSkin =
    accountType === "premium" && Boolean(resolvedPremiumUrl);

  if (isPremiumWithSkin && resolvedPremiumUrl) {
    const sheetWidth = size * 8;
    return (
      <div
        role="img"
        aria-label={`${username} skin head`}
        className={cn(
          "relative shrink-0 overflow-hidden rounded-md border border-zinc-700/80 bg-zinc-900",
          className,
        )}
        style={{ width: size, height: size }}
      >
        <div
          className="absolute inset-0"
          style={{
            backgroundImage: `url("${resolvedPremiumUrl}")`,
            backgroundSize: `${sheetWidth}px auto`,
            backgroundPosition: `-${size}px -${size}px`,
            backgroundRepeat: "no-repeat",
            imageRendering: "pixelated",
          }}
        />
        <div
          className="absolute inset-0"
          style={{
            backgroundImage: `url("${resolvedPremiumUrl}")`,
            backgroundSize: `${sheetWidth}px auto`,
            backgroundPosition: `-${size * 5}px -${size}px`,
            backgroundRepeat: "no-repeat",
            imageRendering: "pixelated",
          }}
        />
      </div>
    );
  }

  const variant = pickOfflineVariant(uuid || username);
  return (
    <div
      className={cn(
        "shrink-0 overflow-hidden rounded-md border border-zinc-700/80 bg-zinc-900",
        className,
      )}
      style={{ width: size, height: size }}
    >
      <OfflineHeadSvg variant={variant} size={size} />
    </div>
  );
}
