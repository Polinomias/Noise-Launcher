import { useCallback, useEffect, useState } from "react";
import { Plus, ShieldCheck, Trash2 } from "lucide-react";
import type { WhitelistEntry } from "@noise/shared-types";
import {
  extractErrorMessage,
  isTauriRuntime,
  launcherApi,
} from "@/services/tauri";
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

export function WhitelistPage() {
  const desktop = isTauriRuntime();
  const [entries, setEntries] = useState<WhitelistEntry[]>([]);
  const [nick, setNick] = useState("");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadWhitelist = useCallback(async () => {
    if (!desktop) return;
    try {
      const list = await launcherApi.listWhitelist();
      setEntries(list);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to load whitelist."));
    }
  }, [desktop]);

  useEffect(() => {
    void loadWhitelist();
  }, [loadWhitelist]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!desktop || !nick.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.addWhitelistUser(
        nick.trim(),
        notes.trim() ? notes.trim() : null,
      );
      setNick("");
      setNotes("");
      await loadWhitelist();
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to add user to whitelist."));
    } finally {
      setBusy(false);
    }
  };

  const handleRemove = async (id: string) => {
    if (!desktop) return;
    setBusy(true);
    setError(null);
    try {
      await launcherApi.removeWhitelistUser(id);
      await loadWhitelist();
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
            Whitelist
          </h1>
          <p className="text-sm text-zinc-400 mt-1">
            Manage players invited to Noise Launcher (Premium &amp; Offline).
          </p>
        </div>
        <Badge variant="success">Admin: xPolinomias</Badge>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
            Invite Player by Username
          </CardTitle>
          <CardDescription>
            Any player not listed here will see: &quot;Tu no has sido invitado a
            ninguna serie de Noise&quot;.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={handleAdd} className="flex flex-wrap gap-2">
            <Input
              type="text"
              placeholder="Minecraft Nickname (e.g. Notch)"
              value={nick}
              onChange={(e) => setNick(e.target.value)}
              disabled={busy}
              className="flex-1 min-w-48"
            />
            <Input
              type="text"
              placeholder="Nota / mensaje al iniciar sesión (opcional)"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              disabled={busy}
              className="flex-1 min-w-48"
            />
            <Button type="submit" disabled={busy || !nick.trim()}>
              <Plus className="h-4 w-4" />
              Add to Whitelist
            </Button>
          </form>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">
            Allowed Players ({entries.length + 1})
          </CardTitle>
          <CardDescription>
            xPolinomias is always allowed as launcher owner.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2">
          <div className="flex items-center justify-between rounded-lg border border-emerald-500/25 bg-emerald-500/5 px-3 py-2 text-sm">
            <div>
              <span className="font-medium text-emerald-300">xPolinomias</span>
              <span className="ml-2 text-xs text-zinc-400">Owner / Admin</span>
            </div>
            <Badge variant="success">Always Allowed</Badge>
          </div>

          {entries.map((entry) => (
            <div
              key={entry.id}
              className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-sm"
            >
              <div>
                <span className="font-medium text-zinc-200">
                  {entry.username}
                </span>
                {entry.notes && (
                  <span className="ml-2 text-xs text-zinc-400">
                    • {entry.notes}
                  </span>
                )}
              </div>
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Remove ${entry.username}`}
                onClick={() => void handleRemove(entry.id)}
                disabled={busy}
              >
                <Trash2 className="h-4 w-4 text-zinc-400 hover:text-red-400" />
              </Button>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}
