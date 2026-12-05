// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0 (see cloud/LICENSE)
// D1 read replicas for a Worker's requests: the cloud Worker's and the canvas
// Worker's. With read replication on, a D1 session sends its reads to the
// nearest replica and its writes to the primary, and each query in it sees
// what the ones before it saw or wrote. Without replication (the tests,
// `wrangler dev`, a database where it is off) a session is the primary, so
// nothing changes.
//
// A replica can be a moment behind the primary, so a request after a write
// may not see it. Three things keep that from showing:
// - A client may send the `x-d1-bookmark` it was last answered with; the
//   session then starts at least that recent.
// - Without one, the bookmark a write of the same token left is used. It is
//   kept in the Cache API of the location that served the write, where the
//   client's next request most likely lands. The apps send no bookmark, so
//   this is what lets them read what they wrote. The cloud and canvas Workers
//   share the zone's cache and the same tokens, and D1 refuses a bookmark of
//   another database, so the key names the database too.
// - `primary` asks the primary itself, for a lookup whose miss must be sure,
//   such as the session check after a sign-in made the session.
//
// Durable Objects and cron jobs keep the plain binding: the primary.

import { hex, sha256 } from "./util";

/// The header a bookmark travels in, both ways.
export const BOOKMARK_HEADER = "x-d1-bookmark";

/// How long a write's bookmark is kept for its token. Replicas catch up in
/// well under this; after it the next request starts on any replica.
const KEEP_SECONDS = 120;

/// A bookmark is hex groups joined by dashes. Anything else from a client is
/// ignored rather than handed to D1, which would fail the request with it.
const BOOKMARK = /^[0-9a-f]+(?:-[0-9a-f]+){1,15}$/i;

/// The binding each session was opened on, for `primary`.
const primaries = new WeakMap<object, D1Database>();

export interface Replicas {
  /// The session, typed as the binding so every caller keeps taking a
  /// D1Database: it has prepare and batch, and no caller uses exec or dump.
  db: D1Database;
  /// Puts the session's bookmark on the answer, and keeps it for the token
  /// when the request may have written.
  finish(request: Request, res: Response, ctx: { waitUntil(p: Promise<unknown>): void }): Response;
}

/// Opens the request's D1 session on `db`. `token` is the session token or
/// bearer the request carries, if any: with `database`, a name for `db` that no
/// other Worker on the zone uses, the key a write's bookmark is kept by.
export async function openReplicas(request: Request, db: D1Database, token: string | null, database: string): Promise<Replicas> {
  const key = token ? keyFor(database, hex(await sha256(token))) : null;
  const sent = request.headers.get(BOOKMARK_HEADER);
  const start = (sent && BOOKMARK.test(sent) ? sent : null) ?? (key ? await kept(key) : null) ?? "first-unconstrained";
  const session = db.withSession(start);
  primaries.set(session, db);
  return {
    db: session as unknown as D1Database,
    finish(request, res, ctx) {
      const bookmark = session.getBookmark();
      // A 101 carries the socket, and its headers cannot change.
      if (!bookmark || res.status === 101) return res;
      // Every write comes in a request that is not a GET; a GET's rare write
      // (a session's daily renewal) needs no read after it.
      if (key && bookmark !== start && !["GET", "HEAD"].includes(request.method)) ctx.waitUntil(keep(key, bookmark));
      const copy = new Response(res.body, res);
      copy.headers.set(BOOKMARK_HEADER, bookmark);
      return copy;
    },
  };
}

/// The primary for `db`, a session `openReplicas` opened or a plain binding:
/// for a read that must see every write already made.
export function primary(db: D1Database): D1Database {
  const binding = primaries.get(db);
  return binding ? (binding.withSession("first-primary") as unknown as D1Database) : db;
}

/// A name of our own under a reserved domain: it is never fetched, only a
/// key in this location's cache. The token's hash, never the token.
function keyFor(database: string, hash: string): string {
  return `https://d1-bookmark.invalid/${encodeURIComponent(database)}/${hash}`;
}

async function kept(key: string): Promise<string | null> {
  try {
    const res = await caches.default.match(key);
    const text = res ? await res.text() : null;
    return text && BOOKMARK.test(text) ? text : null;
  } catch {
    // A cache that fails costs only the read-your-writes; the request goes on.
    return null;
  }
}

async function keep(key: string, bookmark: string): Promise<void> {
  try {
    await caches.default.put(key, new Response(bookmark, { headers: { "Cache-Control": `max-age=${KEEP_SECONDS}` } }));
  } catch {
    // As in `kept`.
  }
}
