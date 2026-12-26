import { useEffect, useState } from "react";
import { ArrowUpCircle, Check, RefreshCw, Save } from "lucide-react";
import type { LauncherSettings } from "@noise/shared-types";
import type { LauncherCoreState } from "@/hooks/useLauncherCore";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

interface SettingsPageProps {
  core: LauncherCoreState;
}

export function SettingsPage({ core }: SettingsPageProps) {
  const [draft, setDraft] = useState<LauncherSettings | null>(core.settings);
  const [savedBanner, setSavedBanner] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setDraft(core.settings);
  }, [core.settings]);

  const handleSave = async () => {
    if (!draft) return;
    setSaving(true);
    setSavedBanner(false);
    const ok = await core.saveSettings(draft);
    setSaving(false);
    if (ok) {
      setSavedBanner(true);
      setTimeout(() => setSavedBanner(false), 2500);
    }
  };

  if (!draft) {
    return (
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Settings
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Launcher configuration is managed by the Rust core.
          </p>
        </div>
        <Card>
          <CardHeader>
            <CardTitle>Settings Unavailable in Browser Preview</CardTitle>
            <CardDescription>
              Run the desktop app with Tauri (`pnpm tauri:dev`) to load and
              persist configuration via the Rust core.
            </CardDescription>
          </CardHeader>
        </Card>
      </div>
    );
  }

  return (
    <div className="noise-enter space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Ajustes
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Configura la memoria RAM, resolución de pantalla y preferencias del
            launcher.
          </p>
        </div>
        <div className="flex items-center gap-3">
          {savedBanner && (
            <span className="inline-flex items-center gap-1.5 text-xs font-medium text-emerald-400">
              <Check className="h-4 w-4" />
              Saved to Rust config
            </span>
          )}
          <Button onClick={handleSave} disabled={saving}>
            <Save className="h-4 w-4" />
            {saving ? "Saving..." : "Save Settings"}
          </Button>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Java &amp; Memory</CardTitle>
            <CardDescription>
              JVM allocation and executable path
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="grid grid-cols-2 gap-3">
              <label className="space-y-1.5 text-xs text-zinc-400">
                <span>Min RAM (MB)</span>
                <Input
                  type="number"
                  min={512}
                  max={65536}
                  step={256}
                  value={draft.minRamMb}
                  onChange={(e) =>
                    setDraft({ ...draft, minRamMb: Number(e.target.value) })
                  }
                />
              </label>
              <label className="space-y-1.5 text-xs text-zinc-400">
                <span>Max RAM (MB)</span>
                <Input
                  type="number"
                  min={1024}
                  max={65536}
                  step={256}
                  value={draft.maxRamMb}
                  onChange={(e) =>
                    setDraft({ ...draft, maxRamMb: Number(e.target.value) })
                  }
                />
              </label>
            </div>
            <label className="block space-y-1.5 text-xs text-zinc-400">
              <span>Java Executable (optional override)</span>
              <Input
                type="text"
                placeholder="Auto-detect Java 17"
                value={draft.javaPath ?? ""}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    javaPath: e.target.value.trim() || null,
                  })
                }
              />
            </label>
            <label className="block space-y-1.5 text-xs text-zinc-400">
              <span>Game Directory</span>
              <Input
                type="text"
                value={draft.gameDir}
                onChange={(e) =>
                  setDraft({ ...draft, gameDir: e.target.value })
                }
              />
            </label>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Display, Downloads &amp; Updates</CardTitle>
            <CardDescription>
              Window dimensions and transfer behavior
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="grid grid-cols-2 gap-3">
              <label className="space-y-1.5 text-xs text-zinc-400">
                <span>Width (px)</span>
                <Input
                  type="number"
                  min={640}
                  max={7680}
                  value={draft.resolutionWidth}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      resolutionWidth: Number(e.target.value),
                    })
                  }
                />
              </label>
              <label className="space-y-1.5 text-xs text-zinc-400">
                <span>Height (px)</span>
                <Input
                  type="number"
                  min={480}
                  max={4320}
                  value={draft.resolutionHeight}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      resolutionHeight: Number(e.target.value),
                    })
                  }
                />
              </label>
            </div>

            <label className="block space-y-1.5 text-xs text-zinc-400">
              <span>Download Concurrency (1–16)</span>
              <Input
                type="number"
                min={1}
                max={16}
                value={draft.downloadConcurrency}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    downloadConcurrency: Number(e.target.value),
                  })
                }
              />
            </label>

            <div className="flex items-center justify-between pt-1">
              <span className="text-sm text-zinc-300">Start Fullscreen</span>
              <Switch
                checked={draft.fullscreen}
                onCheckedChange={(checked) =>
                  setDraft({ ...draft, fullscreen: checked })
                }
              />
            </div>

            <div className="flex items-center justify-between">
              <span className="text-sm text-zinc-300">
                Automatic Launcher Updates
              </span>
              <Switch
                checked={draft.autoUpdate}
                onCheckedChange={(checked) =>
                  setDraft({ ...draft, autoUpdate: checked })
                }
              />
            </div>

            <div className="flex items-center justify-between">
              <span className="text-sm text-zinc-300">
                Close Launcher on Game Start
              </span>
              <Switch
                checked={draft.closeLauncherOnLaunch}
                onCheckedChange={(checked) =>
                  setDraft({ ...draft, closeLauncherOnLaunch: checked })
                }
              />
            </div>

            <div className="mt-2 rounded-xl border border-white/[0.06] bg-[#08090c] p-3.5 space-y-2.5">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <p className="text-xs font-medium text-zinc-200">
                    Actualizaciones de Noise Launcher
                  </p>
                  <p className="text-[11px] text-zinc-500">
                    Versión actual: v{core.info?.version ?? "0.1.0"}
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={core.checkingUpdate || core.installingUpdate}
                  onClick={() => void core.checkForUpdates(false)}
                >
                  <RefreshCw
                    className={`h-3.5 w-3.5 ${
                      core.checkingUpdate ? "animate-spin" : ""
                    }`}
                  />
                  {core.checkingUpdate
                    ? "Buscando..."
                    : "Buscar actualizaciones"}
                </Button>
              </div>

              {core.launcherUpdate?.updateAvailable && (
                <div className="flex items-center justify-between gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2">
                  <span className="text-xs text-emerald-300">
                    Nueva versión v{core.launcherUpdate.latestVersion} disponible
                  </span>
                  <Button
                    size="sm"
                    disabled={core.installingUpdate}
                    onClick={() => void core.installLauncherUpdate()}
                  >
                    <ArrowUpCircle className="h-3.5 w-3.5" />
                    {core.installingUpdate ? "Actualizando..." : "Actualizar"}
                  </Button>
                </div>
              )}

              {core.launcherUpdate && !core.launcherUpdate.updateAvailable && (
                <p className="text-xs text-emerald-400">
                  Tienes la última versión instalada.
                </p>
              )}

              {core.updateError && (
                <p className="text-xs text-amber-300">{core.updateError}</p>
              )}
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
