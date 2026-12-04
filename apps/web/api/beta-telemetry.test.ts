// apps/web/api/beta-telemetry.test.ts — M24 serverless persistence gates
// (docs/plans/rdmrec.md, §4 layer 3): valid RDMR payloads reach R2 under
// recordings/YYYY-MM-DD/… and run the beta_sessions/beta_events/
// beta_feedback SQL; invalid magic → 400, oversized payloads → 413,
// unauthorized admin reads → 401.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import handler from "./beta-telemetry";
import adminHandler from "./beta-recordings";

const ENV: Record<string, string> = {
  R2_ACCOUNT_ID: "acct123",
  R2_ACCESS_KEY_ID: "key",
  R2_SECRET_ACCESS_KEY: "secret",
  R2_BUCKET_NAME: "rdm-beta-recordings",
  TURSO_DATABASE_URL: "libsql://rdm-beta-elcoosp.turso.io",
  TURSO_AUTH_TOKEN: "turso-token",
  BETA_ADMIN_TOKEN: "admin-secret",
  RESEND_API_KEY: "re_123",
  BETA_ALERT_EMAIL: "beta@rdm.studio",
};

function makeRdmrec(): Uint8Array {
  const payload = JSON.stringify({
    manifest: {
      app_version: "test",
      repro_stamp: { solver_version: "t", pack_hashes: {}, model_hash: "" },
      scrubbed: true,
      initial_project: {},
    },
    frames: [],
  });
  const payloadBytes = new TextEncoder().encode(payload);
  const container = new Uint8Array(43 + payloadBytes.length);
  container[0] = 0x52; // R
  container[1] = 0x44; // D
  container[2] = 0x4d; // M
  container[3] = 0x52; // R
  container[4] = 1;
  container[6] = 0x03; // DEFLATE | SCRUBBED (flags do not matter to the relay)
  container[7] = payloadBytes.length & 0xff;
  container.set(payloadBytes, 43);
  return container;
}

function postRequest(body: unknown): Request {
  return new Request("https://studio.example/api/beta-telemetry", {
    method: "POST",
    body: JSON.stringify(body),
    headers: { "Content-Type": "application/json" },
  });
}

describe("POST /api/beta-telemetry", () => {
  let fetchCalls: Array<{ url: string; init: RequestInit }>;

  beforeEach(() => {
    fetchCalls = [];
    vi.stubEnv("R2_ACCOUNT_ID", ENV.R2_ACCOUNT_ID);
    vi.stubEnv("R2_ACCESS_KEY_ID", ENV.R2_ACCESS_KEY_ID);
    vi.stubEnv("R2_SECRET_ACCESS_KEY", ENV.R2_SECRET_ACCESS_KEY);
    vi.stubEnv("R2_BUCKET_NAME", ENV.R2_BUCKET_NAME);
    vi.stubEnv("TURSO_DATABASE_URL", ENV.TURSO_DATABASE_URL);
    vi.stubEnv("TURSO_AUTH_TOKEN", ENV.TURSO_AUTH_TOKEN);
    vi.stubEnv("BETA_ADMIN_TOKEN", ENV.BETA_ADMIN_TOKEN);
    vi.stubEnv("RESEND_API_KEY", ENV.RESEND_API_KEY);
    vi.stubEnv("BETA_ALERT_EMAIL", ENV.BETA_ALERT_EMAIL);
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        fetchCalls.push({ url, init: init ?? {} });
        if (url.includes("/v2/pipeline") === false) {
          return new Response("{}", { status: 200 });
        }
        return new Response(
          JSON.stringify({ results: [{ type: "ok", response: { result: [] } }] }),
          {
            status: 200,
          },
        );
      }),
    );
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
  });

  const baseBody = (extra: Record<string, unknown> = {}): Record<string, unknown> => ({
    session_id: "session-abc",
    app_version: "3.4.0",
    user_agent_short: "Chromium 130",
    events: [
      { ts: 1, kind: "studio_opened", props: {} },
      { ts: 2, kind: "solve_telemetry", props: { max_eta: 0.42 } },
    ],
    ...extra,
  });

  it("rejects non-POST methods", async () => {
    const response = await handler(new Request("https://x/api/beta-telemetry"));
    expect(response.status).toBe(405);
  });

  it("rejects payloads over 1 MiB", async () => {
    const response = await handler(
      postRequest({ ...baseBody(), session_id: "x".repeat(1_048_577) }),
    );
    expect(response.status).toBe(413);
  });

  it("rejects a schema-invalid payload", async () => {
    const response = await handler(postRequest({ session_id: 42 }));
    expect(response.status).toBe(400);
  });

  it("rejects a non-RDMR container", async () => {
    const bytes = makeRdmrec();
    bytes[0] = 0x58; // break the magic
    const badBase64 = btoa(String.fromCharCode(...bytes));
    const response = await handler(postRequest(baseBody({ rdmrec_base64: badBase64 })));
    expect(response.status).toBe(400);
    expect(await response.json()).toMatchObject({ error: "invalid .rdmrec container" });
  });

  it("stores a valid RDMR payload in R2 and executes the Turso SQL", async () => {
    const bytes = makeRdmrec();
    const base64 = btoa(String.fromCharCode(...bytes));
    const response = await handler(
      postRequest(
        baseBody({
          rdmrec_base64: base64,
          feedback: {
            id: "fb-1",
            category: "ecart",
            comment: "Moment différent de RDM7",
            include_model: false,
          },
        }),
      ),
    );
    expect(response.status).toBe(200);
    const payload = (await response.json()) as { stored: boolean; rdmrec_key: string };
    expect(payload.stored).toBe(true);
    const today = new Date().toISOString().slice(0, 10);
    expect(payload.rdmrec_key).toMatch(
      new RegExp(`^recordings/${today}/session-abc/\\d+_fb-1\\.rdmrec$`),
    );

    // R2 PutObject: SigV4-signed PUT against the R2 host under recordings/.
    const r2 = fetchCalls.find((call) => call.url.includes("r2.cloudflarestorage.com"));
    expect(r2).toBeDefined();
    expect(r2?.init.method).toBe("PUT");
    expect(r2?.url).toContain(`recordings/${today}/session-abc/`);
    expect(r2?.url).toContain(".rdmrec");
    const headers = (r2?.init.headers ?? {}) as Record<string, string>;
    expect(headers["Content-Type"]).toBe("application/vnd.rdmstudio.rec");
    expect(headers["Authorization"]).toContain("AWS4-HMAC-SHA256");

    // Turso pipeline: schema init + session upsert + event inserts + feedback.
    const tursoCalls = fetchCalls.filter((call) => call.url.includes("/v2/pipeline"));
    expect(tursoCalls.length).toBeGreaterThanOrEqual(2);
    const batchCalls = tursoCalls.filter((call) => {
      const bodyText = String(call.init.body ?? "");
      return bodyText.includes("INSERT INTO beta_sessions");
    });
    expect(batchCalls.length).toBe(1);
    const batchBody = String(batchCalls[0]?.init.body ?? "");
    expect(batchBody).toContain("INSERT INTO beta_events");
    expect(batchBody).toContain("INSERT INTO beta_feedback");
    expect(batchBody).toContain("ON CONFLICT(session_id) DO UPDATE");

    // The Resend alert fired for the explicit feedback.
    const resend = fetchCalls.find((call) => call.url.includes("resend.com"));
    expect(resend).toBeDefined();
  });

  it("stores the utm cohort as one deduped beta_events row", async () => {
    const response = await handler(
      postRequest(baseBody({ utm_source: "bet-mail", utm_campaign: "rdm7-beta" })),
    );
    expect(response.status).toBe(200);
    const batchCalls = fetchCalls.filter((call) => {
      const bodyText = String(call.init.body ?? "");
      return bodyText.includes("INSERT INTO beta_sessions");
    });
    expect(batchCalls.length).toBe(1);
    const batchBody = String(batchCalls[0]?.init.body ?? "");
    expect(batchBody).toContain("'utm_cohort'");
    expect(batchBody).toContain("NOT EXISTS");
    expect(batchBody).toContain("rdm7-beta");
  });

  it("rejects a utm_campaign over the 128-char cap", async () => {
    const response = await handler(postRequest(baseBody({ utm_campaign: "x".repeat(129) })));
    expect(response.status).toBe(400);
  });

  it("rejects unauthorized admin reads", async () => {
    const response = await adminHandler(
      new Request("https://x/api/beta-recordings?action=list", { method: "GET" }),
    );
    expect(response.status).toBe(401);
  });

  it("lists sessions for the Bearer-protected admin", async () => {
    const response = await adminHandler(
      new Request("https://x/api/beta-recordings?action=list", {
        method: "GET",
        headers: { Authorization: `Bearer ${ENV.BETA_ADMIN_TOKEN}` },
      }),
    );
    expect(response.status).toBe(200);
    const payload = (await response.json()) as { sessions: unknown[] };
    expect(Array.isArray(payload.sessions)).toBe(true);
    expect(fetchCalls.some((call) => call.url.includes("/v2/pipeline"))).toBe(true);
  });

  it("refuses download keys outside recordings/", async () => {
    const response = await adminHandler(
      new Request("https://x/api/beta-recordings?action=download&key=evil/x", {
        method: "GET",
        headers: { Authorization: `Bearer ${ENV.BETA_ADMIN_TOKEN}` },
      }),
    );
    expect(response.status).toBe(400);
  });
});
