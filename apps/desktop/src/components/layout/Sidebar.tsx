import {
  Download,
  Gamepad2,
  Home,
  Layers,
  LogOut,
  Settings,
  ShieldCheck,
  User,
} from "lucide-react";
import type { UserProfile } from "@noise/shared-types";
import type { NavSection } from "@/hooks/useLauncherCore";
import { cn } from "@/lib/utils";
import { PlayerAvatar } from "@/components/profile/PlayerAvatar";
import { Button } from "@/components/ui/button";

interface SidebarProps {
  activeSection: NavSection;
  onSelectSection: (section: NavSection) => void;
  version: string;
  activeProfile: UserProfile | null;
  onSwitchAccount: () => void;
}

const NAV_ITEMS: Array<{
  id: NavSection;
  label: string;
  icon: typeof Home;
}> = [
  { id: "home", label: "Inicio", icon: Home },
  { id: "play", label: "Jugar", icon: Gamepad2 },
  { id: "versions", label: "Versiones", icon: Layers },
  { id: "downloads", label: "Descargas", icon: Download },
  { id: "profile", label: "Perfil", icon: User },
  { id: "settings", label: "Ajustes", icon: Settings },
];

export function Sidebar({
  activeSection,
  onSelectSection,
  version,
  activeProfile,
  onSwitchAccount,
}: SidebarProps) {
  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-white/[0.06] bg-[#0a0b0f] select-none">
      <div className="flex items-center gap-3 px-5 py-5">
        <img
          src="/favicon.ico"
          alt="Noise Launcher"
          className="h-9 w-9 shrink-0 rounded-lg object-contain"
        />
        <div className="min-w-0">
          <div className="text-sm font-semibold tracking-tight text-zinc-100">
            Noise Launcher
          </div>
          <div className="text-[11px] text-zinc-500 font-mono">v{version}</div>
        </div>
      </div>

      <nav className="flex-1 space-y-1 px-3 py-1" aria-label="Navegación principal">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = activeSection === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectSection(item.id)}
              className={cn(
                "group relative flex w-full items-center gap-3 rounded-xl px-3.5 py-2.5 text-sm font-medium transition-[background-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98] cursor-pointer",
                active
                  ? "bg-emerald-500/12 text-emerald-300"
                  : "text-zinc-400 hover:bg-white/[0.04] hover:text-zinc-100",
              )}
            >
              {active && (
                <span className="absolute left-0 top-2 bottom-2 w-0.5 rounded-full bg-emerald-400" />
              )}
              <Icon
                className={cn(
                  "h-4 w-4 shrink-0 transition-colors duration-150",
                  active
                    ? "text-emerald-400"
                    : "text-zinc-500 group-hover:text-zinc-300",
                )}
              />
              <span>{item.label}</span>
            </button>
          );
        })}

        {activeProfile?.username.toLowerCase() === "xpolinomias" && (
          <button
            type="button"
            onClick={() => onSelectSection("whitelist")}
            className={cn(
              "group relative flex w-full items-center gap-3 rounded-xl px-3.5 py-2.5 text-sm font-medium transition-[background-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98] cursor-pointer",
              activeSection === "whitelist"
                ? "bg-emerald-500/12 text-emerald-300"
                : "text-zinc-400 hover:bg-white/[0.04] hover:text-zinc-100",
            )}
          >
            {activeSection === "whitelist" && (
              <span className="absolute left-0 top-2 bottom-2 w-0.5 rounded-full bg-emerald-400" />
            )}
            <ShieldCheck
              className={cn(
                "h-4 w-4 shrink-0",
                activeSection === "whitelist"
                  ? "text-emerald-400"
                  : "text-zinc-500 group-hover:text-zinc-300",
              )}
            />
            <span>Whitelist</span>
          </button>
        )}
      </nav>

      {activeProfile && (
        <div className="border-t border-white/[0.06] p-3">
          <div className="flex items-center justify-between gap-2 rounded-xl bg-white/[0.03] px-3 py-2.5 border border-white/[0.06]">
            <div className="flex items-center gap-2.5 min-w-0">
              <PlayerAvatar
                username={activeProfile.username}
                accountType={activeProfile.accountType}
                avatarUrl={activeProfile.avatarUrl}
                uuid={activeProfile.uuid}
                size={32}
              />
              <div className="min-w-0">
                <div className="text-xs font-semibold text-zinc-100 truncate">
                  {activeProfile.username}
                </div>
                <div className="text-[10px] font-medium text-emerald-400/90 uppercase tracking-wider">
                  {activeProfile.accountType === "premium"
                    ? "Premium"
                    : "No Premium"}
                </div>
              </div>
            </div>
            <Button
              variant="ghost"
              size="icon"
              className="h-7 w-7 shrink-0"
              title="Cambiar de cuenta"
              onClick={onSwitchAccount}
            >
              <LogOut className="h-3.5 w-3.5 text-zinc-400" />
            </Button>
          </div>
        </div>
      )}
    </aside>
  );
}
