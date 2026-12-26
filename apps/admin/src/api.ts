export interface AdminOverview {
  modpacks: Array<{
    id: string;
    slug: string;
    name: string;
    description: string;
  }>;
  versions: Array<{
    id: string;
    version: string;
    minecraftVersion: string;
    loaderType: string;
    loaderVersion: string;
    status: string;
    modpack: { name: string; slug: string };
    _count: { files: number };
  }>;
  news: Array<{
    id: string;
    title: string;
    pinned: boolean;
    publishedAt: string | null;
  }>;
  users: Array<{
    id: string;
    username: string;
    accountKind: string;
    role: string | null;
    active: boolean;
    createdAt: string;
  }>;
  releases: Array<{
    id: string;
    version: string;
    channel: string;
    mandatory: boolean;
    publishedAt: string;
  }>;
}

export class AdminApiClient {
  constructor(
    private readonly baseUrl: string,
    private readonly adminKey: string,
  ) {}

  private async request<T>(path: string, init?: RequestInit): Promise<T> {
    const res = await fetch(`${this.baseUrl}${path}`, {
      ...init,
      headers: {
        "Content-Type": "application/json",
        "x-admin-key": this.adminKey,
        ...(init?.headers ?? {}),
      },
    });
    if (!res.ok) {
      const text = await res.text();
      throw new Error(`API ${res.status}: ${text}`);
    }
    return (await res.json()) as T;
  }

  getOverview(): Promise<AdminOverview> {
    return this.request<AdminOverview>("/admin/overview");
  }

  createModpack(body: {
    slug: string;
    name: string;
    description: string;
  }): Promise<unknown> {
    return this.request("/admin/modpacks", {
      method: "POST",
      body: JSON.stringify(body),
    });
  }

  publishVersion(id: string): Promise<unknown> {
    return this.request(`/admin/versions/${id}/publish`, { method: "POST" });
  }

  unpublishVersion(id: string): Promise<unknown> {
    return this.request(`/admin/versions/${id}/unpublish`, { method: "POST" });
  }

  createNews(body: {
    title: string;
    body: string;
    pinned: boolean;
    publishNow: boolean;
  }): Promise<unknown> {
    return this.request("/admin/news", {
      method: "POST",
      body: JSON.stringify(body),
    });
  }
}
