import { useCallback, useEffect, useState } from "react";
import {
  CheckCircle2,
  LogOut,
  Plus,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  User,
} from "lucide-react";
import type {
  OfflineProfile,
  UserProfile,
  WhitelistEntry,
} from "@noise/shared-types";
import type { NavSection } from "@/hooks/useLauncherCore";
import {
  extractErrorMessage,
  isTauriRuntime,
  launcherApi,
} from "@/services/tauri";
import { PlayerAvatar } from "@/components/profile/PlayerAvatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";

interface ProfilePageProps {
  onNavigate: (section: NavSection) => void;
  onProfileUpdated?: () => void;
}

export function ProfilePage({
  onNavigate,
  onProfileUpdated,
}: ProfilePageProps) {
  const desktop = isTauriRuntime();
  const [activeProfile, setActiveProfile] = useState<UserProfile | null>(null);
  const [offlineProfiles, setOfflineProfiles] = useState<OfflineProfile[]>([]);
  const [whitelist, setWhitelist] = useState<WhitelistEntry[]>([]);
  const [newWhitelistNick, setNewWhitelistNick] = useState("");
  const [wamAvailable, setWamAvailable] = useState<boolean | null>(null);
  const [newUsername, setNewUsername] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadProfiles = useCallback(async () => {
    if (!desktop) return;
    try {
      const [active, offlineList, wam, wl] = await Promise.all([
        launcherApi.getUserProfile(),
        launcherApi.listOfflineProfiles(),
        launcherApi.checkWamAvailable().catch(() => false),
        launcherApi.listWhitelist().catch(() => []),
      ]);
      setActiveProfile(active);
      setOfflineProfiles(offlineList);
      setWamAvailable(wam);
      setWhitelist(wl);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load profiles.");
    }
  }, [desktop]);

  useEffect(() => {
    void loadProfiles();
  }, [loadProfiles]);

  const handleMicrosoftLogin = async () => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.loginMicrosoft();
      setActiveProfile(profile);
      onProfileUpdated?.();
    } catch (err) {
      setError(
        extractErrorMessage(err, "Microsoft WAM authentication failed."),
      );
    } finally {
      setBusy(false);
    }
  };

  const handleLogout = async () => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.logout();
      await loadProfiles();
      onProfileUpdated?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Logout failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleCreateOffline = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!desktop || !newUsername.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.loginOffline(newUsername.trim());
      setActiveProfile(profile);
      setNewUsername("");
      await loadProfiles();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to create offline profile.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handleSelectOffline = async (id: string) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.selectOfflineProfile(id);
      setActiveProfile(profile);
      onProfileUpdated?.();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to select offline profile.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteOffline = async (id: string) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.deleteOfflineProfile(id);
      await loadProfiles();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to delete offline profile.",
      );
    } finally {
      setBusy(false);
    }
  };

  const isAdmin =
    activeProfile?.username.toLowerCase() === "xpolinomias";

  const handleAddWhitelist = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!desktop || !newWhitelistNick.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.addWhitelistUser(newWhitelistNick.trim());
      setNewWhitelistNick("");
      await loadProfiles();
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to add user to whitelist."));
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveWhitelist = async (id: string) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.removeWhitelistUser(id);
      await loadProfiles();
    } catch (err) {
      setError(
        extractErrorMessage(err, "Failed to remove user from whitelist."),
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="noise-enter space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Perfil
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Administra tu cuenta Premium de Microsoft o tus cuentas No Premium.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => onNavigate("play")}>
          Ir a Jugar
        </Button>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      {activeProfile && (
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-3">
                <PlayerAvatar
                  username={activeProfile.username}
                  accountType={activeProfile.accountType}
                  avatarUrl={activeProfile.avatarUrl}
                  uuid={activeProfile.uuid}
                  size={44}
                />
                <div>
                  <CardTitle className="flex items-center gap-2">
                    <User className="h-4 w-4 text-emerald-400" />
                    {activeProfile.username}
                  </CardTitle>
                  <CardDescription className="font-mono text-xs mt-0.5">
                    UUID: {activeProfile.uuid}
                  </CardDescription>
                </div>
              </div>
              <Badge
                variant={
                  activeProfile.accountType === "premium" ? "success" : "warning"
                }
              >
                {activeProfile.accountType === "premium"
                  ? "Microsoft Premium"
                  : "Offline Account"}
              </Badge>
            </div>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center justify-between gap-4 text-sm">
            <div className="flex items-center gap-2 text-zinc-300">
              {activeProfile.entitlementVerified ? (
                <>
                  <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                  <span>Minecraft Java Edition ownership verified</span>
                </>
              ) : (
                <>
                  <ShieldAlert className="h-4 w-4 text-amber-400" />
                  <span>
                    Local offline identity (multiplayer depends on server
                    configuration)
                  </span>
                </>
              )}
            </div>
            {activeProfile.accountType === "premium" && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handleLogout()}
                disabled={busy}
              >
                <LogOut className="h-4 w-4" />
                Sign Out
              </Button>
            )}
          </CardContent>
        </Card>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <CardTitle className="flex items-center gap-2 text-base">
                <ShieldCheck className="h-4 w-4 text-emerald-400" />
                Cuenta Premium (Microsoft)
              </CardTitle>
              <Badge variant={wamAvailable ? "success" : "default"}>
                {wamAvailable ? "Disponible" : "Cargando"}
              </Badge>
            </div>
            <CardDescription>
              Inicia sesión con tu cuenta oficial de Microsoft para usar tu skin
              y nombre original.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <Button
              onClick={() => void handleMicrosoftLogin()}
              disabled={!desktop || busy}
            >
              Iniciar sesión con Microsoft
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <CardTitle className="flex items-center gap-2 text-base">
                <ShieldAlert className="h-4 w-4 text-amber-400" />
                Cuentas No Premium
              </CardTitle>
              <Badge variant="warning">Local</Badge>
            </div>
            <CardDescription>
              Crea y cambia entre perfiles locales con tu propio nick.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <form onSubmit={handleCreateOffline} className="flex gap-2">
              <Input
                type="text"
                placeholder="Username (3–16 chars)"
                value={newUsername}
                onChange={(e) => setNewUsername(e.target.value)}
                disabled={!desktop || busy}
              />
              <Button
                type="submit"
                variant="secondary"
                disabled={!desktop || busy || !newUsername.trim()}
              >
                <Plus className="h-4 w-4" />
                Create
              </Button>
            </form>

            {offlineProfiles.length === 0 ? (
              <div className="text-xs text-zinc-500">
                No offline profiles saved yet.
              </div>
            ) : (
              <div className="space-y-2">
                {offlineProfiles.map((p) => {
                  const isActive = activeProfile?.id === p.id;
                  return (
                    <div
                      key={p.id}
                      className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2"
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <PlayerAvatar
                          username={p.username}
                          accountType="offline"
                          uuid={p.id}
                          size={30}
                        />
                        <div className="min-w-0">
                          <div className="text-sm font-medium text-zinc-200 truncate">
                            {p.username}
                          </div>
                          <div className="text-[11px] text-zinc-500 font-mono truncate">
                            {p.id}
                          </div>
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <Button
                          variant={isActive ? "primary" : "outline"}
                          size="sm"
                          onClick={() => void handleSelectOffline(p.id)}
                          disabled={busy || isActive}
                        >
                          {isActive ? "Active" : "Select"}
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`Delete ${p.username}`}
                          onClick={() => void handleDeleteOffline(p.id)}
                          disabled={busy}
                        >
                          <Trash2 className="h-4 w-4 text-zinc-400 hover:text-red-400" />
                        </Button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {isAdmin && (
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <CardTitle className="flex items-center gap-2 text-base">
                <ShieldCheck className="h-4 w-4 text-emerald-400" />
                Launcher Whitelist (Admin: xPolinomias)
              </CardTitle>
              <Badge variant="success">Owner</Badge>
            </div>
            <CardDescription>
              Add Minecraft usernames (Premium or Offline) allowed to sign in to
              Noise Launcher. Unlisted users see: &quot;Tu no has sido invitado a
              ninguna serie de Noise&quot;.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <form onSubmit={handleAddWhitelist} className="flex gap-2">
              <Input
                type="text"
                placeholder="Player username (e.g. Notch)"
                value={newWhitelistNick}
                onChange={(e) => setNewWhitelistNick(e.target.value)}
                disabled={busy}
              />
              <Button
                type="submit"
                disabled={busy || !newWhitelistNick.trim()}
              >
                <Plus className="h-4 w-4" />
                Allow User
              </Button>
            </form>

            {whitelist.length === 0 ? (
              <div className="text-xs text-zinc-500">
                Only xPolinomias is currently allowed. Add invited players
                above.
              </div>
            ) : (
              <div className="space-y-2">
                {whitelist.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-sm"
                  >
                    <div>
                      <span className="font-medium text-zinc-200">
                        {entry.username}
                      </span>
                      <span className="ml-2 text-xs text-zinc-500">
                        Added by {entry.addedBy}
                      </span>
                    </div>
                    <Button
                      variant="ghost"
                      size="icon"
                      onClick={() => void handleRemoveWhitelist(entry.id)}
                      disabled={busy}
                    >
                      <Trash2 className="h-4 w-4 text-zinc-400 hover:text-red-400" />
                    </Button>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
