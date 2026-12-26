import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Download, RefreshCw, XCircle } from "lucide-react";
import type { DownloadProgressSnapshot } from "@noise/shared-types";
import type { NavSection } from "@/hooks/useLauncherCore";
import { isTauriRuntime, launcherApi } from "@/services/tauri";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

interface DownloadsPageProps {
  onNavigate: (section: NavSection) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function DownloadsPage({ onNavigate }: DownloadsPageProps) {
  const [snapshot, setSnapshot] = useState<DownloadProgressSnapshot | null>(
    null,
  );
  const [loading, setLoading] = useState(false);

  const fetchSnapshot = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setLoading(true);
    try {
      const data = await launcherApi.getDownloadStatus();
      setSnapshot(data);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void fetchSnapshot();
    if (!isTauriRuntime()) return;

    let unlisten: (() => void) | undefined;
    void listen<DownloadProgressSnapshot>("download://progress", (event) => {
      setSnapshot(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
    };
  }, [fetchSnapshot]);

  const handleCancel = async (taskId: string) => {
    if (!isTauriRuntime()) return;
    await launcherApi.cancelDownload(taskId);
    await fetchSnapshot();
  };

  return (
    <div className="noise-enter space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-zinc-100">
            Descargas
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Estado de descargas activas, velocidad y progreso.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void fetchSnapshot()}
            disabled={loading || !isTauriRuntime()}
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Refresh
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={() => onNavigate("settings")}
          >
            Concurrency Settings
          </Button>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-4">
        <Card>
          <CardHeader className="pb-1">
            <CardDescription>Active Transfers</CardDescription>
            <CardTitle className="text-xl font-mono">
              {snapshot?.activeCount ?? 0}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="pb-1">
            <CardDescription>Speed</CardDescription>
            <CardTitle className="text-xl font-mono">
              {formatBytes(snapshot?.aggregateSpeedBytesPerSec ?? 0)}/s
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="pb-1">
            <CardDescription>Downloaded</CardDescription>
            <CardTitle className="text-xl font-mono">
              {formatBytes(snapshot?.totalBytesDownloaded ?? 0)}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="pb-1">
            <CardDescription>Remaining</CardDescription>
            <CardTitle className="text-xl font-mono">
              {snapshot?.totalBytesRemaining != null
                ? formatBytes(snapshot.totalBytesRemaining)
                : "—"}
            </CardTitle>
          </CardHeader>
        </Card>
      </div>

      {!snapshot || snapshot.tasks.length === 0 ? (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Download className="h-5 w-5 text-emerald-400" />
              No Active Downloads
            </CardTitle>
            <CardDescription>
              Download tasks will appear here with real-time speed, byte
              progress, and SHA-256 verification status.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onNavigate("versions")}
            >
              Browse Versions
            </Button>
          </CardContent>
        </Card>
      ) : (
        <div className="space-y-3">
          {snapshot.tasks.map((task) => {
            const pct =
              task.totalBytes && task.totalBytes > 0
                ? Math.min(
                    100,
                    Math.round((task.downloadedBytes / task.totalBytes) * 100),
                  )
                : 0;

            return (
              <Card key={task.id}>
                <CardContent className="p-4 space-y-2.5">
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div className="text-sm font-medium text-zinc-100 truncate">
                        {task.label}
                      </div>
                      <div className="text-xs text-zinc-500 font-mono truncate">
                        {formatBytes(task.downloadedBytes)}
                        {task.totalBytes
                          ? ` / ${formatBytes(task.totalBytes)} (${pct}%)`
                          : ""}
                        {task.speedBytesPerSec > 0
                          ? ` • ${formatBytes(task.speedBytesPerSec)}/s`
                          : ""}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <Badge
                        variant={
                          task.state === "completed"
                            ? "success"
                            : task.state === "failed"
                              ? "danger"
                              : task.state === "cancelled"
                                ? "warning"
                                : "info"
                        }
                      >
                        {task.state}
                      </Badge>
                      {(task.state === "queued" ||
                        task.state === "downloading") && (
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`Cancel ${task.label}`}
                          onClick={() => void handleCancel(task.id)}
                        >
                          <XCircle className="h-4 w-4 text-zinc-400 hover:text-red-400" />
                        </Button>
                      )}
                    </div>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                    <div
                      className="h-full w-full origin-left bg-emerald-500 transition-transform duration-150 ease-[var(--ease-out)]"
                      style={{ transform: `scaleX(${pct / 100})` }}
                    />
                  </div>
                  {task.error && (
                    <div className="text-xs text-red-400">{task.error}</div>
                  )}
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
