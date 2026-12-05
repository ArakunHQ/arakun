// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0 (see cloud/LICENSE)
// The account host: sign-in with GitHub or an emailed code and the account's
// sign-in methods, sessions, per-user feature flags, the
// account's machines and their relay sockets, and the teams of PROTOCOL.md.
// There is no CORS: the app and the page on this same host call it. Every
// error is JSON: { "error": "..." }. A GET outside the API is the phone page.

import { admin } from "./admin";
import { beta } from "./beta";
import { accessRequests } from "./access_requests";
import { artifactShares } from "./artifact_shares";
import { cloudMachines } from "./cloud_machines";
import { feedback } from "./feedback";
import { emailAuth } from "./email_auth";
import { authConfig, cookie, deleteSession, ForeignOrigin, listSessions, logout, me, SESSION_COOKIE, signIn } from "./auth";
import { openReplicas } from "./d1_replicas";
import { linear } from "./linear";
import { signInMethods } from "./sign_in_methods";
import { machines } from "./machines";
import { notices } from "./notices";
import { phonePush } from "./phone_push";
import { push } from "./push";
import { teams } from "./teams";
import { webAuthCallback, webAuthStart } from "./web_auth";
import { widgets } from "./widgets";
import { STOP_ALL_KEY, stopReason } from "./cloud_meter";
import { bearer, error, type Env } from "./util";

/// The API's paths: the first segment of each route, so an unknown path under
/// one stays a JSON 404 and never turns into the page.
const API = new Set(["auth", "me", "sessions", "machines", "notices", "admin", "cloud", "beta", "healthz", "devices", "events", "users", "teams", "invites", "pending", "_relay", "push", "feedback", "linear", "widgets", "artifacts"]);

export async function teamsFetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  // The page and its files are the same for every account, so the assets'
  // own caching stands.
  if (isPage(request)) {
    const url = new URL(request.url);
    const res = await env.ASSETS.fetch(request);
    return url.pathname === FRAME ? withFramePolicy(res) : withPagePolicy(res, url.host);
  }
  // Every query of the request goes through one D1 session, on the nearest
  // read replica (d1_replicas.ts).
  const replicas = await openReplicas(request, env.DB, bearer(request) ?? cookie(request, SESSION_COOKIE), "cloud");
  const res = replicas.finish(request, await route(request, { ...env, DB: replicas.db }, ctx), ctx);
  // Every answer is about one account (sessions, flags, teams, keys), so no
  // cache, a browser's included, may keep it for the next account. A 101
  // carries the socket and no body. A copy, since an answer from the channel
  // object has headers that cannot be changed.
  if (res.status === 101) return res;
  const copy = new Response(res.body, res);
  copy.headers.set("Cache-Control", "no-store");
  return copy;
}

/// What the page may load. It holds a session cookie and runs commands on
/// the account's computers, so script that slipped into it (through a
/// transcript, say) must not run, nor load or send anything elsewhere.
/// - Scripts, sockets and fetches: this host only. The socket is named with
///   `wss:` too, as some browsers do not count it under 'self'.
/// - Images: this host, and `data:` and `blob:` for pictures a session shows
///   (through the relay they arrive as blobs). `https:` too: a transcript may
///   show a picture from the web, as it did before; with no referrer it
///   carries nothing of the page.
/// - Styles: inline too, for the few `style` attributes the page writes.
/// - Forms only to here and GitHub; no framing.
export function pagePolicy(host: string): string {
  return [
    "default-src 'self'",
    "script-src 'self'",
    `connect-src 'self' wss://${host}`,
    "img-src 'self' data: blob: https:",
    "style-src 'self' 'unsafe-inline'",
    "frame-ancestors 'none'",
    "base-uri 'none'",
    "form-action 'self' https://github.com",
  ].join("; ");
}

/// Where the phone shows an artifact, a page an agent wrote, inside its own
/// page.
export const FRAME = "/frame.html";

/// The artifact's frame runs the agent's page, scripts and all, so it gets an
/// origin of its own (`sandbox` without `allow-same-origin`): the page's
/// session cookie, storage and keys are out of its reach. Only the page may
/// hold it. A link it opens is a page of its own, as in the apps and on
/// artifacts.arakun.dev: its opener is the frame, not the page.
export function framePolicy(): string {
  return [
    "sandbox allow-scripts allow-popups allow-popups-to-escape-sandbox allow-modals allow-forms",
    "default-src * data: blob: 'unsafe-inline' 'unsafe-eval'",
    "frame-ancestors 'self'",
  ].join("; ");
}

/// The frame's answer with its policy, a copy as for the page.
export function withFramePolicy(res: Response): Response {
  const copy = new Response(res.body, res);
  copy.headers.set("Content-Security-Policy", framePolicy());
  copy.headers.set("X-Content-Type-Options", "nosniff");
  copy.headers.set("Referrer-Policy", "no-referrer");
  return copy;
}

/// The page's answer with its policy. A copy: the assets' headers cannot be
/// changed in place.
export function withPagePolicy(res: Response, host: string): Response {
  const copy = new Response(res.body, res);
  copy.headers.set("Content-Security-Policy", pagePolicy(host));
  copy.headers.set("X-Content-Type-Options", "nosniff");
  copy.headers.set("Referrer-Policy", "no-referrer");
  return copy;
}

function isPage(request: Request): boolean {
  if (request.method !== "GET" && request.method !== "HEAD") return false;
  const first = new URL(request.url).pathname.split("/")[1] ?? "";
  return !API.has(first);
}

async function route(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  const url = new URL(request.url);
  const { pathname } = url;
  try {
    if (pathname.startsWith("/admin/")) return await admin(request, env, url, ctx);
    // Before teams(), which refuses /teams/access to the account that asks.
    const asked = await accessRequests(request, env, url, ctx);
    if (asked) return asked;
    const shared = await artifactShares(request, env, url);
    if (shared) return shared;
    const cloudMachine = await cloudMachines(request, env, url, ctx);
    if (cloudMachine) return cloudMachine;
    const signup = await beta(request, env, url, ctx);
    if (signup) return signup;
    const sent = await feedback(request, env, url, ctx);
    if (sent) return sent;
    const widget = await widgets(request, env, url);
    if (widget) return widget;
    const machine = await machines(request, env, url, ctx);
    if (machine) return machine;
    const notice = await notices(request, env, url);
    if (notice) return notice;
    const pushed = await push(request, env, url);
    if (pushed) return pushed;
    const subscribed = await phonePush(request, env, url);
    if (subscribed) return subscribed;
    const linked = await linear(request, env, url, ctx);
    if (linked) return linked;
    const answer = await teams(request, env, url);
    if (answer) return answer;
    const emailed = await emailAuth(request, env, url);
    if (emailed) return emailed;
    const methods = await signInMethods(request, env, url);
    if (methods) return methods;
    switch (`${request.method} ${pathname}`) {
      case "GET /healthz":
        return await health(env);
      case "POST /auth/github":
        return await signIn(request, env);
      case "GET /auth/github/start":
        return await webAuthStart(request, env);
      case "GET /auth/github/callback":
        return await webAuthCallback(request, env);
      case "GET /auth/config":
        return authConfig(env);
      case "GET /sessions":
        return await listSessions(request, env);
      case "GET /me":
        return await me(request, env);
      case "POST /auth/logout":
        return await logout(request, env);
      default: {
        const id = request.method === "DELETE" ? /^\/sessions\/([0-9a-f]{32})$/.exec(pathname)?.[1] : undefined;
        if (id) return await deleteSession(request, env, id);
        return error(404, "not found");
      }
    }
  } catch (e) {
    if (e instanceof ForeignOrigin) return error(403, "the request comes from another origin");
    console.error(`${request.method} ${pathname}:`, e);
    return error(500, "internal error");
  }
}

/// GET /healthz, which .github/workflows/cloud-watch.yml calls: whether the
/// database and the switches in KV answer, and whether the operator stopped
/// every cloud machine (not why). 503 names what failed.
async function health(env: Env): Promise<Response> {
  // Inside async functions, so a binding that throws at once counts as failed too.
  const [database, config] = await Promise.allSettled([(async () => env.DB.prepare("SELECT 1").first())(), (async () => env.CONFIG.get(STOP_ALL_KEY))()]);
  const failed = [...(database.status === "rejected" ? ["database"] : []), ...(config.status === "rejected" ? ["config"] : [])];
  if (failed.length > 0) {
    console.error(`health: ${failed.join(", ")} failed`);
    return Response.json({ ok: false, failed }, { status: 503 });
  }
  return Response.json({ ok: true, cloud_stopped: stopReason(config.status === "fulfilled" ? config.value : null) !== null });
}
