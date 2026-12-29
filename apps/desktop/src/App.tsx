import { useEffect, useState } from "react";
import {
  AlertCircle,
  ArrowUpCircle,
  LogOut,
  MailCheck,
  Megaphone,
  RefreshCw,
} from "lucide-react";
import type { AnnouncementItem } from "@noise/shared-types";
import { launcherApi } from "@/services/tauri";
import { LoginScreen } from "@/components/auth/LoginScreen";
import { SplashScreen } from "@/components/auth/SplashScreen";
import { Sidebar } from "@/components/layout/Sidebar";
import { Button } from "@/components/ui/button";
import { useLauncherCore, type NavSection } from "@/hooks/useLauncherCore";
import { DownloadsPage } from "@/pages/DownloadsPage";
import { HomePage } from "@/pages/HomePage";
import { PlayPage } from "@/pages/PlayPage";
import { ProfilePage } from "@/pages/ProfilePage";
import { SettingsPage } from "@/pages/SettingsPage";
import { VersionsPage } from "@/pages/VersionsPage";
import { WhitelistPage } from "@/pages/WhitelistPage";

export function App() {
  const [activeSection, setActiveSection] = useState<NavSection>("home");
  const [forceLoginScreen, setForceLoginScreen] = useState(false);
  const [dismissedNoteKey, setDismissedNoteKey] = useState<string | null>(null);
  const [unreadAnnouncement, setUnreadAnnouncement] =
    useState<AnnouncementItem | null>(null);
  const core = useLauncherCore();

  useEffect(() => {
    if (!core.activeProfile) {
      setDismissedNoteKey(null);
      setUnreadAnnouncement(null);
      return;
    }
    if (!core.isDesktopRuntime || core.activeProfile.whitelisted === false) {
      return;
    }
    void launcherApi
      .getAnnouncements()
      .then((list) => {
        if (!list.length) return;
        let readIds: string[] = [];
        try {
          const raw = localStorage.getItem("noise_read_announcements");
          if (raw) readIds = JSON.parse(raw) as string[];
        } catch {
          readIds = [];
        }
        const nextUnread = list.find((a) => !readIds.includes(a.id)) ?? null;
        setUnreadAnnouncement(nextUnread);
      })
      .catch(() => {});
  }, [core.activeProfile, core.isDesktopRuntime]);

  const markAnnouncementRead = (id: string) => {
    try {
      const raw = localStorage.getItem("noise_read_announcements");
      const readIds: string[] = raw ? (JSON.parse(raw) as string[]) : [];
      if (!readIds.includes(id)) {
        readIds.push(id);
        localStorage.setItem(
          "noise_read_announcements",
          JSON.stringify(readIds),
        );
      }
    } catch {
      // Ignore storage errors
    }
    setUnreadAnnouncement(null);
  };

  if (core.loading) {
    return <SplashScreen message="Iniciando Noise Launcher..." />;
  }

  if (core.isDesktopRuntime && (!core.activeProfile || forceLoginScreen)) {
    return (
      <LoginScreen
        core={{
          ...core,
          setActiveProfile: (profile) => {
            setDismissedNoteKey(null);
            core.setActiveProfile(profile);
            if (profile) {
              setForceLoginScreen(false);
            }
          },
        }}
      />
    );
  }

  const noteText = core.activeProfile?.invitationNote?.trim() ?? "";
  const noteKey = core.activeProfile
    ? `${core.activeProfile.id}:${noteText}`
    : null;
  const showInvitationModal =
    Boolean(noteText) && noteKey !== null && dismissedNoteKey !== noteKey;

  const showUpdateModal =
    Boolean(core.launcherUpdate?.updateAvailable) &&
    core.dismissedUpdateVersion !== core.launcherUpdate?.latestVersion;

  if (core.activeProfile && core.activeProfile.whitelisted === false) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-[#08090c] p-6 text-zinc-100">
        <div className="noise-enter w-full max-w-md rounded-2xl border border-white/10 bg-[#0f1116] p-8 text-center shadow-2xl shadow-black/80 space-y-5">
          <div className="space-y-2">
            <h1 className="text-2xl font-bold tracking-tight text-rose-400">
              Usuario no registrado
            </h1>
            <p className="text-sm text-zinc-300 leading-relaxed">
              No has sido invitado a participar en alguna serie de Noise
            </p>
          </div>

          <div className="flex items-center justify-center gap-3 pt-2">
            <Button
              variant="secondary"
              onClick={() => void core.refreshProfile()}
            >
              <RefreshCw className="h-4 w-4" />
              Verificar de nuevo
            </Button>
            <Button
              variant="outline"
              onClick={() => {
                void launcherApi.logout().then(() => {
                  core.setActiveProfile(null);
                  setForceLoginScreen(true);
                });
              }}
            >
              <LogOut className="h-4 w-4" />
              Cerrar sesión
            </Button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#08090c] text-zinc-100">
      <Sidebar
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        version={core.info?.version ?? "0.1.0"}
        activeProfile={core.activeProfile}
        onSwitchAccount={() => setForceLoginScreen(true)}
      />

      <main className="relative flex-1 overflow-y-auto">
        <div className="relative z-10 mx-auto max-w-5xl p-7 space-y-6">
          {core.error && (
            <div className="flex items-center gap-2.5 rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-sm text-amber-300">
              <AlertCircle className="h-4 w-4 shrink-0" />
              <span>{core.error}</span>
            </div>
          )}

          {activeSection === "home" && (
            <HomePage core={core} onNavigate={setActiveSection} />
          )}
          {activeSection === "play" && (
            <PlayPage onNavigate={setActiveSection} />
          )}
          {activeSection === "versions" && (
            <VersionsPage
              onNavigate={setActiveSection}
              isAdmin={
                core.activeProfile?.username.toLowerCase() === "xpolinomias"
              }
            />
          )}
          {activeSection === "profile" && (
            <ProfilePage
              onNavigate={setActiveSection}
              onProfileUpdated={() => void core.refreshProfile()}
            />
          )}
          {activeSection === "whitelist" && <WhitelistPage />}
          {activeSection === "downloads" && (
            <DownloadsPage onNavigate={setActiveSection} />
          )}
          {activeSection === "settings" && <SettingsPage core={core} />}
        </div>
      </main>

      {showInvitationModal && noteKey && (
        <div
          role="dialog"
          aria-modal="true"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
        >
          <div className="noise-modal-enter w-full max-w-md rounded-2xl border border-white/10 bg-[#0f1116] p-6 shadow-2xl shadow-black/80 space-y-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                <MailCheck className="h-5 w-5" />
              </div>
              <div>
                <h2 className="text-lg font-bold text-zinc-100">
                  Mensaje de invitación
                </h2>
                <p className="text-xs text-zinc-400">
                  Para {core.activeProfile?.username}
                </p>
              </div>
            </div>

            <div className="rounded-xl border border-white/[0.06] bg-[#08090c] p-4 text-sm text-zinc-200 leading-relaxed whitespace-pre-wrap">
              {noteText}
            </div>

            <div className="flex justify-end">
              <Button onClick={() => setDismissedNoteKey(noteKey)}>
                Aceptar
              </Button>
            </div>
          </div>
        </div>
      )}

      {!showInvitationModal && unreadAnnouncement && (
        <div
          role="dialog"
          aria-modal="true"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
        >
          <div className="noise-modal-enter w-full max-w-md rounded-2xl border border-emerald-500/30 bg-[#0f1116] p-6 shadow-2xl shadow-black/80 space-y-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                <Megaphone className="h-5 w-5" />
              </div>
              <div>
                <h2 className="text-lg font-bold text-zinc-100">
                  {unreadAnnouncement.title}
                </h2>
                <p className="text-xs text-zinc-400">
                  Anuncio oficial ·{" "}
                  {new Date(
                    unreadAnnouncement.publishedAt,
                  ).toLocaleDateString()}
                </p>
              </div>
            </div>

            <div className="max-h-56 overflow-y-auto rounded-xl border border-white/[0.08] bg-[#08090c] p-4 text-sm text-zinc-200 leading-relaxed whitespace-pre-wrap">
              {unreadAnnouncement.body}
            </div>

            <div className="flex justify-end">
              <Button
                onClick={() => markAnnouncementRead(unreadAnnouncement.id)}
              >
                Leído
              </Button>
            </div>
          </div>
        </div>
      )}

      {showUpdateModal && core.launcherUpdate && (
        <div
          role="dialog"
          aria-modal="true"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
        >
          <div className="noise-modal-enter w-full max-w-md rounded-2xl border border-white/10 bg-[#0f1116] p-6 shadow-2xl shadow-black/80 space-y-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                <ArrowUpCircle className="h-5 w-5" />
              </div>
              <div>
                <h2 className="text-lg font-bold text-zinc-100">
                  Nueva actualización disponible
                </h2>
                <p className="text-xs text-zinc-400">
                  v{core.launcherUpdate.currentVersion} → v
                  {core.launcherUpdate.latestVersion}
                </p>
              </div>
            </div>

            {core.launcherUpdate.releaseNotes.trim() && (
              <div className="max-h-40 overflow-y-auto rounded-xl border border-white/[0.06] bg-[#08090c] p-3.5 text-sm text-zinc-300 leading-relaxed whitespace-pre-wrap">
                {core.launcherUpdate.releaseNotes}
              </div>
            )}

            {core.installingUpdate && (
              <div className="space-y-2">
                <div className="flex items-center justify-between text-xs text-zinc-300">
                  <span>
                    {core.updateProgress?.phase === "installing"
                      ? "Instalando y reiniciando..."
                      : "Descargando actualización..."}
                  </span>
                  <span className="font-mono text-emerald-400">
                    {Math.round(core.updateProgress?.percent ?? 0)}%
                  </span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-white/10">
                  <div
                    className="h-full w-full origin-left rounded-full bg-emerald-500 transition-transform duration-150 ease-out"
                    style={{
                      transform: `scaleX(${Math.min(
                        1,
                        Math.max(0, (core.updateProgress?.percent ?? 0) / 100),
                      )})`,
                    }}
                  />
                </div>
              </div>
            )}

            {core.updateError && (
              <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
                {core.updateError}
              </div>
            )}

            <div className="flex justify-end gap-2.5 pt-1">
              {!core.launcherUpdate.mandatory && (
                <Button
                  variant="ghost"
                  disabled={core.installingUpdate}
                  onClick={core.dismissUpdatePrompt}
                >
                  Más tarde
                </Button>
              )}
              <Button
                disabled={core.installingUpdate}
                onClick={() => void core.installLauncherUpdate()}
              >
                {core.installingUpdate
                  ? "Actualizando..."
                  : "Actualizar y reiniciar"}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
