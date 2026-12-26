import { useCallback, useEffect, useState } from "react";
import { AlertCircle, ArrowRight, Loader2, Plus } from "lucide-react";
import type { OfflineProfile } from "@noise/shared-types";
import type { LauncherCoreState } from "@/hooks/useLauncherCore";
import { extractErrorMessage, launcherApi } from "@/services/tauri";
import { PlayerAvatar } from "@/components/profile/PlayerAvatar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

interface LoginScreenProps {
  core: LauncherCoreState;
}

export function LoginScreen({ core }: LoginScreenProps) {
  const [accountType, setAccountType] = useState<"premium" | "offline">(
    "premium",
  );
  const [offlineProfiles, setOfflineProfiles] = useState<OfflineProfile[]>([]);
  const [username, setUsername] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadSavedProfiles = useCallback(async () => {
    if (!core.isDesktopRuntime) return;
    try {
      const list = await launcherApi.listOfflineProfiles();
      setOfflineProfiles(list);
    } catch {
      // Non-fatal
    }
  }, [core.isDesktopRuntime]);

  useEffect(() => {
    void loadSavedProfiles();
  }, [loadSavedProfiles]);

  const handleMicrosoftSignIn = async () => {
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.loginMicrosoft();
      core.setActiveProfile(profile);
    } catch (err) {
      setError(
        extractErrorMessage(
          err,
          "No se pudo iniciar sesión con tu cuenta de Microsoft.",
        ),
      );
    } finally {
      setBusy(false);
    }
  };

  const handleCreateOffline = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!username.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.loginOffline(username.trim());
      core.setActiveProfile(profile);
    } catch (err) {
      setError(
        extractErrorMessage(err, "No se pudo crear la cuenta no premium."),
      );
    } finally {
      setBusy(false);
    }
  };

  const handleSelectOffline = async (id: string) => {
    setBusy(true);
    setError(null);
    try {
      const profile = await launcherApi.selectOfflineProfile(id);
      core.setActiveProfile(profile);
    } catch (err) {
      setError(
        extractErrorMessage(err, "No se pudo seleccionar el perfil."),
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="relative flex h-screen w-screen items-center justify-center overflow-hidden bg-[#08090c] p-6 text-zinc-100">
      <div
        aria-hidden
        className="pointer-events-none absolute -top-32 left-1/2 h-[420px] w-[620px] -translate-x-1/2 rounded-full bg-emerald-500/8 blur-[140px]"
      />

      <div className="noise-enter relative z-10 w-full max-w-md space-y-6">
        <div className="flex flex-col items-center text-center space-y-2.5">
          <img
            src="/favicon.ico"
            alt="Noise Launcher"
            className="h-16 w-16 rounded-2xl object-contain drop-shadow-[0_10px_25px_rgba(0,0,0,0.6)]"
          />
          <div>
            <h1 className="text-2xl font-bold tracking-tight">
              Bienvenido a Noise Launcher
            </h1>
            <p className="text-sm text-zinc-400 mt-0.5">
              Elige cómo quieres iniciar sesión para jugar
            </p>
          </div>
        </div>

        <div className="rounded-2xl border border-white/[0.08] bg-[#0f1116]/95 p-6 shadow-2xl shadow-black/60 space-y-5">
          {/* Selector único de tipo de cuenta */}
          <div className="grid grid-cols-2 gap-1.5 rounded-xl bg-[#08090c] p-1 border border-white/[0.06]">
            <button
              type="button"
              onClick={() => {
                setAccountType("premium");
                setError(null);
              }}
              className={`rounded-lg py-2 text-xs font-semibold transition-[background-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98] cursor-pointer ${
                accountType === "premium"
                  ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              Cuenta Premium
            </button>
            <button
              type="button"
              onClick={() => {
                setAccountType("offline");
                setError(null);
              }}
              className={`rounded-lg py-2 text-xs font-semibold transition-[background-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98] cursor-pointer ${
                accountType === "offline"
                  ? "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              No Premium
            </button>
          </div>

          {error && (
            <div className="flex items-start gap-2.5 rounded-xl border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-300">
              <AlertCircle className="h-4 w-4 shrink-0 mt-0.5" />
              <span>{error}</span>
            </div>
          )}

          {accountType === "premium" ? (
            <div className="space-y-4">
              <p className="text-xs leading-relaxed text-zinc-400">
                Inicia sesión con tu cuenta oficial de Microsoft para usar tu
                skin y perfil de Minecraft Java Edition.
              </p>
              <Button
                className="w-full h-11 text-sm font-semibold"
                onClick={() => void handleMicrosoftSignIn()}
                disabled={busy}
              >
                {busy ? (
                  <>
                    <Loader2 className="h-4 w-4 animate-spin" />
                    Iniciando sesión...
                  </>
                ) : (
                  <>
                    Continuar con Microsoft
                    <ArrowRight className="h-4 w-4" />
                  </>
                )}
              </Button>
            </div>
          ) : (
            <div className="space-y-4">
              {offlineProfiles.length > 0 && (
                <div className="space-y-2">
                  <div className="text-[11px] font-medium uppercase tracking-wider text-zinc-500">
                    Cuentas guardadas
                  </div>
                  <div className="space-y-1.5 max-h-40 overflow-y-auto pr-1">
                    {offlineProfiles.map((p) => (
                      <button
                        key={p.id}
                        type="button"
                        disabled={busy}
                        onClick={() => void handleSelectOffline(p.id)}
                        className="flex w-full items-center justify-between rounded-xl border border-white/[0.06] bg-[#08090c] px-3 py-2 text-left text-sm hover:border-emerald-500/30 hover:bg-white/[0.03] transition-[border-color,background-color,transform] duration-150 active:scale-[0.99] cursor-pointer"
                      >
                        <span className="flex items-center gap-2.5 font-medium text-zinc-200">
                          <PlayerAvatar
                            username={p.username}
                            accountType="offline"
                            uuid={p.id}
                            size={28}
                          />
                          {p.username}
                        </span>
                        <ArrowRight className="h-3.5 w-3.5 text-emerald-400" />
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <form onSubmit={handleCreateOffline} className="space-y-2">
                <div className="text-[11px] font-medium uppercase tracking-wider text-zinc-500">
                  Entrar con tu nick
                </div>
                <div className="flex gap-2">
                  <Input
                    type="text"
                    placeholder="Tu nick de Minecraft"
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    disabled={busy}
                  />
                  <Button
                    type="submit"
                    variant="secondary"
                    disabled={busy || !username.trim()}
                  >
                    <Plus className="h-4 w-4" />
                    Entrar
                  </Button>
                </div>
              </form>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
