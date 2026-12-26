import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Download,
  Loader2,
  Play,
  Settings2,
  Square,
  Terminal,
  Trash2,
} from "lucide-react";
import type {
  InstallProgressEvent,
  InstanceStatus,
  ProcessStatusEvent,
  VersionCatalogItem,
} from "@noise/shared-types";
import type { NavSection } from "@/hooks/useLauncherCore";
import {
  extractErrorMessage,
  isTauriRuntime,
  launcherApi,
} from "@/services/tauri";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

interface PlayPageProps {
  onNavigate: (section: NavSection) => void;
}

const DEFAULT_BANNER = "/banners/webocraft-returns.jpg";

export function PlayPage({ onNavigate }: PlayPageProps) {
  const desktop = isTauriRuntime();
  const [status, setStatus] = useState<InstanceStatus | null>(null);
  const [versionMeta, setVersionMeta] = useState<VersionCatalogItem | null>(
    null,
  );
  const [installProgress, setInstallProgress] =
    useState<InstallProgressEvent | null>(null);
  const [launching, setLaunching] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [logs, setLogs] = useState<{ stream: string; line: string }[]>([]);
  const [showConsole, setShowConsole] = useState(false);
  const [crashInfo, setCrashInfo] = useState<{
    exitCode: number | null;
    message?: string | null;
  } | null>(null);

  const refreshStatus = useCallback(async () => {
    if (!desktop) return;
    try {
      const [instStatus, catalog] = await Promise.all([
        launcherApi.getInstanceStatus(),
        launcherApi.getVersionCatalog().catch(() => []),
      ]);
      setStatus(instStatus);
      setVersionMeta(catalog[0] ?? null);
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudo consultar el estado."));
    }
  }, [desktop]);

  useEffect(() => {
    void refreshStatus();
    if (!desktop) return;

    let unlistenInstall: (() => void) | undefined;
    let unlistenProc: (() => void) | undefined;
    let unlistenLog: (() => void) | undefined;

    void listen<InstallProgressEvent>("install://progress", (e) => {
      setInstallProgress(e.payload);
    }).then((fn) => {
      unlistenInstall = fn;
    });

    void listen<ProcessStatusEvent>("process://status", (e) => {
      if (e.payload.state === "crashed") {
        setCrashInfo({
          exitCode: e.payload.exitCode ?? null,
          message: e.payload.message ?? null,
        });
        setShowConsole(true);
      } else if (e.payload.state === "running" || e.payload.state === "starting") {
        setCrashInfo(null);
      }
      if (
        e.payload.state === "running" ||
        e.payload.state === "exited" ||
        e.payload.state === "crashed" ||
        e.payload.state === "stopped"
      ) {
        setLaunching(false);
      }
      void refreshStatus();
    }).then((fn) => {
      unlistenProc = fn;
    });

    void listen<{ instanceId: string; stream: string; line: string }>(
      "process://log",
      (e) => {
        setLogs((prev) => {
          const next = [...prev, { stream: e.payload.stream, line: e.payload.line }];
          return next.length > 250 ? next.slice(next.length - 250) : next;
        });
      },
    ).then((fn) => {
      unlistenLog = fn;
    });

    return () => {
      unlistenInstall?.();
      unlistenProc?.();
      unlistenLog?.();
    };
  }, [desktop, refreshStatus]);

  const handleInstall = async () => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    setInstallProgress(null);
    try {
      const updated = await launcherApi.installVersion();
      setStatus(updated);
    } catch (err) {
      setError(extractErrorMessage(err, "Error durante la instalación."));
    } finally {
      setBusy(false);
    }
  };

  const handleLaunch = async () => {
    if (!desktop) return;
    setBusy(true);
    setLaunching(true);
    setError(null);
    setCrashInfo(null);
    setLogs([]);
    try {
      await launcherApi.launchMinecraft();
      await refreshStatus();
    } catch (err) {
      setLaunching(false);
      setError(extractErrorMessage(err, "No se pudo iniciar Minecraft."));
    } finally {
      setBusy(false);
    }
  };

  const handleStop = async () => {
    if (!desktop || !status) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.stopMinecraft(status.instanceId);
      await refreshStatus();
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudo detener el juego."));
    } finally {
      setBusy(false);
    }
  };

  const ratio =
    installProgress && installProgress.total > 0
      ? Math.min(1, installProgress.current / installProgress.total)
      : 0;
  const bannerSrc = versionMeta?.bannerUrl || DEFAULT_BANNER;

  return (
    <div className="noise-enter space-y-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
          Jugar
        </h1>
        <p className="text-sm text-zinc-400 mt-1">
          Prepara e inicia {versionMeta?.title ?? "Webocraft: Returns"}.
        </p>
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      <div className="overflow-hidden rounded-2xl border border-white/[0.08] bg-[#0f1116] shadow-2xl shadow-black/50">
        <div className="relative h-56 w-full overflow-hidden">
          <img
            src={bannerSrc}
            alt={versionMeta?.title ?? "Webocraft: Returns"}
            className="h-full w-full object-cover object-center"
          />
          <div
            aria-hidden
            className="absolute inset-0 bg-gradient-to-t from-[#0f1116] via-[#0f1116]/45 to-transparent"
          />
          <div className="absolute bottom-5 left-6 right-6 space-y-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="info">
                Minecraft {versionMeta?.mcVersion ?? "1.20.1"} • Forge{" "}
                {versionMeta?.loaderVersion ?? "47.4.32"}
              </Badge>
              <Badge
                variant={
                  status?.running
                    ? "info"
                    : launching
                      ? "warning"
                      : status?.installed
                        ? "success"
                        : "default"
                }
              >
                {status?.running
                  ? "Jugando"
                  : launching
                    ? "Iniciando..."
                    : busy && installProgress
                      ? "Instalando..."
                      : status?.installed
                        ? "Listo para jugar"
                        : "Sin instalar"}
              </Badge>
            </div>
            <h2 className="text-2xl font-bold tracking-tight text-white">
              {versionMeta?.title ?? "Webocraft: Returns"}
            </h2>
          </div>
        </div>

        <div className="p-6 space-y-4">
          <p className="text-sm text-zinc-400">
            {versionMeta?.description ??
              "Serie oficial de supervivencia y aventura con mods en Minecraft 1.20.1 Forge."}
          </p>

          {installProgress && (
            <div className="space-y-1.5 rounded-xl border border-white/[0.06] bg-[#08090c] p-3.5">
              <div className="flex items-center justify-between text-xs text-zinc-300">
                <span>{installProgress.message}</span>
                <span className="font-mono">{Math.round(ratio * 100)}%</span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                <div
                  className="h-full w-full origin-left bg-emerald-500 transition-transform duration-150 ease-[var(--ease-out)]"
                  style={{ transform: `scaleX(${ratio})` }}
                />
              </div>
            </div>
          )}

          {launching && !status?.running && (
            <div className="flex items-center gap-2.5 rounded-xl border border-emerald-500/25 bg-emerald-500/10 px-3.5 py-2.5 text-xs text-emerald-300">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              <span>Abriendo Minecraft 1.20.1 Forge...</span>
            </div>
          )}

          <div className="flex flex-wrap items-center gap-3 pt-1">
            {status === null ? (
              <Button disabled variant="secondary" size="lg">
                Comprobando...
              </Button>
            ) : !status.installed ? (
              <Button
                size="lg"
                onClick={() => void handleInstall()}
                disabled={!desktop || busy}
              >
                <Download className="h-4 w-4" />
                {busy ? "Instalando..." : "Instalar Webocraft: Returns"}
              </Button>
            ) : status.running ? (
              <Button
                size="lg"
                variant="destructive"
                onClick={() => void handleStop()}
                disabled={!desktop || busy}
              >
                <Square className="h-4 w-4" />
                Detener Juego
              </Button>
            ) : (
              <Button
                size="lg"
                onClick={() => void handleLaunch()}
                disabled={!desktop || busy}
              >
                <Play className="h-4 w-4" />
                {busy ? "Iniciando..." : "Jugar"}
              </Button>
            )}

            <Button variant="secondary" onClick={() => onNavigate("profile")}>
              Cambiar Cuenta
            </Button>
            <Button variant="outline" onClick={() => onNavigate("settings")}>
              <Settings2 className="h-4 w-4" />
              Memoria y Pantalla
            </Button>
            <Button
              variant="ghost"
              onClick={() => setShowConsole((prev) => !prev)}
            >
              <Terminal className="h-4 w-4" />
              {showConsole ? "Ocultar registro" : "Registro del juego"}
            </Button>
          </div>

          {crashInfo && (
            <div className="flex items-start gap-2.5 rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
              <AlertTriangle className="h-4 w-4 shrink-0 text-rose-400 mt-0.5" />
              <div className="space-y-0.5">
                <p className="font-semibold text-rose-300">
                  Minecraft se cerró inesperadamente
                  {crashInfo.exitCode !== null
                    ? ` (código ${crashInfo.exitCode})`
                    : ""}
                </p>
                <p className="text-rose-200/80">
                  {crashInfo.message ||
                    "Revisa el registro integrado abajo para ver los últimos mensajes antes del cierre."}
                </p>
              </div>
            </div>
          )}

          {showConsole && (
            <div className="rounded-xl border border-white/[0.08] bg-[#06070a] overflow-hidden">
              <div className="flex items-center justify-between border-b border-white/[0.06] px-3.5 py-2">
                <span className="text-xs font-medium text-zinc-300 flex items-center gap-2">
                  <Terminal className="h-3.5 w-3.5 text-emerald-400" />
                  Registro de Minecraft ({logs.length} líneas)
                </span>
                <button
                  type="button"
                  onClick={() => setLogs([])}
                  className="inline-flex items-center gap-1 text-[11px] text-zinc-400 hover:text-zinc-200 transition-colors"
                >
                  <Trash2 className="h-3 w-3" />
                  Limpiar
                </button>
              </div>
              <div className="max-h-64 overflow-y-auto p-3 font-mono text-[11px] leading-relaxed space-y-0.5">
                {logs.length === 0 ? (
                  <p className="text-zinc-500">
                    Inicia Minecraft para ver aquí la salida y cualquier reporte de error en tiempo real.
                  </p>
                ) : (
                  logs.map((entry, idx) => (
                    <div
                      key={idx}
                      className={
                        entry.stream === "stderr" ||
                        entry.line.includes("ERROR") ||
                        entry.line.includes("Exception")
                          ? "text-rose-300 whitespace-pre-wrap break-all"
                          : "text-zinc-300 whitespace-pre-wrap break-all"
                      }
                    >
                      {entry.line}
                    </div>
                  ))
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
