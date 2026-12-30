#!/usr/bin/env node
/**
 * Vendor-only RDM-LIC2 licence issuer.
 *
 * A signed RDM-LIC2 key is the production entitlement mechanism: the app
 * verifies it offline with the Ed25519 vendor public key embedded in
 * `apps/web/src/state/licenseStore.ts` (`DEFAULT_LICENSE_PUBLIC_KEY_B64`).
 * Signing therefore requires the vendor private key — never commit it or
 * paste it into a shell history. Inject it from your secret manager:
 *
 *   LICENSE_PRIVATE_KEY_B64="$(secret-tool lookup service rdm-license)" \
 *     node scripts/mint-license.mjs --partner --firm "Partner name"
 *
 * The private key may be a base64-encoded PKCS#8 DER key or a base64-encoded
 * PKCS#8 PEM. The CLI refuses to mint unless the derived public key is one of
 * the trusted vendor keys shipped in the web app, so a production key can
 * never silently be issued under the wrong vendor identity.
 *
 * Wire layout (identical to `rdm-desktop-core::license::sign_licence`):
 *   `RDM-LIC2` magic (8 bytes) + 64-byte Ed25519 signature + JSON payload
 * The emitted base64 string is pasted into the app's licence activation UI.
 */
import {
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  sign,
  verify,
} from "node:crypto";
import { readFileSync } from "node:fs";
import { parseArgs } from "node:util";

const DEFAULT_TTL_DAYS = 35;
const PARTNER_TTL_DAYS = 3_650;
const MAGIC = Buffer.from("RDM-LIC2", "utf8");
const GRACE_PERIOD_DAYS = 7;

/** Mirror of `FeatureId` in `apps/web/src/entitlements/feature.ts`. */
const FEATURE_IDS = [
  "note_signable_export",
  "custom_firm_branding",
  "bim_interop_pro",
  "connections_ec3",
  "second_order_p_delta",
  "dynamics_seismic_ec8",
  "fire_design_ec3",
  "geotech_foundations_ec7",
  "section_optimizer",
  "shared_firm_libraries",
];

const PLAN_IDS = ["community", "pro", "team", "enterprise_api"];

function loadVendorPublicKeysB64() {
  const source = readFileSync(
    new URL("../apps/web/src/state/licenseStore.ts", import.meta.url),
    "utf8",
  );
  const match = source.match(
    /const DEFAULT_LICENSE_PUBLIC_KEYS_B64\s*=\s*\[([\s\S]*?)\]\s*as const;/,
  );
  if (!match) {
    throw new Error("Unable to read DEFAULT_LICENSE_PUBLIC_KEYS_B64 from licenseStore.ts");
  }
  const keys = [...match[1].matchAll(/"([^"]+)"/g)].map((entry) => entry[1]);
  if (keys.length === 0) {
    throw new Error("DEFAULT_LICENSE_PUBLIC_KEYS_B64 must contain at least one vendor key");
  }
  return keys;
}

function loadSigningKeys({ allowEphemeral = false } = {}) {
  const existingPriv = process.env.LICENSE_PRIVATE_KEY_B64?.trim();
  if (!existingPriv) {
    if (!allowEphemeral) {
      throw new Error(
        "LICENSE_PRIVATE_KEY_B64 is required. Load it from your secret manager; use --dev-ephemeral only for local test keys.",
      );
    }
    return { ...generateKeyPairSync("ed25519"), ephemeral: true };
  }
  const decoded = Buffer.from(existingPriv, "base64").toString("utf8").trim();
  const privateKey = decoded.startsWith("-----BEGIN")
    ? createPrivateKey({ key: decoded, format: "pem" })
    : createPrivateKey({
        key: Buffer.from(existingPriv, "base64"),
        format: "der",
        type: "pkcs8",
      });
  return { privateKey, publicKey: createPublicKey(privateKey), ephemeral: false };
}

function assertVendorKey({ publicKey, ephemeral }) {
  if (ephemeral) return;
  const accepted = loadVendorPublicKeysB64();
  const actual = publicKey.export({ type: "spki", format: "der" }).toString("base64");
  if (!accepted.includes(actual)) {
    throw new Error(
      "LICENSE_PRIVATE_KEY_B64 does not match any trusted vendor licence public key. Refusing to mint an unverifiable key.",
    );
  }
}

/**
 * @typedef {Object} MintOptions
 * @property {string} plan - Plan tier wire id (`pro` | `team` | `enterprise_api` | `community`).
 * @property {string[]} [extraFeatures] - Additive feature wire ids on top of the plan matrix.
 * @property {number} [seats] - Seat count (informational; default 1).
 * @property {string|null} [firmName] - Firm display name (pre-fills the note title block).
 * @property {number} [gracePeriodDays] - Offline grace window in days (default 7).
 * @property {string|null} [machineHash] - Optional machine binding (SHA-256 of the host fingerprint).
 * @property {number} [ttlDays] - Licence validity in days (default 35).
 * @property {number} [issuedAtSeconds] - Issuance time (default now).
 * @property {boolean} [allowEphemeral] - Generate a throwaway keypair (local tests only).
 */

/**
 * Mints a canonical RDM-LIC2 licence key.
 * @param {MintOptions} opts
 */
export function mintLicense(opts) {
  const plan = opts.plan;
  if (!PLAN_IDS.includes(plan)) {
    throw new Error(`mintLicense: unknown plan \`${plan}\` (${PLAN_IDS.join(" | ")})`);
  }
  const extraFeatures = [...new Set(opts.extraFeatures ?? [])];
  for (const feature of extraFeatures) {
    if (!FEATURE_IDS.includes(feature)) {
      throw new Error(`mintLicense: unknown feature \`${feature}\``);
    }
  }
  const { privateKey, publicKey, ephemeral } = loadSigningKeys({
    allowEphemeral: opts.allowEphemeral === true,
  });
  assertVendorKey({ publicKey, ephemeral });
  const issuedAt = opts.issuedAtSeconds ?? Math.floor(Date.now() / 1000);
  const ttlDays = opts.ttlDays ?? DEFAULT_TTL_DAYS;
  const expiresAt = issuedAt + Math.round(ttlDays * 86_400);
  const payload = {
    plan,
    extra_features: extraFeatures,
    issued_at: issuedAt,
    expires_at: expiresAt,
    seats: opts.seats ?? 1,
    firm_name: opts.firmName ?? null,
    grace_period_days: opts.gracePeriodDays ?? GRACE_PERIOD_DAYS,
    machine_hash: opts.machineHash ?? null,
  };
  const payloadBytes = Buffer.from(JSON.stringify(payload), "utf8");
  const signature = sign(null, payloadBytes, privateKey);
  if (!verify(null, payloadBytes, publicKey, signature)) {
    throw new Error("mintLicense: signature self-check failed");
  }
  const binary = Buffer.concat([MAGIC, signature, payloadBytes]);
  return {
    licenseKey: binary.toString("base64"),
    publicKeySpkiB64: publicKey.export({ type: "spki", format: "der" }).toString("base64"),
    issuedAt,
    expiresAt,
    payload,
  };
}

const USAGE = `Usage: LICENSE_PRIVATE_KEY_B64=… node scripts/mint-license.mjs [options]

Options:
  --plan <id>           community | pro | team | enterprise_api (default: pro)
  --partner             Preset for a project partner: team plan, all features,
                        3650-day default TTL. Requires --firm.
  --firm <name>         Firm / partner display name embedded in the licence
  --seats <n>           Informational seat count (default: 1)
  --ttl-days <n>        Validity in days (default: 35; partner preset: 3650)
  --all-features        Add every paid feature id to extra_features
  --machine-hash <hex>  Pin the licence to one machine fingerprint hash
  --dev-ephemeral       Generate a throwaway keypair (local tests only)
  -h, --help            Show this help

The licence key is printed to stdout; status goes to stderr.
The signing key is never printed.`;

function runCli() {
  const { values } = parseArgs({
    options: {
      plan: { type: "string" },
      partner: { type: "boolean", default: false },
      firm: { type: "string" },
      seats: { type: "string" },
      "ttl-days": { type: "string" },
      "all-features": { type: "boolean", default: false },
      "machine-hash": { type: "string" },
      "dev-ephemeral": { type: "boolean", default: false },
      help: { type: "boolean", short: "h", default: false },
    },
    allowPositionals: false,
  });
  if (values.help) {
    console.error(USAGE);
    return;
  }
  if (values.partner && !values.firm) {
    throw new Error("--partner requires --firm so the licence carries the partner identity.");
  }
  const plan = values.plan ?? (values.partner ? "team" : "pro");
  const seats = values.seats === undefined ? 1 : Number(values.seats);
  if (!Number.isInteger(seats) || seats < 1) {
    throw new Error("--seats must be a positive integer.");
  }
  const ttlDays =
    values["ttl-days"] === undefined
      ? values.partner
        ? PARTNER_TTL_DAYS
        : DEFAULT_TTL_DAYS
      : Number(values["ttl-days"]);
  if (!Number.isInteger(ttlDays) || ttlDays < 1) {
    throw new Error("--ttl-days must be a positive integer.");
  }
  const extraFeatures =
    values.partner || values["all-features"] ? [...FEATURE_IDS] : [];
  const minted = mintLicense({
    plan,
    extraFeatures,
    seats,
    firmName: values.firm ?? null,
    ttlDays,
    machineHash: values["machine-hash"] ?? null,
    allowEphemeral: values["dev-ephemeral"],
  });
  console.log(minted.licenseKey);
  const expires = new Date(minted.expiresAt * 1000).toISOString().slice(0, 10);
  console.error(
    `Minted RDM-LIC2 key: plan=${minted.payload.plan}, firm=${minted.payload.firm_name ?? "—"}, seats=${minted.payload.seats}, expires=${expires}, features=${minted.payload.extra_features.length}.`,
  );
  if (values["dev-ephemeral"]) {
    console.error(`DEV_PUBLIC_KEY_B64=${minted.publicKeySpkiB64}`);
  }
}

if (import.meta.url === "file://" + process.argv[1]) {
  try {
    runCli();
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
