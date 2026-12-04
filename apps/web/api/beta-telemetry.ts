// apps/web/api/beta-telemetry.ts — same-origin beta telemetry endpoint
// (docs/plans/rdmrec.md, subsystem 5C.1).
//
// POST only (405 otherwise), body ≤ 1 MiB (413), strict valibot schema
// (400). When `rdmrec_base64` is present the decoded container must start
// with the `RDMR` magic (400 otherwise) and is uploaded to Cloudflare R2
// under recordings/YYYY-MM-DD/<session>/<timestamp>_<seq>.rdmrec. The
// session row is upserted into Turso `beta_sessions`, the event batch is
// inserted into `beta_events`, explicit feedback lands in
// `beta_feedback`, and an optional Resend alert fires for feedback or
// solver faults.
import {
  strictObject,
  is,
  array,
  maxLength,
  number,
  optional,
  pipe,
  record,
  string,
  boolean,
  unknown,
} from "valibot";
import {
  betaEnv,
  initBetaSchema,
  recordingKey,
  r2PutObject,
  sendResendAlert,
  tursoExecute,
} from "./_beta/store";

const MAX_BODY_BYTES = 1_048_576;
const MAX_EVENTS_PER_REQUEST = 200;
const MAX_UTM_LENGTH = 128;
const RDMREC_MIME = "application/vnd.rdmstudio.rec";

const FeedbackSchema = strictObject({
  id: string(),
  category: string(),
  comment: string(),
  include_model: boolean(),
});

const BetaTelemetryBodySchema = strictObject({
  session_id: string(),
  app_version: string(),
  user_agent_short: string(),
  events: array(
    strictObject({
      ts: number(),
      kind: string(),
      props: optional(record(string(), unknown())),
    }),
  ),
  rdmrec_base64: optional(string()),
  // Landing cohort (`?utm_source=…&utm_campaign=…`), sanitized client-side.
  utm_source: optional(pipe(string(), maxLength(MAX_UTM_LENGTH))),
  utm_campaign: optional(pipe(string(), maxLength(MAX_UTM_LENGTH))),
  feedback: optional(FeedbackSchema),
});

const MAX_SESSION_ID_LENGTH = 64;

function jsonResponse(status: number, payload: Record<string, unknown>): Response {
  return Response.json(payload, { status });
}

function decodeBase64(base64: string): Uint8Array | null {
  try {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index += 1) {
      bytes[index] = binary.charCodeAt(index);
    }
    return bytes;
  } catch {
    return null;
  }
}

function looksLikeRdmrec(bytes: Uint8Array): boolean {
  return (
    bytes.length >= 4 &&
    bytes[0] === 0x52 &&
    bytes[1] === 0x44 &&
    bytes[2] === 0x4d &&
    bytes[3] === 0x52
  );
}

/** Serverless entry point (Vercel Node runtime, Web Request API). */
export default async function handler(request: Request): Promise<Response> {
  if (request.method !== "POST") {
    return jsonResponse(405, { error: "method not allowed" });
  }
  const rawBody = await request.arrayBuffer();
  if (rawBody.byteLength > MAX_BODY_BYTES) {
    return jsonResponse(413, { error: "payload too large" });
  }
  const parsedBody: unknown = JSON.parse(new TextDecoder().decode(rawBody));
  if (!is(BetaTelemetryBodySchema, parsedBody)) {
    return jsonResponse(400, { error: "invalid payload schema" });
  }
  const body = parsedBody;
  if (body.session_id.length === 0 || body.session_id.length > MAX_SESSION_ID_LENGTH) {
    return jsonResponse(400, { error: "invalid session_id" });
  }

  const env = betaEnv();
  if (env.r2 === null || env.turso === null) {
    return jsonResponse(503, { error: "beta persistence is not configured" });
  }

  // Optional .rdmrec upload (fail-closed on magic bytes).
  let rdmrecKey: string | null = null;
  if (body.rdmrec_base64 !== undefined) {
    const bytes = decodeBase64(body.rdmrec_base64);
    if (bytes === null || !looksLikeRdmrec(bytes)) {
      return jsonResponse(400, { error: "invalid .rdmrec container" });
    }
    const seq = body.feedback !== undefined ? body.feedback.id : String(body.events.length);
    rdmrecKey = recordingKey(body.session_id, Date.now(), seq);
    await r2PutObject(env.r2, rdmrecKey, bytes, RDMREC_MIME);
  }

  await initBetaSchema(env.turso);

  const now = Date.now();
  const events = body.events.slice(0, MAX_EVENTS_PER_REQUEST);
  const solveCount = events.filter((event) => event.kind === "solve_telemetry").length;
  const faultCount = events.filter(
    (event) => event.kind === "solver_fault" || event.kind === "sanitized_log",
  ).length;
  const etas: number[] = [];
  for (const event of events) {
    if (event.kind !== "solve_telemetry") continue;
    const props = event.props;
    if (props === undefined) continue;
    const eta = props["max_eta"];
    if (typeof eta === "number" && Number.isFinite(eta)) etas.push(eta);
  }
  const maxEta = etas.length > 0 ? Math.max(...etas) : null;

  const sessionStatements = [
    {
      sql: `INSERT INTO beta_sessions
            (session_id, app_version, user_agent_short, first_seen_at, last_seen_at,
             event_count, solve_count, fault_count, max_eta, latest_rdmrec_key)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(session_id) DO UPDATE SET
              app_version = excluded.app_version,
              user_agent_short = excluded.user_agent_short,
              last_seen_at = excluded.last_seen_at,
              event_count = event_count + excluded.event_count,
              solve_count = solve_count + excluded.solve_count,
              fault_count = fault_count + excluded.fault_count,
              max_eta = CASE
                WHEN excluded.max_eta IS NOT NULL AND (max_eta IS NULL OR excluded.max_eta > max_eta)
                THEN excluded.max_eta ELSE max_eta END,
              latest_rdmrec_key = CASE
                WHEN excluded.latest_rdmrec_key IS NOT NULL THEN excluded.latest_rdmrec_key
                ELSE latest_rdmrec_key END`,
      args: [
        body.session_id,
        body.app_version,
        body.user_agent_short,
        now,
        now,
        events.length,
        solveCount,
        faultCount,
        maxEta,
        rdmrecKey,
      ],
    },
    ...events.map((event) => ({
      sql: "INSERT INTO beta_events (session_id, ts, kind, props_json) VALUES (?, ?, ?, ?)",
      args: [
        body.session_id,
        event.ts,
        event.kind,
        JSON.stringify(event.props === undefined ? {} : event.props),
      ],
    })),
  ];
  // Landing cohort: one deduped `utm_cohort` row per session (zero schema
  // migration — rides the generic beta_events props_json column).
  if (body.utm_source !== undefined || body.utm_campaign !== undefined) {
    sessionStatements.push({
      sql: `INSERT INTO beta_events (session_id, ts, kind, props_json)
            SELECT ?, ?, 'utm_cohort', ?
            WHERE NOT EXISTS (
              SELECT 1 FROM beta_events WHERE session_id = ? AND kind = 'utm_cohort'
            )`,
      args: [
        body.session_id,
        now,
        JSON.stringify({
          source: body.utm_source !== undefined ? body.utm_source : null,
          campaign: body.utm_campaign !== undefined ? body.utm_campaign : null,
        }),
        body.session_id,
      ],
    });
  }
  if (body.feedback !== undefined) {
    sessionStatements.push({
      sql: `INSERT INTO beta_feedback (id, session_id, created_at, category, comment, has_model, rdmrec_key)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO NOTHING`,
      args: [
        body.feedback.id,
        body.session_id,
        now,
        body.feedback.category,
        body.feedback.comment,
        body.feedback.include_model ? 1 : 0,
        rdmrecKey,
      ],
    });
  }
  await tursoExecute(env.turso, sessionStatements);

  // Optional transactional alert: explicit feedback or a solver fault.
  const shouldAlert =
    body.feedback !== undefined ||
    (faultCount > 0 && env.resendApiKey !== null && env.alertEmail !== null);
  if (shouldAlert && env.resendApiKey !== null && env.alertEmail !== null) {
    const summary =
      body.feedback !== undefined
        ? `<p><b>${body.feedback.category}</b></p><p>${body.feedback.comment}</p>`
        : `<p>Solver fault detected in session <code>${body.session_id}</code>.</p>`;
    await sendResendAlert(
      env.resendApiKey,
      env.alertEmail,
      `[RDM Beta] ${body.feedback !== undefined ? "Retour BET" : "Solver fault"} · ${body.session_id.slice(0, 8)}`,
      `${summary}<p>session: <code>${body.session_id}</code></p><p>rdmrec: <code>${rdmrecKey === null ? "none" : rdmrecKey}</code></p>`,
    );
  }

  return jsonResponse(200, { stored: true, rdmrec_key: rdmrecKey });
}
