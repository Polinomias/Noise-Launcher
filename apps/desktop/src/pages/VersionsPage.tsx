import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Check, Download, Pencil, Play, Plus, X } from "lucide-react";
import type {
  InstallProgressEvent,
  InstanceStatus,
  ModLoaderType,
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
import { Input } from "@/components/ui/input";

interface VersionsPageProps {
  onNavigate: (section: NavSection) => void;
  isAdmin?: boolean;
}

const DEFAULT_BANNER = "/banners/webocraft-returns.jpg";

export function VersionsPage({ onNavigate, isAdmin }: VersionsPageProps) {
  const desktop = isTauriRuntime();
  const [catalog, setCatalog] = useState<VersionCatalogItem[]>([]);
  const [statuses, setStatuses] = useState<Record<string, InstanceStatus>>({});
  const [progress, setProgress] = useState<InstallProgressEvent | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftTitle, setDraftTitle] = useState("");
  const [draftDesc, setDraftDesc] = useState("");
  const [draftBanner, setDraftBanner] = useState("");
  const [draftModsDir, setDraftModsDir] = useState(
    "C:\\Users\\Polinomias\\Desktop\\ModPack WeboCraft Returns",
  );

  const [showCreate, setShowCreate] = useState(false);
  const [newId, setNewId] = useState("");
  const [newTitle, setNewTitle] = useState("");
  const [newDesc, setNewDesc] = useState("");
  const [newMcVersion, setNewMcVersion] = useState("1.20.1");
  const [newLoaderType, setNewLoaderType] = useState<ModLoaderType>("forge");
  const [newLoaderVersion, setNewLoaderVersion] = useState("47.4.32");
  const [newBanner, setNewBanner] = useState(DEFAULT_BANNER);
  const [newModsDir, setNewModsDir] = useState("");

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!desktop) return;
    try {
      const items = await launcherApi.getVersionCatalog();
      setCatalog(items);
      const statusEntries = await Promise.all(
        items.map(async (it) => {
          const st = await launcherApi.getInstanceStatus(it.id).catch(() => null);
          return [it.id, st] as const;
        }),
      );
      const map: Record<string, InstanceStatus> = {};
      for (const [id, st] of statusEntries) {
        if (st) map[id] = st;
      }
      setStatuses(map);
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudieron cargar las versiones."));
    }
  }, [desktop]);

  useEffect(() => {
    void loadAll();
    if (!desktop) return;
    let unlisten: (() => void) | undefined;
    void listen<InstallProgressEvent>("install://progress", (e) => {
      setProgress(e.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [desktop, loadAll]);

  const handleInstall = async (id: string) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    setProgress(null);
    try {
      const updated = await launcherApi.installVersion(id);
      setStatuses((prev) => ({ ...prev, [id]: updated }));
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudo instalar la versión."));
    } finally {
      setBusy(false);
    }
  };

  const handleCreateVersion = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      const created = await launcherApi.createVersionItem({
        id: newId.trim().toLowerCase(),
        title: newTitle.trim(),
        description: newDesc.trim(),
        bannerUrl: newBanner.trim() || DEFAULT_BANNER,
        iconUrl: null,
        modsSourceDir: newModsDir.trim() || null,
        mcVersion: newMcVersion.trim(),
        loaderType: newLoaderType,
        loaderVersion: newLoaderVersion.trim(),
      });
      setCatalog(created);
      setShowCreate(false);
      setNewId("");
      setNewTitle("");
      setNewDesc("");
      setNewModsDir("");
      await loadAll();
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudo crear la versión."));
    } finally {
      setBusy(false);
    }
  };

  const startEdit = (item: VersionCatalogItem) => {
    setEditingId(item.id);
    setDraftTitle(item.title);
    setDraftDesc(item.description);
    setDraftBanner(item.bannerUrl ?? DEFAULT_BANNER);
    setDraftModsDir(
      item.modsSourceDir ??
        "C:\\Users\\Polinomias\\Desktop\\ModPack WeboCraft Returns",
    );
  };

  const handleSyncMods = async (id: string, dir: string) => {
    if (!desktop || !dir.trim()) return;
    setBusy(true);
    setError(null);
    setProgress(null);
    try {
      const updated = await launcherApi.syncLocalMods(dir.trim(), id);
      setStatuses((prev) => ({ ...prev, [id]: updated }));
    } catch (err) {
      setError(extractErrorMessage(err, "No se pudieron instalar los mods."));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveMeta = async (item: VersionCatalogItem) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await launcherApi.updateVersionMetadata({
        ...item,
        title: draftTitle,
        description: draftDesc,
        bannerUrl: draftBanner.trim() || DEFAULT_BANNER,
        modsSourceDir: draftModsDir.trim() || null,
      });
      setCatalog(updated);
      setEditingId(null);
    } catch (err) {
      setError(
        extractErrorMessage(err, "No se pudo actualizar la versión."),
      );
    } finally {
      setBusy(false);
    }
  };

  const pct =
    progress && progress.total > 0
      ? Math.min(1, progress.current / progress.total)
      : 0;

  return (
    <div className="noise-enter space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Versiones
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Elige e instala las versiones disponibles para jugar.
          </p>
        </div>
        {isAdmin && (
          <Button
            variant="secondary"
            onClick={() => setShowCreate((v) => !v)}
          >
            {showCreate ? (
              <>
                <X className="h-4 w-4" />
                Cancelar
              </>
            ) : (
              <>
                <Plus className="h-4 w-4" />
                Crear Nueva Versión
              </>
            )}
          </Button>
        )}
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      {isAdmin && showCreate && (
        <form
          onSubmit={handleCreateVersion}
          className="space-y-4 rounded-2xl border border-white/[0.08] bg-[#0f1116] p-5 shadow-xl"
        >
          <h2 className="text-base font-semibold text-zinc-100">
            Crear Nueva Versión
          </h2>
          <div className="grid gap-3 md:grid-cols-2">
            <Input
              placeholder="ID único (ej. webocraft-s2)"
              value={newId}
              onChange={(e) => setNewId(e.target.value)}
              required
            />
            <Input
              placeholder="Título (ej. Webocraft: Season 2)"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
              required
            />
            <Input
              placeholder="Minecraft (ej. 1.20.1)"
              value={newMcVersion}
              onChange={(e) => setNewMcVersion(e.target.value)}
              required
            />
            <div className="flex gap-2">
              <select
                value={newLoaderType}
                onChange={(e) =>
                  setNewLoaderType(e.target.value as ModLoaderType)
                }
                className="h-9 rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm text-zinc-100"
              >
                <option value="forge">Forge</option>
                <option value="vanilla">Vanilla</option>
                <option value="fabric">Fabric</option>
                <option value="neoforge">NeoForge</option>
              </select>
              <Input
                placeholder="Versión Loader (ej. 47.4.32)"
                value={newLoaderVersion}
                onChange={(e) => setNewLoaderVersion(e.target.value)}
                required
              />
            </div>
            <Input
              placeholder="URL del Banner"
              value={newBanner}
              onChange={(e) => setNewBanner(e.target.value)}
            />
            <Input
              placeholder="Carpeta de Mods (opcional)"
              value={newModsDir}
              onChange={(e) => setNewModsDir(e.target.value)}
            />
          </div>
          <Input
            placeholder="Descripción de la versión"
            value={newDesc}
            onChange={(e) => setNewDesc(e.target.value)}
            required
          />
          <Button type="submit" disabled={busy}>
            <Plus className="h-4 w-4" />
            {busy ? "Creando..." : "Publicar Versión"}
          </Button>
        </form>
      )}

      <div className="space-y-5">
        {catalog.map((item) => {
          const isEditing = editingId === item.id;
          const st = statuses[item.id];
          const isInstalled = st?.installed ?? false;
          const bannerSrc = item.bannerUrl || DEFAULT_BANNER;

          return (
            <div
              key={item.id}
              className="overflow-hidden rounded-2xl border border-white/[0.08] bg-[#0f1116] shadow-xl shadow-black/50"
            >
              <div className="relative h-48 w-full overflow-hidden">
                <img
                  src={bannerSrc}
                  alt={item.title}
                  className="h-full w-full object-cover object-center"
                />
                <div
                  aria-hidden
                  className="absolute inset-0 bg-gradient-to-t from-[#0f1116] via-[#0f1116]/45 to-transparent"
                />
                {isAdmin && !isEditing && (
                  <div className="absolute top-3 right-3">
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => startEdit(item)}
                    >
                      <Pencil className="h-3.5 w-3.5" />
                      Editar Banner y Datos
                    </Button>
                  </div>
                )}
                <div className="absolute bottom-3 left-5 right-5 flex flex-wrap items-center gap-2">
                  <Badge variant="default">MC {item.mcVersion}</Badge>
                  <Badge variant="info">
                    {item.loaderType} {item.loaderVersion}
                  </Badge>
                  <Badge variant={isInstalled ? "success" : "default"}>
                    {busy && progress
                      ? "Instalando..."
                      : isInstalled
                        ? `Instalado (${st?.modsCount ?? 0} mods)`
                        : "Sin instalar"}
                  </Badge>
                </div>
              </div>

              <div className="p-5 space-y-4">
                <div>
                  <h2 className="text-xl font-bold tracking-tight text-zinc-100">
                    {item.title}
                  </h2>
                  <p className="text-sm text-zinc-400 mt-1">
                    {item.description}
                  </p>
                </div>

                {progress && progress.instanceId === item.id && (
                  <div className="space-y-1.5 rounded-xl border border-white/[0.06] bg-[#08090c] p-3">
                    <div className="flex items-center justify-between text-xs text-zinc-300">
                      <span>{progress.message}</span>
                      <span className="font-mono">
                        {Math.round(pct * 100)}%
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                      <div
                        className="h-full w-full origin-left bg-emerald-500 transition-transform duration-150 ease-[var(--ease-out)]"
                        style={{ transform: `scaleX(${pct})` }}
                      />
                    </div>
                  </div>
                )}

                {isEditing ? (
                  <div className="space-y-3 rounded-xl border border-white/[0.07] bg-[#08090c] p-4">
                    <label className="block space-y-1 text-xs text-zinc-400">
                      <span>Título</span>
                      <Input
                        value={draftTitle}
                        onChange={(e) => setDraftTitle(e.target.value)}
                      />
                    </label>
                    <label className="block space-y-1 text-xs text-zinc-400">
                      <span>Descripción</span>
                      <Input
                        value={draftDesc}
                        onChange={(e) => setDraftDesc(e.target.value)}
                      />
                    </label>
                    <label className="block space-y-1 text-xs text-zinc-400">
                      <span>URL del Banner</span>
                      <Input
                        placeholder="/banners/webocraft-returns.jpg o https://..."
                        value={draftBanner}
                        onChange={(e) => setDraftBanner(e.target.value)}
                      />
                    </label>
                    <label className="block space-y-1 text-xs text-zinc-400">
                      <span>Carpeta de Mods (.jar)</span>
                      <Input
                        placeholder="C:\Users\Polinomias\Desktop\ModPack WeboCraft Returns"
                        value={draftModsDir}
                        onChange={(e) => setDraftModsDir(e.target.value)}
                      />
                    </label>
                    <div className="flex flex-wrap gap-2">
                      <Button
                        size="sm"
                        onClick={() => void handleSaveMeta(item)}
                        disabled={busy || !draftTitle.trim()}
                      >
                        <Check className="h-3.5 w-3.5" />
                        Guardar
                      </Button>
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() =>
                          void handleSyncMods(item.id, draftModsDir)
                        }
                        disabled={busy || !draftModsDir.trim()}
                      >
                        <Download className="h-3.5 w-3.5" />
                        Instalar Mods ahora
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setEditingId(null)}
                      >
                        <X className="h-3.5 w-3.5" />
                        Cancelar
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-wrap gap-3">
                    {!isInstalled ? (
                      <Button
                        onClick={() => void handleInstall(item.id)}
                        disabled={!desktop || busy}
                      >
                        <Download className="h-4 w-4" />
                        {busy ? "Instalando..." : `Instalar ${item.title}`}
                      </Button>
                    ) : (
                      <>
                        <Button onClick={() => onNavigate("play")}>
                          <Play className="h-4 w-4" />
                          Ir a Jugar
                        </Button>
                        {isAdmin && (
                          <Button
                            variant="secondary"
                            onClick={() =>
                              void handleSyncMods(
                                item.id,
                                item.modsSourceDir ?? draftModsDir,
                              )
                            }
                            disabled={busy}
                          >
                            <Download className="h-4 w-4" />
                            Sincronizar Mods ({st?.modsCount ?? 0})
                          </Button>
                        )}
                      </>
                    )}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
