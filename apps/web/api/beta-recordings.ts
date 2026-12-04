// apps/web/api/beta-recordings.ts — Bearer-protected admin retrieval
// (docs/plans/rdmrec.md, subsystem 5C.2).
//
// GET only (405), `Authorization: Bearer <BETA_ADMIN_TOKEN>` required
// (401 otherwise):
//   ?action=list            → latest 50 beta_feedback + beta_sessions rows
//                             (with latest_rdmrec_key, fault counts, top events)
//   ?action=download&key=…  → streams the exact .rdmrec binary from R2
//                             (application/octet-stream, Studio-Replay-ready)
import { betaEnv, r2GetObject, tursoQuery } from "./_beta/store";

function jsonResponse(status: number, payload: Record<string, unknown>): Response {
  return Response.json(payload, { status });
}

/** Serverless entry point (Vercel Node runtime, Web Request API). */
export default async function handler(request: Request): Promise<Response> {
  if (request.method !== "GET") {
    return jsonResponse(405, { error: "method not allowed" });
  }
  const env = betaEnv();
  if (env.adminToken === null || env.turso === null || env.r2 === null) {
    return jsonResponse(503, { error: "beta admin retrieval is not configured" });
  }
  const authorization = request.headers.get("authorization");
  if (
    authorization === null ||
    authorization.startsWith("Bearer ") === false ||
    authorization.slice("Bearer ".length) !== env.adminToken
  ) {
    return jsonResponse(401, { error: "unauthorized" });
  }

  const url = new URL(request.url);
  const action = url.searchParams.get("action");

  if (action === "list") {
    const sessions = await tursoQuery(
      env.turso,
      `SELECT session_id, app_version, user_agent_short, first_seen_at, last_seen_at,
              event_count, solve_count, fault_count, max_eta, latest_rdmrec_key
       FROM beta_sessions
       ORDER BY last_seen_at DESC
       LIMIT 50`,
      [],
    );
    const feedback = await tursoQuery(
      env.turso,
      `SELECT id, session_id, created_at, category, comment, has_model, rdmrec_key
       FROM beta_feedback
       ORDER BY created_at DESC
       LIMIT 50`,
      [],
    );
    const topEvents = await tursoQuery(
      env.turso,
      `SELECT kind, COUNT(*) AS n FROM beta_events GROUP BY kind ORDER BY n DESC LIMIT 10`,
      [],
    );
    return jsonResponse(200, {
      sessions: sessions.map((row) => zipRow(row)),
      feedback: feedback.map((row) => zipRow(row)),
      top_events: topEvents.map((row) => zipRow(row)),
    });
  }

  if (action === "download") {
    const key = url.searchParams.get("key");
    if (key === null || key.startsWith("recordings/") === false || key.includes("..")) {
      return jsonResponse(400, { error: "invalid key" });
    }
    const bytes = await r2GetObject(env.r2, key);
    return new Response(new Uint8Array(bytes), {
      status: 200,
      headers: {
        "Content-Type": "application/octet-stream",
        "Content-Disposition": `attachment; filename="${attachmentName(key)}"`,
      },
    });
  }

  return jsonResponse(400, { error: "unknown action" });
}

function attachmentName(key: string): string {
  const last = key.split("/").at(-1);
  return last === undefined ? "recording.rdmrec" : last;
}

/** Turns a positional Turso row into a column-keyed object. */
function zipRow(row: { columns: string[]; values: unknown[][] }): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const values of row.values) {
    row.columns.forEach((column, index) => {
      const value = values[index];
      if (value !== undefined) out[column] = value;
    });
  }
  return out;
}
