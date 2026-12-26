import test from "node:test";
import assert from "node:assert/strict";
import "reflect-metadata";
import { validate } from "class-validator";
import { plainToInstance } from "class-transformer";
import { AddVersionFileDto, CreateModpackDto } from "../dist/admin/admin.dto.js";
import { AdminKeyGuard } from "../dist/auth/admin-key.guard.js";

test("AddVersionFileDto rejects path traversal and invalid SHA-256", async () => {
  const badPath = plainToInstance(AddVersionFileDto, {
    path: "../mods/evil.jar",
    sha256: "a".repeat(64),
    sizeBytes: 1024,
    storageKey: "mods/evil.jar",
    downloadUrl: "https://cdn.example.com/evil.jar",
    required: true,
  });
  const pathErrors = await validate(badPath);
  assert.ok(pathErrors.length > 0, "Expected path traversal to fail validation");

  const badHash = plainToInstance(AddVersionFileDto, {
    path: "mods/valid.jar",
    sha256: "not-a-sha256",
    sizeBytes: 1024,
    storageKey: "mods/valid.jar",
    downloadUrl: "https://cdn.example.com/valid.jar",
    required: true,
  });
  const hashErrors = await validate(badHash);
  assert.ok(hashErrors.length > 0, "Expected invalid sha256 to fail validation");
});

test("AddVersionFileDto accepts valid modpack file entry", async () => {
  const valid = plainToInstance(AddVersionFileDto, {
    path: "mods/jei-1.20.1.jar",
    sha256: "a".repeat(64),
    sizeBytes: 2048,
    storageKey: "survival-series/1.0.0/mods/jei-1.20.1.jar",
    downloadUrl: "https://cdn.example.com/jei-1.20.1.jar",
    required: true,
  });
  const errors = await validate(valid);
  assert.equal(errors.length, 0);
});

test("CreateModpackDto enforces safe slug format", async () => {
  const bad = plainToInstance(CreateModpackDto, {
    slug: "Invalid Slug!",
    name: "Test",
    description: "Desc",
  });
  assert.ok((await validate(bad)).length > 0);
});

test("AdminKeyGuard rejects missing or wrong x-admin-key", () => {
  process.env.ADMIN_API_KEY = "super-secret-test-key";
  const guard = new AdminKeyGuard();

  const makeCtx = (headerVal?: string) =>
    ({
      switchToHttp: () => ({
        getRequest: () => ({
          header: (name: string) =>
            name.toLowerCase() === "x-admin-key" ? headerVal : undefined,
        }),
      }),
    }) as never;

  assert.throws(() => guard.canActivate(makeCtx(undefined)));
  assert.throws(() => guard.canActivate(makeCtx("wrong-key")));
  assert.equal(guard.canActivate(makeCtx("super-secret-test-key")), true);
});
