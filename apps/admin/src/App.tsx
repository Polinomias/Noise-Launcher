import { useCallback, useState } from "react";
import {
  Layers,
  Lock,
  Newspaper,
  RefreshCw,
  Rocket,
  Users,
} from "lucide-react";
import { AdminApiClient, type AdminOverview } from "./api";

type Tab = "versions" | "news" | "users" | "releases";

export function App() {
  const [apiUrl, setApiUrl] = useState("http://localhost:3000");
  const [adminKey, setAdminKey] = useState("");
  const [connected, setConnected] = useState(false);
  const [tab, setTab] = useState<Tab>("versions");
  const [overview, setOverview] = useState<AdminOverview | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [mpSlug, setMpSlug] = useState("");
  const [mpName, setMpName] = useState("");
  const [mpDesc, setMpDesc] = useState("");
  const [newsTitle, setNewsTitle] = useState("");
  const [newsBody, setNewsBody] = useState("");

  const loadOverview = useCallback(async () => {
    if (!adminKey) return;
    setError(null);
    try {
      const client = new AdminApiClient(apiUrl, adminKey);
      const data = await client.getOverview();
      setOverview(data);
      setConnected(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to connect.");
    }
  }, [apiUrl, adminKey]);

  const handleConnect = async (e: React.FormEvent) => {
    e.preventDefault();
    await loadOverview();
  };

  const handleCreateModpack = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const client = new AdminApiClient(apiUrl, adminKey);
      await client.createModpack({
        slug: mpSlug,
        name: mpName,
        description: mpDesc,
      });
      setMpSlug("");
      setMpName("");
      setMpDesc("");
      await loadOverview();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to create modpack.");
    }
  };

  const handleCreateNews = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const client = new AdminApiClient(apiUrl, adminKey);
      await client.createNews({
        title: newsTitle,
        body: newsBody,
        pinned: false,
        publishNow: true,
      });
      setNewsTitle("");
      setNewsBody("");
      await loadOverview();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to publish news.");
    }
  };

  if (!connected) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#09090b] p-6">
        <form
          onSubmit={handleConnect}
          className="w-full max-w-md space-y-4 rounded-xl border border-zinc-800 bg-[#111114] p-6"
        >
          <div className="flex items-center gap-2 text-lg font-semibold">
            <Lock className="h-5 w-5 text-emerald-400" />
            Noise Admin Dashboard
          </div>
          {error && (
            <div className="rounded-lg border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-300">
              {error}
            </div>
          )}
          <label className="block space-y-1 text-xs text-zinc-400">
            <span>Backend API URL</span>
            <input
              type="url"
              value={apiUrl}
              onChange={(e) => setApiUrl(e.target.value)}
              className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm text-zinc-100"
              required
            />
          </label>
          <label className="block space-y-1 text-xs text-zinc-400">
            <span>Admin Key</span>
            <input
              type="password"
              value={adminKey}
              onChange={(e) => setAdminKey(e.target.value)}
              className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm text-zinc-100"
              required
            />
          </label>
          <button
            type="submit"
            className="h-9 w-full rounded-lg bg-emerald-500 text-sm font-semibold text-zinc-950 hover:bg-emerald-400 cursor-pointer"
          >
            Connect
          </button>
        </form>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-[#09090b] text-zinc-100 p-6">
      <div className="mx-auto max-w-6xl space-y-6">
        <header className="flex flex-wrap items-center justify-between gap-4 border-b border-zinc-800 pb-4">
          <h1 className="text-xl font-bold">Noise Launcher Administration</h1>
          <div className="flex items-center gap-2">
            {(
              [
                ["versions", "Versions", Layers],
                ["news", "News", Newspaper],
                ["users", "Users", Users],
                ["releases", "Launcher Releases", Rocket],
              ] as const
            ).map(([id, label, Icon]) => (
              <button
                key={id}
                type="button"
                onClick={() => setTab(id)}
                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm cursor-pointer ${
                  tab === id
                    ? "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30"
                    : "text-zinc-400 hover:bg-zinc-900"
                }`}
              >
                <Icon className="h-4 w-4" />
                {label}
              </button>
            ))}
            <button
              type="button"
              onClick={() => void loadOverview()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 px-3 py-1.5 text-sm text-zinc-300 hover:bg-zinc-900 cursor-pointer"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Refresh
            </button>
          </div>
        </header>

        {error && (
          <div className="rounded-lg border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-300">
            {error}
          </div>
        )}

        {tab === "versions" && (
          <div className="grid gap-6 md:grid-cols-2">
            <form
              onSubmit={handleCreateModpack}
              className="space-y-3 rounded-xl border border-zinc-800 bg-[#111114] p-5"
            >
              <h2 className="font-semibold">Create Modpack</h2>
              <input
                placeholder="Slug (e.g. survival-series)"
                value={mpSlug}
                onChange={(e) => setMpSlug(e.target.value)}
                className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm"
                required
              />
              <input
                placeholder="Display Name"
                value={mpName}
                onChange={(e) => setMpName(e.target.value)}
                className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm"
                required
              />
              <input
                placeholder="Description"
                value={mpDesc}
                onChange={(e) => setMpDesc(e.target.value)}
                className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm"
                required
              />
              <button
                type="submit"
                className="h-9 rounded-lg bg-emerald-500 px-4 text-sm font-semibold text-zinc-950 cursor-pointer"
              >
                Create Modpack
              </button>
            </form>

            <div className="space-y-3 rounded-xl border border-zinc-800 bg-[#111114] p-5">
              <h2 className="font-semibold">
                Versions ({overview?.versions.length ?? 0})
              </h2>
              {overview?.versions.map((v) => (
                <div
                  key={v.id}
                  className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm"
                >
                  <div>
                    <div className="font-medium">
                      {v.modpack.name} {v.version}
                    </div>
                    <div className="text-xs text-zinc-400">
                      MC {v.minecraftVersion} • {v.loaderType} {v.loaderVersion}{" "}
                      • {v._count.files} files • {v.status}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      const client = new AdminApiClient(apiUrl, adminKey);
                      if (v.status === "PUBLISHED") {
                        await client.unpublishVersion(v.id);
                      } else {
                        await client.publishVersion(v.id);
                      }
                      await loadOverview();
                    }}
                    className="rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:bg-zinc-800 cursor-pointer"
                  >
                    {v.status === "PUBLISHED" ? "Unpublish" : "Publish"}
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "news" && (
          <div className="grid gap-6 md:grid-cols-2">
            <form
              onSubmit={handleCreateNews}
              className="space-y-3 rounded-xl border border-zinc-800 bg-[#111114] p-5"
            >
              <h2 className="font-semibold">Publish Announcement</h2>
              <input
                placeholder="Title"
                value={newsTitle}
                onChange={(e) => setNewsTitle(e.target.value)}
                className="h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm"
                required
              />
              <textarea
                placeholder="Markdown or plain text body"
                value={newsBody}
                onChange={(e) => setNewsBody(e.target.value)}
                className="min-h-28 w-full rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm"
                required
              />
              <button
                type="submit"
                className="h-9 rounded-lg bg-emerald-500 px-4 text-sm font-semibold text-zinc-950 cursor-pointer"
              >
                Publish News
              </button>
            </form>
            <div className="space-y-2 rounded-xl border border-zinc-800 bg-[#111114] p-5">
              <h2 className="font-semibold">
                Published Posts ({overview?.news.length ?? 0})
              </h2>
              {overview?.news.map((n) => (
                <div
                  key={n.id}
                  className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm"
                >
                  {n.title}
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "users" && (
          <div className="rounded-xl border border-zinc-800 bg-[#111114] p-5 space-y-2">
            <h2 className="font-semibold">
              Users ({overview?.users.length ?? 0})
            </h2>
            {overview?.users.map((u) => (
              <div
                key={u.id}
                className="flex justify-between rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm"
              >
                <span>{u.username}</span>
                <span className="text-xs text-zinc-400">
                  {u.accountKind} • {u.role ?? "PLAYER"}
                </span>
              </div>
            ))}
          </div>
        )}

        {tab === "releases" && (
          <div className="rounded-xl border border-zinc-800 bg-[#111114] p-5 space-y-2">
            <h2 className="font-semibold">
              Launcher Releases ({overview?.releases.length ?? 0})
            </h2>
            {overview?.releases.map((r) => (
              <div
                key={r.id}
                className="flex justify-between rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-sm"
              >
                <span>v{r.version}</span>
                <span className="text-xs text-zinc-400">
                  {r.channel} • {r.mandatory ? "Mandatory" : "Optional"}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
