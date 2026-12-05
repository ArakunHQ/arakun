// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0 (see cloud/LICENSE)
/**
 * The canvas backend's Worker: authenticates, checks the account is let in and the caller's role on
 * the canvas, then hands the request to D1 (lists, permissions), the canvas's Durable Object
 * (contents, ops, sockets) or R2 (assets). Responses are compact JSON.
 *
 *   GET  /canvases                      canvases the caller can open
 *   POST /canvases                      create one {name, id?}
 *   GET  /canvases/:id                  pages, frame index, components, tokens, … and seq
 *   DELETE /canvases/:id                owner only: snapshot to R2, then delete everything else
 *   GET  /canvases/:id/frames?ids=a,b   several frames' sources at once (lazy loading)
 *   GET  /canvases/:id/components/:c    a component with its source, description and usage
 *   POST /canvases/:id/ops              apply a batch of ops atomically {client?, base?, ops}
 *   GET  /canvases/:id/ops?since=N      the ops after N (or {reset:true})
 *   GET  /canvases/:id/ws               WebSocket (protocol.ts)
 *   POST /canvases/:id/versions         snapshot to R2 {label?}
 *   GET  /canvases/:id/access           owner only: who has a role {access:[{account, role, createdAt}]}
 *   PUT  /canvases/:id/access           owner only: give an account a role {account, role}
 *   DELETE /canvases/:id/access/:acct   owner only: take an account's role away
 *   GET  /frames/:id[?canvas=C][&raw=1] a frame with its source (raw=1: just the source)
 *   POST /assets[?name=N]               upload the body (Content-Type required)
 *   GET  /assets/:hash[.ext]            an asset (no session needed; see assets.ts)
 *   DELETE /assets/:hash                its uploader only, and only when no canvas uses it (the 409
 *                                       names only the canvases the caller has a role on)
 *   POST /import                        load a canvas bundle (bundle.ts)
 */
import { and, desc, eq } from "drizzle-orm";
import { z } from "zod";
import { openReplicas } from "../../src/d1_replicas";
import { transferFetch } from "../../src/transfer";
import { MAX_ASSET_BYTES, r2Key, serveAsset, storeAsset } from "./assets";
import { type Account, bearer, CANVAS_FLAG, verifierFor, verifyCached } from "./auth";
import { type ImportCounts, importRequest, MAX_IMPORT_BYTES } from "./bundle";
import type { Snapshot } from "./canvas-do";
import { createDb, type Db, schema } from "./db/client";
import { newId } from "./model";
import { submitSchema } from "./ops";
import type { SubmitResult } from "./protocol";

export { CanvasDO } from "./canvas-do";

type Role = (typeof schema.ROLES)[number];

const JSON_TYPE = { "content-type": "application/json; charset=utf-8" };

export function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), { status, headers: JSON_TYPE });
}

export function fail(
  status: number,
  code: string,
  message: string,
  extra: Record<string, unknown> = {},
) {
  return json({ error: { code, message, ...extra } }, status);
}

class HttpError extends Error {
  constructor(readonly response: Response) {
    super("http error");
  }
}

async function body<T>(
  request: Request,
  parse: (
    v: unknown,
  ) =>
    | { success: true; data: T }
    | { success: false; error: { issues: { path: PropertyKey[]; message: string }[] } },
): Promise<T> {
  let raw: unknown;
  try {
    raw = await request.json();
  } catch {
    throw new HttpError(fail(400, "invalid", "the body is not JSON"));
  }
  const r = parse(raw);
  if (!r.success) {
    const i = r.error.issues[0];
    throw new HttpError(
      fail(400, "invalid", `${i?.path.join(".") || "body"}: ${i?.message ?? "invalid"}`),
    );
  }
  return r.data;
}

async function limit(limiter: RateLimit | undefined, key: string) {
  if (!limiter) return;
  const { success } = await limiter.limit({ key });
  if (!success) throw new HttpError(fail(429, "rate_limited", "too many requests; wait a minute"));
}

async function authenticate(request: Request, env: Env, db: Db): Promise<Account> {
  const token = bearer(request);
  if (!token)
    throw new HttpError(fail(401, "unauthorized", "send your Arakun session as a Bearer token"));
  let account: Account | null;
  try {
    account = await verifyCached(verifierFor(env), token);
  } catch (e) {
    console.error("verifying the session failed", e);
    throw new HttpError(fail(503, "unavailable", "could not check the session; try again"));
  }
  if (!account) throw new HttpError(fail(401, "unauthorized", "the session is not valid"));
  if (account.blocked) throw new HttpError(fail(403, "blocked", "this account is blocked"));
  // Who may come in is configuration, not code: the `canvas` flag an operator grants on the
  // account Worker, or a row in this backend's allowlist table.
  if (account.flags?.includes(CANVAS_FLAG)) return account;
  const allowed = await db
    .select({ id: schema.allowlist.accountId })
    .from(schema.allowlist)
    .where(eq(schema.allowlist.accountId, account.id))
    .get();
  if (!allowed) throw new HttpError(fail(403, "forbidden", "this account is not on the allowlist"));
  return account;
}

async function roleOn(db: Db, canvasId: string, account: string): Promise<Role | null> {
  const r = await db
    .select({ role: schema.permissions.role })
    .from(schema.permissions)
    .where(
      and(eq(schema.permissions.canvasId, canvasId), eq(schema.permissions.accountId, account)),
    )
    .get();
  // The column takes any text; a role this code does not know gives no access at all.
  return (schema.ROLES as readonly string[]).includes(r?.role ?? "") ? (r?.role as Role) : null;
}

/** The caller's role, or a 404 that does not say whether the canvas exists. */
async function need(db: Db, canvasId: string, account: string, write: boolean): Promise<Role> {
  const role = await roleOn(db, canvasId, account);
  if (!role) throw new HttpError(fail(404, "not_found", `canvas ${canvasId} not found`));
  if (write && role === "viewer")
    throw new HttpError(fail(403, "forbidden", "read-only on this canvas"));
  return role;
}

async function workspaceOf(db: Db, owner: string): Promise<string> {
  const w = await db
    .select({ id: schema.workspaces.id })
    .from(schema.workspaces)
    .where(eq(schema.workspaces.ownerId, owner))
    .get();
  if (w) return w.id;
  const id = newId();
  const now = Date.now();
  await db
    .insert(schema.workspaces)
    .values({ id, name: "Personal", ownerId: owner, createdAt: now, updatedAt: now });
  return id;
}

async function createCanvas(
  db: Db,
  id: string,
  name: string,
  owner: string,
  source: string | null,
) {
  const now = Date.now();
  const workspaceId = await workspaceOf(db, owner);
  await db.batch([
    db
      .insert(schema.canvases)
      .values({ id, workspaceId, name, ownerId: owner, source, createdAt: now, updatedAt: now }),
    db
      .insert(schema.permissions)
      .values({ canvasId: id, accountId: owner, role: "owner", createdAt: now }),
  ]);
}

const canvasStub = (env: Env, id: string) => env.CANVAS.getByName(id);

const ID = "([A-Za-z0-9_-]{1,64})";
const routes: [string, RegExp, (c: Ctx, m: string[]) => Promise<Response>][] = [
  ["GET", /^\/canvases$/, listCanvases],
  ["POST", /^\/canvases$/, postCanvas],
  ["GET", new RegExp(`^/canvases/${ID}$`), getCanvas],
  ["DELETE", new RegExp(`^/canvases/${ID}$`), deleteCanvas],
  ["GET", new RegExp(`^/canvases/${ID}/frames$`), getFrames],
  ["GET", new RegExp(`^/canvases/${ID}/components/([^/]{1,600})$`), getComponent],
  ["POST", new RegExp(`^/canvases/${ID}/ops$`), postOps],
  ["GET", new RegExp(`^/canvases/${ID}/ops$`), getOps],
  ["GET", new RegExp(`^/canvases/${ID}/ws$`), socket],
  ["POST", new RegExp(`^/canvases/${ID}/versions$`), postVersion],
  ["GET", new RegExp(`^/canvases/${ID}/access$`), listAccess],
  ["PUT", new RegExp(`^/canvases/${ID}/access$`), putAccess],
  ["DELETE", new RegExp(`^/canvases/${ID}/access/([0-9]{1,20})$`), deleteAccess],
  ["GET", new RegExp(`^/frames/${ID}$`), getFrame],
  ["POST", /^\/assets$/, postAsset],
  ["DELETE", /^\/assets\/([0-9a-f]{64})(?:\.[a-z0-9]{1,8})?$/, deleteAsset],
  ["POST", /^\/import$/, postImport],
];

interface Ctx {
  request: Request;
  url: URL;
  env: Env;
  db: Db;
  account: Account;
}

async function listCanvases({ db, account }: Ctx) {
  const c = schema.canvases;
  const rows = await db
    .select({
      id: c.id,
      name: c.name,
      frames: c.frameCount,
      pages: c.pageCount,
      bytes: c.bytes,
      seq: c.seq,
      updatedAt: c.updatedAt,
      role: schema.permissions.role,
    })
    .from(c)
    .innerJoin(schema.permissions, eq(schema.permissions.canvasId, c.id))
    .where(eq(schema.permissions.accountId, account.id))
    .orderBy(desc(c.updatedAt));
  return json({ canvases: rows });
}

async function postCanvas({ request, env, db, account }: Ctx) {
  const input = await body(request, (v) =>
    z
      .object({
        name: z.string().min(1).max(200),
        id: z
          .string()
          .regex(/^[A-Za-z0-9_-]{1,64}$/)
          .optional(),
      })
      .safeParse(v),
  );
  const id = input.id ?? newId();
  if (
    await db
      .select({ id: schema.canvases.id })
      .from(schema.canvases)
      .where(eq(schema.canvases.id, id))
      .get()
  )
    return fail(409, "exists", `canvas ${id} already exists`);
  await createCanvas(db, id, input.name, account.id, null);
  const state = await canvasStub(env, id).init({ id, name: input.name, owner: account.id });
  return json(state, 201);
}

async function getCanvas({ env, db, account }: Ctx, [, id]: string[]) {
  await need(db, id as string, account.id, false);
  return json(await canvasStub(env, id as string).state());
}

async function postOps({ request, env, db, account }: Ctx, [, id]: string[]) {
  await need(db, id as string, account.id, true);
  await limit(env.OPS_LIMITER, `ops:${account.id}`);
  const input = await body(request, (v) => submitSchema.safeParse(v));
  const r: SubmitResult = await canvasStub(env, id as string).submit({
    client: input.client ?? null,
    ...(input.base !== undefined ? { base: input.base } : {}),
    ops: input.ops,
    account: account.id,
  });
  if (r.ok) return json({ seq: r.seq, results: r.results });
  const status = { conflict: 409, not_found: 404, gone: 410 }[r.error.code as string] ?? 422;
  return json({ error: r.error }, status);
}

async function getOps({ url, env, db, account }: Ctx, [, id]: string[]) {
  await need(db, id as string, account.id, false);
  const since = Number(url.searchParams.get("since") ?? "0");
  if (!Number.isInteger(since) || since < 0) return fail(400, "invalid", "since must be a seq");
  return json(await canvasStub(env, id as string).since(since));
}

async function socket({ request, env, db, account }: Ctx, [, id]: string[]) {
  if (request.headers.get("Upgrade") !== "websocket")
    return fail(426, "invalid", "expected a WebSocket upgrade");
  const role = await need(db, id as string, account.id, false);
  const headers = new Headers(request.headers);
  headers.delete("authorization");
  headers.set("x-canvas-account", account.id);
  headers.set("x-canvas-role", role);
  return canvasStub(env, id as string).fetch(new Request(request.url, { headers }));
}

/** Records a snapshot the canvas's DO wrote to R2 in D1. */
async function recordVersion(
  db: Db,
  id: string,
  s: Snapshot,
  label: string | null,
  account: string,
) {
  await db.insert(schema.versions).values({
    id: s.id,
    canvasId: id,
    seq: s.seq,
    label,
    r2Key: s.key,
    bytes: s.bytes,
    createdAt: Date.now(),
    createdBy: account,
  });
}

const versionRequest = z.object({ label: z.string().max(200).nullish() });

async function postVersion({ request, env, db, account }: Ctx, [, id]: string[]) {
  await need(db, id as string, account.id, true);
  // No body at all is an unlabelled snapshot; a body must be valid.
  const text = await request.text();
  const input = text.trim()
    ? await body(new Request(request.url, { method: "POST", body: text }), (v) =>
        versionRequest.safeParse(v),
      )
    : {};
  const label = input.label ?? null;
  const s = await canvasStub(env, id as string).snapshot();
  await recordVersion(db, id as string, s, label, account.id);
  return json({ id: s.id, seq: s.seq, bytes: s.bytes }, 201);
}

/**
 * Deletes a canvas for good (owner only). A last snapshot goes to R2 first and stays there,
 * with its row in `versions`, so a mistake can still be undone by hand; everything else (the
 * DO's storage, the D1 index rows, the permissions) is removed at once.
 */
async function deleteCanvas({ env, db, account }: Ctx, [, id]: string[]) {
  const canvasId = id as string;
  if ((await need(db, canvasId, account.id, true)) !== "owner")
    return fail(403, "forbidden", "only the owner can delete a canvas");
  const stub = canvasStub(env, canvasId);
  // Frozen from the snapshot on, so no edit lands after it only to be wiped.
  const kept = await stub.snapshot({ freeze: true });
  try {
    await recordVersion(db, canvasId, kept, "deleted", account.id);
  } catch (e) {
    await stub.thaw();
    throw e;
  }
  await stub.destroy();
  const t = schema;
  await db.batch([
    db.delete(t.pages).where(eq(t.pages.canvasId, canvasId)),
    db.delete(t.frames).where(eq(t.frames.canvasId, canvasId)),
    db.delete(t.components).where(eq(t.components.canvasId, canvasId)),
    db.delete(t.componentInstances).where(eq(t.componentInstances.canvasId, canvasId)),
    db.delete(t.tokens).where(eq(t.tokens.canvasId, canvasId)),
    db.delete(t.tokenThemes).where(eq(t.tokenThemes.canvasId, canvasId)),
    db.delete(t.guidelines).where(eq(t.guidelines.canvasId, canvasId)),
    db.delete(t.decisions).where(eq(t.decisions.canvasId, canvasId)),
    db.delete(t.permissions).where(eq(t.permissions.canvasId, canvasId)),
    db.delete(t.canvases).where(eq(t.canvases.id, canvasId)),
  ]);
  return json({ deleted: canvasId, snapshot: { id: kept.id, seq: kept.seq, key: kept.key } });
}

/** Sharing is the owner's alone; anyone else with a role may not even see who else has one. */
async function needOwner(db: Db, canvasId: string, account: string) {
  if ((await need(db, canvasId, account, false)) !== "owner")
    throw new HttpError(fail(403, "forbidden", "only the owner can share a canvas"));
}

async function listAccess({ db, account }: Ctx, [, id]: string[]) {
  const canvasId = id as string;
  await needOwner(db, canvasId, account.id);
  const rows = await db
    .select({
      account: schema.permissions.accountId,
      role: schema.permissions.role,
      createdAt: schema.permissions.createdAt,
    })
    .from(schema.permissions)
    .where(eq(schema.permissions.canvasId, canvasId))
    .orderBy(schema.permissions.createdAt, schema.permissions.accountId);
  return json({ access: rows });
}

const accessRequest = z.object({
  // The GitHub id, as the account Worker's /me answers it; a number or a numeric string.
  account: z.union([z.number().int().positive(), z.string().regex(/^[0-9]{1,20}$/)]),
  role: z.enum(["editor", "viewer"]),
});

/**
 * Gives an account editor or viewer on a canvas, or changes the role it has. Owners are not made
 * or demoted here: the owner is whoever created the canvas.
 */
async function putAccess({ request, db, account }: Ctx, [, id]: string[]) {
  const canvasId = id as string;
  await needOwner(db, canvasId, account.id);
  const input = await body(request, (v) => accessRequest.safeParse(v));
  const target = String(input.account);
  const current = await roleOn(db, canvasId, target);
  if (current === "owner")
    return fail(
      409,
      "invalid_role",
      "that account owns the canvas; its role cannot be changed here",
    );
  // The account must be able to come in at all, or the role would be a dead letter. The `canvas`
  // flag lives on the account Worker and cannot be read from here: only the allowlist is checked.
  const allowed = await db
    .select({ id: schema.allowlist.accountId })
    .from(schema.allowlist)
    .where(eq(schema.allowlist.accountId, target))
    .get();
  if (!allowed && !current)
    return fail(
      409,
      "not_allowed",
      `account ${target} is not on the canvas allowlist; ask an operator to let it in (allowlist row or the canvas flag), then share again`,
    );
  const now = Date.now();
  await db
    .insert(schema.permissions)
    .values({ canvasId, accountId: target, role: input.role, createdAt: now })
    .onConflictDoUpdate({
      target: [schema.permissions.canvasId, schema.permissions.accountId],
      set: { role: input.role },
    });
  return json({ account: target, role: input.role, previous: current }, current ? 200 : 201);
}

async function deleteAccess({ db, account }: Ctx, [, id, target]: string[]) {
  const canvasId = id as string;
  const who = target as string;
  await needOwner(db, canvasId, account.id);
  const role = await roleOn(db, canvasId, who);
  if (!role) return fail(404, "not_found", `account ${who} has no role on canvas ${canvasId}`);
  if (role === "owner") {
    const owners = await db
      .select({ id: schema.permissions.accountId })
      .from(schema.permissions)
      .where(and(eq(schema.permissions.canvasId, canvasId), eq(schema.permissions.role, "owner")));
    if (owners.length <= 1)
      return fail(409, "last_owner", "a canvas needs an owner: this is the last one");
  }
  await db
    .delete(schema.permissions)
    .where(and(eq(schema.permissions.canvasId, canvasId), eq(schema.permissions.accountId, who)));
  return json({ removed: who, role });
}

const MAX_FRAMES_PER_READ = 100;

async function getFrames({ url, env, db, account }: Ctx, [, id]: string[]) {
  await need(db, id as string, account.id, false);
  const ids = (url.searchParams.get("ids") ?? "").split(",").filter((s) => s.length > 0);
  if (ids.length === 0) return fail(400, "invalid", "ids: list the frames, comma-separated");
  if (ids.length > MAX_FRAMES_PER_READ)
    return fail(400, "invalid", `ids: at most ${MAX_FRAMES_PER_READ} frames per request`);
  return json({ frames: await canvasStub(env, id as string).frameSources(ids) });
}

async function getComponent({ env, db, account }: Ctx, [, id, name]: string[]) {
  await need(db, id as string, account.id, false);
  let which: string;
  try {
    which = decodeURIComponent(name as string);
  } catch {
    return fail(400, "invalid", "the component name is not valid URL encoding");
  }
  const c = await canvasStub(env, id as string).component(which);
  if (!c) return fail(404, "not_found", `component ${which} not found`);
  return json(c);
}

async function getFrame({ url, env, db, account }: Ctx, [, fid]: string[]) {
  let canvasId = url.searchParams.get("canvas");
  if (!canvasId) {
    // The index can lag a new frame by a second; `?canvas=` skips the lookup. Frame ids are
    // unique only within a canvas, so two canvases with this id need `?canvas=` to choose.
    const rows = await db
      .select({ canvasId: schema.frames.canvasId })
      .from(schema.frames)
      .innerJoin(schema.permissions, eq(schema.permissions.canvasId, schema.frames.canvasId))
      .where(and(eq(schema.frames.id, fid as string), eq(schema.permissions.accountId, account.id)))
      .limit(2);
    if (rows.length > 1)
      return fail(409, "ambiguous", `frame ${fid} is in more than one canvas; add ?canvas=`, {
        canvases: rows.map((r) => r.canvasId),
      });
    canvasId = rows[0]?.canvasId ?? null;
    if (!canvasId) return fail(404, "not_found", `frame ${fid} not found`);
  }
  await need(db, canvasId, account.id, false);
  const f = await canvasStub(env, canvasId).frame(fid as string);
  if (!f) return fail(404, "not_found", `frame ${fid} not found`);
  if (url.searchParams.has("raw"))
    return new Response(f.source, {
      headers: {
        "content-type":
          f.kind === "html" ? "text/html; charset=utf-8" : "text/plain; charset=utf-8",
        "x-canvas-rev": String(f.rev),
      },
    });
  const { revClient: _, ...frame } = f;
  return json({ canvas: canvasId, ...frame });
}

async function postAsset({ request, url, env, account }: Ctx) {
  await limit(env.ASSET_LIMITER, `assets:${account.id}`);
  const type = request.headers.get("content-type");
  if (!type) return fail(400, "invalid", "send the file's Content-Type");
  const declared = Number(request.headers.get("content-length") ?? "0");
  if (declared > MAX_ASSET_BYTES)
    return fail(413, "too_large", `assets are limited to ${MAX_ASSET_BYTES} bytes`);
  const data = await request.arrayBuffer();
  if (data.byteLength === 0) return fail(400, "invalid", "the body is empty");
  if (data.byteLength > MAX_ASSET_BYTES)
    return fail(413, "too_large", `assets are limited to ${MAX_ASSET_BYTES} bytes`);
  const a = await storeAsset(env, data, type, url.searchParams.get("name"), account.id);
  return json({ ...a, url: new URL(a.path, url).toString() }, a.deduped ? 200 : 201);
}

/**
 * Deletes an asset: only the account that uploaded it, and only while no canvas mentions its
 * hash (in a frame, a component, a token or the web fonts). Snapshots in versions/ are not
 * searched; restoring one that used a deleted asset shows it missing.
 */
async function deleteAsset({ env, db, account }: Ctx, [, hash]: string[]) {
  const h = hash as string;
  const row = await db.select().from(schema.assets).where(eq(schema.assets.hash, h)).get();
  if (!row) return fail(404, "not_found", `asset ${h} not found`);
  if (row.createdBy !== account.id)
    return fail(403, "forbidden", "only the account that uploaded an asset can delete it");
  const all = await db
    .select({ id: schema.canvases.id, name: schema.canvases.name })
    .from(schema.canvases);
  const counts = await Promise.all(all.map((c) => canvasStub(env, c.id).references(h)));
  const using = all
    .map((c, i) => ({ ...c, references: counts[i] ?? 0 }))
    .filter((c) => c.references > 0);
  if (using.length) {
    // Name only the canvases the caller has a role on; the rest are a count, so a canvas
    // someone else keeps private does not show up by id or name.
    const mine = new Set(
      (
        await db
          .select({ id: schema.permissions.canvasId })
          .from(schema.permissions)
          .where(eq(schema.permissions.accountId, account.id))
      ).map((r) => r.id),
    );
    const visible = using.filter((c) => mine.has(c.id));
    const others = using.length - visible.length;
    return fail(409, "in_use", `asset ${h} is still used by ${using.length} canvas(es)`, {
      canvases: visible,
      ...(others > 0 ? { others } : {}),
    });
  }
  await env.ASSETS.delete(r2Key(h));
  await db.delete(schema.assets).where(eq(schema.assets.hash, h));
  return json({ deleted: h });
}

async function postImport({ request, env, db, account }: Ctx) {
  await limit(env.OPS_LIMITER, `ops:${account.id}`);
  const declared = Number(request.headers.get("content-length") ?? "0");
  if (declared > MAX_IMPORT_BYTES)
    return fail(413, "too_large", `an import part is limited to ${MAX_IMPORT_BYTES} bytes`);
  const input = await body(request, (v) => importRequest.safeParse(v));
  const { bundle } = input;

  if (input.append) {
    await need(db, input.append, account.id, true);
    return imported(
      await canvasStub(env, input.append).importBundle(
        { frames: bundle.frames, instances: bundle.instances },
        "append",
        account.id,
      ),
      200,
    );
  }

  if (!bundle.name) return fail(400, "invalid", "bundle.name is required");
  const id = bundle.id ?? newId();
  const exists = await db
    .select({ id: schema.canvases.id })
    .from(schema.canvases)
    .where(eq(schema.canvases.id, id))
    .get();
  if (exists) {
    if (!input.replace)
      return fail(409, "exists", `canvas ${id} already exists; send replace:true to overwrite it`);
    if ((await roleOn(db, id, account.id)) !== "owner")
      return fail(403, "forbidden", "only the owner can replace a canvas");
  } else {
    await createCanvas(db, id, bundle.name, account.id, bundle.source ?? null);
  }
  // The DO's flush removes the index rows the new bundle drops, and only once it loaded: a
  // bundle it refuses leaves a canvas and its index as they were, and no new canvas behind.
  const dropNew = async () => {
    if (!exists)
      await db.batch([
        db.delete(schema.permissions).where(eq(schema.permissions.canvasId, id)),
        db.delete(schema.canvases).where(eq(schema.canvases.id, id)),
      ]);
  };
  let r: ImportCounts | { error: string };
  try {
    r = await canvasStub(env, id).importBundle({ ...bundle, id }, "replace", account.id);
  } catch (e) {
    await dropNew();
    throw e;
  }
  if ("error" in r) {
    await dropNew();
    return imported(r, 422);
  }
  if (exists)
    await db
      .update(schema.canvases)
      .set({ name: bundle.name, source: bundle.source ?? null, updatedAt: Date.now() })
      .where(eq(schema.canvases.id, id));
  return imported(r, exists ? 200 : 201);
}

function imported(r: ImportCounts | { error: string }, status: number) {
  return "error" in r ? fail(422, "invalid", r.error) : json(r, status);
}

/** Every canvas's ID, the name of its Durable Object. */
async function canvasIds(env: Env): Promise<string[]> {
  return (await env.DB.prepare("SELECT id FROM canvases ORDER BY id").raw<[string]>()).map(
    (r) => r[0],
  );
}

/**
 * The host's name before arakun.ai, and the host that took over. Apps from before the move
 * still call the API, the assets and the socket there, so those keep answering; a page or
 * a shared link (a GET no route takes) answers 301 to the same path on the new host
 * (docs/adr/0008).
 */
const OLD_HOST = "canvas.arakun.dev";
const NEW_ORIGIN = "https://canvas.arakun.ai";

function toNewHost(request: Request, url: URL): Response | null {
  if (url.hostname !== OLD_HOST || (request.method !== "GET" && request.method !== "HEAD"))
    return null;
  return Response.redirect(`${NEW_ORIGIN}${url.pathname}${url.search}`, 301);
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    const url = new URL(request.url);
    const { pathname } = url;
    // Copies to another Cloudflare account; 404 unless TRANSFER_SECRET is set.
    const transfer = await transferFetch(request, url, {
      secret: env.TRANSFER_SECRET,
      objects: { CANVAS: { ns: env.CANVAS, names: () => canvasIds(env) } },
      buckets: { ASSETS: env.ASSETS },
    });
    if (transfer) return transfer;
    try {
      const asset =
        request.method === "GET" && /^\/assets\/([0-9a-f]{64})(?:\.[a-z0-9]{1,8})?$/.exec(pathname);
      if (asset) return await serveAsset(env, asset[1] as string, request);

      const route = routes.find(([method, re]) => method === request.method && re.test(pathname));
      if (!route) return toNewHost(request, url) ?? fail(404, "not_found", "no such route");
      // Every query of the request goes through one D1 session, on the nearest
      // read replica (../../src/d1_replicas.ts).
      const replicas = await openReplicas(request, env.DB, bearer(request), "canvas");
      const local = { ...env, DB: replicas.db };
      const db = createDb(replicas.db);
      const account = await authenticate(request, local, db);
      const res = await route[2](
        { request, url, env: local, db, account },
        route[1].exec(pathname) as unknown as string[],
      );
      return replicas.finish(request, res, ctx);
    } catch (e) {
      if (e instanceof HttpError) return e.response;
      console.error(`${request.method} ${pathname}`, e);
      return fail(500, "internal", "internal error");
    }
  },
} satisfies ExportedHandler<Env>;
