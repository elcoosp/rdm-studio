// apps/web/api/_beta/store.ts — serverless persistence for the beta relay
// (docs/plans/rdmrec.md, subsystem 5A).
//
// Zero heavy SDK bloat: Cloudflare R2 through a hand-rolled AWS SigV4
// `fetch` (node:crypto only) and Turso edge SQLite through the HTTP
// `/v2/pipeline` API. Optional transactional alert through Resend. Every
// credential comes from Vercel env vars and stays server-side; the client
// never sees anything but the same-origin endpoints.
import { createHash, createHmac } from "node:crypto";

import { BRAND } from "@rdm-studio/ui/brand";

// ─────────────────────────────────────────────────────────────────────────────
// Environment (all optional — the endpoints degrade to 503 when unconfigured)
// ─────────────────────────────────────────────────────────────────────────────

export interface R2Config {
  accountId: string;
  accessKeyId: string;
  secretAccessKey: string;
  bucket: string;
}

export interface TursoConfig {
  url: string;
  token: string;
}

export interface BetaEnv {
  r2: R2Config | null;
  turso: TursoConfig | null;
  adminToken: string | null;
  resendApiKey: string | null;
  alertEmail: string | null;
}

function envString(name: string): string | null {
  const raw = process.env[name];
  if (raw === undefined || raw.length === 0) return null;
  return raw;
}

export function betaEnv(): BetaEnv {
  const accountId = envString("R2_ACCOUNT_ID");
  const accessKeyId = envString("R2_ACCESS_KEY_ID");
  const secretAccessKey = envString("R2_SECRET_ACCESS_KEY");
  const bucket = envString("R2_BUCKET_NAME");
  const tursoUrl = envString("TURSO_DATABASE_URL");
  const tursoToken = envString("TURSO_AUTH_TOKEN");
  return {
    r2:
      accountId !== null && accessKeyId !== null && secretAccessKey !== null && bucket !== null
        ? { accountId, accessKeyId, secretAccessKey, bucket }
        : null,
    turso: tursoUrl !== null && tursoToken !== null ? { url: tursoUrl, token: tursoToken } : null,
    adminToken: envString("BETA_ADMIN_TOKEN"),
    resendApiKey: envString("RESEND_API_KEY"),
    alertEmail: envString("BETA_ALERT_EMAIL"),
  };
}

// ─────────────────────────────────────────────────────────────────────────────
// Cloudflare R2 (S3-compatible, AWS SigV4, no SDK)
// ─────────────────────────────────────────────────────────────────────────────

function sha256Hex(payload: Buffer | string): string {
  return createHash("sha256").update(payload).digest("hex");
}

function hmacSha256(key: Buffer | string, data: string): Buffer {
  return createHmac("sha256", key).update(data).digest();
}

function r2Host(config: R2Config): string {
  return `${config.bucket}.${config.accountId}.r2.cloudflarestorage.com`;
}

function amzDates(): { amzDate: string; dateStamp: string } {
  const iso = new Date().toISOString();
  const compact = iso.replace(/[-:]/g, "").replace(/\.\d+Z$/, "Z");
  return { amzDate: compact, dateStamp: compact.slice(0, 8) };
}

function sigv4Headers(
  config: R2Config,
  method: string,
  key: string,
  payload: Buffer,
  contentType: string,
): Record<string, string> {
  const { amzDate, dateStamp } = amzDates();
  const host = r2Host(config);
  const payloadHash = sha256Hex(payload);
  const canonicalHeaders =
    `content-type:${contentType}\nhost:${host}\nx-amz-content-sha256:${payloadHash}\nx-amz-date:${amzDate}\n`;
  const signedHeaders = "content-type;host;x-amz-content-sha256;x-amz-date";
  const canonicalRequest = [
    method,
    `/${key}`,
    "",
    canonicalHeaders,
    signedHeaders,
    payloadHash,
  ].join("\n");
  const scope = `${dateStamp}/auto/s3/aws4_request`;
  const stringToSign = [
    "AWS4-HMAC-SHA256",
    amzDate,
    scope,
    sha256Hex(canonicalRequest),
  ].join("\n");
  let signingKey = hmacSha256(`AWS4${config.secretAccessKey}`, dateStamp);
  signingKey = hmacSha256(signingKey, "auto");
  signingKey = hmacSha256(signingKey, "s3");
  signingKey = hmacSha256(signingKey, "aws4_request");
  const signature = hmacSha256(signingKey, stringToSign).toString("hex");
  return {
    Authorization: `AWS4-HMAC-SHA256 Credential=${config.accessKeyId}/${scope}, SignedHeaders=${signedHeaders}, Signature=${signature}`,
    "x-amz-date": amzDate,
    "x-amz-content-sha256": payloadHash,
    "Content-Type": contentType,
  };
}

/** Uploads one immutable `.rdmrec` object (PUT, SigV4-signed). */
export async function r2PutObject(
  config: R2Config,
  key: string,
  body: Uint8Array,
  contentType: string,
): Promise<void> {
  const payload = Buffer.from(body);
  const response = await fetch(`https://${r2Host(config)}/${key}`, {
    method: "PUT",
    headers: sigv4Headers(config, "PUT", key, payload, contentType),
    body: new Uint8Array(payload),
  });
  if (!response.ok) {
    throw new Error(`r2 put failed: ${response.status}`);
  }
}

/** Downloads one `.rdmrec` object (GET, SigV4-signed, empty payload hash). */
export async function r2GetObject(config: R2Config, key: string): Promise<Uint8Array> {
  const payload = Buffer.alloc(0);
  const response = await fetch(`https://${r2Host(config)}/${key}`, {
    method: "GET",
    headers: sigv4Headers(config, "GET", key, payload, "application/octet-stream"),
  });
  if (!response.ok) {
    throw new Error(`r2 get failed: ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}

/** Builds the canonical recording key: recordings/YYYY-MM-DD/<session>/<ts>_<seq>.rdmrec */
export function recordingKey(sessionId: string, timestampMs: number, seq: string): string {
  const day = new Date(timestampMs).toISOString().slice(0, 10);
  return `recordings/${day}/${sessionId}/${timestampMs}_${seq}.rdmrec`;
}

// ─────────────────────────────────────────────────────────────────────────────
// Turso edge SQLite (HTTP /v2/pipeline — zero native bindings)
// ─────────────────────────────────────────────────────────────────────────────

const SCHEMA_STATEMENTS: string[] = [
  `CREATE TABLE IF NOT EXISTS beta_sessions (
    session_id TEXT PRIMARY KEY,
    app_version TEXT NOT NULL,
    user_agent_short TEXT NOT NULL,
    first_seen_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    event_count INTEGER NOT NULL DEFAULT 0,
    solve_count INTEGER NOT NULL DEFAULT 0,
    fault_count INTEGER NOT NULL DEFAULT 0,
    max_eta REAL,
    latest_rdmrec_key TEXT
  )`,
  `CREATE TABLE IF NOT EXISTS beta_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT NOT NULL,
    ts INTEGER NOT NULL,
    kind TEXT NOT NULL,
    props_json TEXT NOT NULL
  )`,
  `CREATE INDEX IF NOT EXISTS idx_beta_events_kind_ts ON beta_events(kind, ts)`,
  `CREATE INDEX IF NOT EXISTS idx_beta_events_session ON beta_events(session_id, ts)`,
  `CREATE TABLE IF NOT EXISTS beta_feedback (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    category TEXT NOT NULL,
    comment TEXT NOT NULL,
    has_model INTEGER NOT NULL DEFAULT 0,
    rdmrec_key TEXT
  )`,
];

/** Idempotently initializes the schema (CREATE TABLE/INDEX IF NOT EXISTS). */
export async function initBetaSchema(config: TursoConfig): Promise<void> {
  await tursoExecute(
    config,
    SCHEMA_STATEMENTS.map((sql) => ({ sql, args: [] })),
  );
}

type TursoValue = { type: string; value: unknown };

function toTursoValue(value: unknown): TursoValue {
  if (value === null || value === undefined) return { type: "null", value: null };
  if (typeof value === "number") {
    return Number.isInteger(value)
      ? { type: "integer", value: String(value) }
      : { type: "float", value: String(value) };
  }
  if (typeof value === "boolean") return { type: "integer", value: value ? "1" : "0" };
  return { type: "string", value: String(value) };
}

export interface TursoStatement {
  sql: string;
  args?: unknown[];
}

/** Executes a batch of statements through the HTTP pipeline (fail on error). */
export async function tursoExecute(
  config: TursoConfig,
  statements: TursoStatement[],
): Promise<void> {
  const response = await fetch(`${tursoHttpUrl(config.url)}/v2/pipeline`, {
    method: "POST",
    headers: { Authorization: `Bearer ${config.token}`, "Content-Type": "application/json" },
    body: JSON.stringify({
      requests: statements.map((statement) => ({
        type: "execute",
        stmt: {
          sql: statement.sql,
          args: (statement.args === undefined ? [] : statement.args).map(toTursoValue),
        },
      })),
    }),
  });
  if (!response.ok) {
    throw new Error(`turso pipeline failed: ${response.status}`);
  }
  const payload = await response.json();
  if (typeof payload !== "object" || payload === null || !("results" in payload)) {
    throw new Error("turso pipeline returned an unexpected payload");
  }
  const results = payload.results;
  if (!Array.isArray(results)) throw new Error("turso pipeline results missing");
  for (const result of results) {
    if (typeof result === "object" && result !== null && "type" in result) {
      if (result.type === "error") {
        throw new Error(`turso statement error: ${JSON.stringify(result)}`);
      }
    }
  }
}

export interface TursoRow {
  columns: string[];
  values: unknown[][];
}

/** Runs one read query and returns raw rows (admin list endpoint). */
export async function tursoQuery(
  config: TursoConfig,
  sql: string,
  args: unknown[],
): Promise<TursoRow[]> {
  const response = await fetch(`${tursoHttpUrl(config.url)}/v2/pipeline`, {
    method: "POST",
    headers: { Authorization: `Bearer ${config.token}`, "Content-Type": "application/json" },
    body: JSON.stringify({
      requests: [{ type: "execute", stmt: { sql, args: args.map(toTursoValue) } }],
    }),
  });
  if (!response.ok) {
    throw new Error(`turso query failed: ${response.status}`);
  }
  const payload = await response.json();
  const rows: TursoRow[] = [];
  if (typeof payload === "object" && payload !== null && "results" in payload) {
    const results = payload.results;
    if (Array.isArray(results)) {
      for (const result of results) {
        const inner = result?.response?.result;
        if (
          typeof inner === "object" &&
          inner !== null &&
          Array.isArray(inner.columns) &&
          Array.isArray(inner.rows)
        ) {
          rows.push({ columns: inner.columns, values: inner.rows });
        }
      }
    }
  }
  return rows;
}

function tursoHttpUrl(url: string): string {
  if (url.startsWith("libsql://")) return url.replace(/^libsql:\/\//, "https://");
  return url;
}

// ─────────────────────────────────────────────────────────────────────────────
// Optional Resend transactional alert
// ─────────────────────────────────────────────────────────────────────────────

/** Sends the beta feedback / fault alert through Resend (best-effort). */
export async function sendResendAlert(
  apiKey: string,
  to: string,
  subject: string,
  html: string,
): Promise<boolean> {
  try {
    const response = await fetch("https://api.resend.com/emails", {
      method: "POST",
      headers: { Authorization: `Bearer ${apiKey}`, "Content-Type": "application/json" },
      body: JSON.stringify({
        from: `${BRAND.name} Beta <onboarding@resend.dev>`,
        to: [to],
        subject,
        html,
      }),
    });
    return response.ok;
  } catch {
    return false;
  }
}
