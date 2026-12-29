import { useCallback, useEffect, useState } from "react";
import {
  ArrowRight,
  Gamepad2,
  Megaphone,
  Plus,
  Send,
  Settings2,
  Sparkles,
  User,
  X,
} from "lucide-react";
import type {
  AnnouncementItem,
  InstanceStatus,
  VersionCatalogItem,
} from "@noise/shared-types";
import type { LauncherCoreState, NavSection } from "@/hooks/useLauncherCore";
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

interface HomePageProps {
  core: LauncherCoreState;
  onNavigate: (section: NavSection) => void;
}

const DEFAULT_BANNER = "/banners/webocraft-returns.jpg";

export function HomePage({ core, onNavigate }: HomePageProps) {
  const desktop = isTauriRuntime();
  const [featured, setFeatured] = useState<VersionCatalogItem | null>(null);
  const [instStatus, setInstStatus] = useState<InstanceStatus | null>(null);
  const [announcements, setAnnouncements] = useState<AnnouncementItem[]>([]);
  const [showNewAnnounce, setShowNewAnnounce] = useState(false);
  const [announceTitle, setAnnounceTitle] = useState("");
  const [announceBody, setAnnounceBody] = useState("");
  const [publishing, setPublishing] = useState(false);
  const [announceError, setAnnounceError] = useState<string | null>(null);

  const isAdmin =
    core.activeProfile?.username.toLowerCase() === "xpolinomias";

  const loadHomeData = useCallback(async () => {
    if (!desktop) return;
    try {
      const [catalog, status, news] = await Promise.all([
        launcherApi.getVersionCatalog().catch(() => []),
        launcherApi.getInstanceStatus().catch(() => null),
        launcherApi.getAnnouncements().catch(() => []),
      ]);
      setFeatured(catalog[0] ?? null);
      setInstStatus(status);
      setAnnouncements(news);
    } catch {
      // Non-fatal
    }
  }, [desktop]);

  useEffect(() => {
    void loadHomeData();
  }, [loadHomeData]);

  const handlePublishAnnouncement = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!desktop || !announceTitle.trim() || !announceBody.trim()) return;
    setPublishing(true);
    setAnnounceError(null);
    try {
      const updated = await launcherApi.createAnnouncement(
        announceTitle.trim(),
        announceBody.trim(),
        true,
      );
      setAnnouncements(updated);
      setAnnounceTitle("");
      setAnnounceBody("");
      setShowNewAnnounce(false);
    } catch (err) {
      setAnnounceError(
        extractErrorMessage(err, "No se pudo publicar el anuncio."),
      );
    } finally {
      setPublishing(false);
    }
  };

  const bannerSrc = featured?.bannerUrl || DEFAULT_BANNER;

  return (
    <div className="noise-enter space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3.5">
          {core.activeProfile && (
            <PlayerAvatar
              username={core.activeProfile.username}
              accountType={core.activeProfile.accountType}
              avatarUrl={core.activeProfile.avatarUrl}
              uuid={core.activeProfile.uuid}
              size={44}
            />
          )}
          <div>
            <h1 className="text-xl font-bold tracking-tight text-zinc-100">
              {core.activeProfile
                ? `¡Hola, ${core.activeProfile.username}!`
                : "Noise Launcher"}
            </h1>
            <p className="text-xs text-zinc-400 mt-0.5">
              {core.activeProfile?.accountType === "premium"
                ? "Cuenta Premium verificada"
                : "Sesión No Premium"}
            </p>
          </div>
        </div>

        <Button
          variant="outline"
          size="sm"
          onClick={() => onNavigate("settings")}
        >
          <Settings2 className="h-3.5 w-3.5" />
          Ajustes
        </Button>
      </div>

      {/* Banner principal de la serie */}
      <div className="relative min-h-[260px] overflow-hidden rounded-2xl border border-white/10 bg-[#0c0f15] shadow-2xl shadow-black/60 flex items-end">
        <img
          src={bannerSrc}
          alt={featured?.title ?? "Webocraft: Returns"}
          className="absolute inset-0 h-full w-full object-cover object-center"
        />
        <div
          aria-hidden
          className="absolute inset-0 bg-gradient-to-t from-[#08090c] via-[#08090c]/60 to-transparent"
        />
        <div
          aria-hidden
          className="absolute inset-0 bg-gradient-to-r from-[#08090c]/85 via-[#08090c]/30 to-transparent"
        />

        <div className="relative z-10 flex w-full flex-col gap-4 p-6 md:flex-row md:items-end md:justify-between">
          <div className="space-y-2 max-w-xl">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="success">Serie Destacada</Badge>
              <Badge variant="info">
                Minecraft {featured?.mcVersion ?? "1.20.1"} •{" "}
                {featured?.loaderType ?? "Forge"}{" "}
                {featured?.loaderVersion ?? "47.4.32"}
              </Badge>
              {instStatus && (
                <Badge variant={instStatus.installed ? "success" : "default"}>
                  {instStatus.running
                    ? "Jugando"
                    : instStatus.installed
                      ? "Listo para jugar"
                      : "Sin instalar"}
                </Badge>
              )}
            </div>
            <h2 className="text-3xl font-bold tracking-tight text-white drop-shadow-sm">
              {featured?.title ?? "Webocraft: Returns"}
            </h2>
            <p className="text-sm text-zinc-200/90 leading-relaxed">
              {featured?.description ??
                "Serie oficial de supervivencia y aventura con mods en Minecraft 1.20.1 Forge."}
            </p>
          </div>

          <Button
            size="lg"
            onClick={() => onNavigate("play")}
            className="shrink-0"
          >
            <Gamepad2 className="h-4 w-4" />
            {instStatus?.installed ? "Jugar ahora" : "Ir a Jugar"}
            <ArrowRight className="h-4 w-4" />
          </Button>
        </div>
      </div>

      {/* Cuadro de Anuncios (para todos los jugadores + creación para Admin) */}
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <Megaphone className="h-4 w-4 text-emerald-400" />
                Anuncios
              </CardTitle>
              <CardDescription>
                Noticias y avisos importantes para todos los jugadores
              </CardDescription>
            </div>
            {isAdmin && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setShowNewAnnounce((v) => !v)}
              >
                {showNewAnnounce ? (
                  <>
                    <X className="h-3.5 w-3.5" />
                    Cerrar
                  </>
                ) : (
                  <>
                    <Plus className="h-3.5 w-3.5" />
                    Nuevo Anuncio
                  </>
                )}
              </Button>
            )}
          </div>
        </CardHeader>

        <CardContent className="space-y-4">
          {announceError && (
            <div className="rounded-xl border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-300">
              {announceError}
            </div>
          )}

          {isAdmin && showNewAnnounce && (
            <form
              onSubmit={handlePublishAnnouncement}
              className="space-y-3 rounded-xl border border-white/[0.08] bg-[#08090c] p-4"
            >
              <Input
                placeholder="Título del anuncio"
                value={announceTitle}
                onChange={(e) => setAnnounceTitle(e.target.value)}
                disabled={publishing}
                required
              />
              <textarea
                placeholder="Escribe el mensaje para todos los jugadores del launcher..."
                value={announceBody}
                onChange={(e) => setAnnounceBody(e.target.value)}
                disabled={publishing}
                required
                rows={3}
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm text-zinc-100 placeholder:text-zinc-500 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/50"
              />
              <div className="flex justify-end">
                <Button type="submit" size="sm" disabled={publishing}>
                  <Send className="h-3.5 w-3.5" />
                  {publishing ? "Publicando..." : "Enviar Anuncio"}
                </Button>
              </div>
            </form>
          )}

          {announcements.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/10 bg-[#0b0d12] p-5 text-center text-xs text-zinc-400">
              No hay anuncios publicados por el momento.
            </div>
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {announcements.slice(0, 6).map((item) => (
                <article
                  key={item.id}
                  className={
                    item.pinned
                      ? "rounded-xl border border-emerald-500/35 bg-[#12161f] p-4 shadow-md shadow-black/30 space-y-2 transition-colors duration-150 ease-out hover:border-emerald-400/50"
                      : "rounded-xl border border-white/[0.1] bg-[#10131a] p-4 shadow-md shadow-black/25 space-y-2 transition-colors duration-150 ease-out hover:border-white/20"
                  }
                >
                  <div className="flex items-start justify-between gap-2">
                    <h3 className="text-sm font-semibold text-zinc-100 leading-snug">
                      {item.title}
                    </h3>
                    <div className="flex items-center gap-1.5 shrink-0">
                      {item.pinned && (
                        <Badge variant="success">Fijado</Badge>
                      )}
                      <span className="text-[11px] text-zinc-500">
                        {new Date(item.publishedAt).toLocaleDateString()}
                      </span>
                    </div>
                  </div>
                  <p className="text-xs text-zinc-300 leading-relaxed whitespace-pre-wrap">
                    {item.body}
                  </p>
                </article>
              ))}
            </div>
          )}
        </CardContent>
      </Card>

      {/* Resumen del jugador */}
      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-sm">
              <User className="h-4 w-4 text-emerald-400" />
              Tu Perfil
            </CardTitle>
            <CardDescription>Cuenta activa en el launcher</CardDescription>
          </CardHeader>
          <CardContent className="flex items-center justify-between gap-3">
            {core.activeProfile ? (
              <div className="flex items-center gap-3">
                <PlayerAvatar
                  username={core.activeProfile.username}
                  accountType={core.activeProfile.accountType}
                  avatarUrl={core.activeProfile.avatarUrl}
                  uuid={core.activeProfile.uuid}
                  size={40}
                />
                <div>
                  <div className="text-sm font-semibold text-zinc-100">
                    {core.activeProfile.username}
                  </div>
                  <div className="text-xs text-zinc-400">
                    {core.activeProfile.accountType === "premium"
                      ? "Cuenta Premium"
                      : "Cuenta No Premium"}
                  </div>
                </div>
              </div>
            ) : (
              <span className="text-xs text-zinc-400">Sin sesión activa</span>
            )}
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onNavigate("profile")}
            >
              Ver Perfil
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-sm">
              <Sparkles className="h-4 w-4 text-emerald-400" />
              Explorar Versiones
            </CardTitle>
            <CardDescription>
              Modpacks disponibles para tu serie
            </CardDescription>
          </CardHeader>
          <CardContent className="flex items-center justify-between gap-3">
            <p className="text-xs text-zinc-400 leading-relaxed">
              Consulta las versiones disponibles, instala mods y revisa el
              progreso de descarga.
            </p>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onNavigate("versions")}
            >
              Versiones
            </Button>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
