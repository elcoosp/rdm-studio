import LZString from "lz-string";
import * as v from "valibot";
import { ProjectFileSchema, type ProjectFileInput } from "@/schemas/project.schema";

/**
 * Compressed URL sharing of `.rdm` projects (lz-string) — the payload is
 * Valibot-validated before it ever reaches the solver (zero-trust inputs).
 *
 * M14.0 (Zero-Bytes-Cloud): share links encode the project in the URL
 * HASH FRAGMENT (`#p=<lz-string>`) — fragments are never sent to HTTP
 * servers / CDNs — while legacy `?p=` query links stay readable.
 */
export function encodeProject(project: unknown): string {
  return LZString.compressToEncodedURIComponent(JSON.stringify(project));
}

export function decodeProject(payload: string): unknown {
  const json = LZString.decompressFromEncodedURIComponent(payload);
  if (json === null) {
    return null;
  }
  return JSON.parse(json) as unknown;
}

export function parseProject(
  payload: string,
): { ok: true; project: ProjectFileInput } | { ok: false; error: string } {
  const candidate = decodeProject(payload);
  const result = v.safeParse(ProjectFileSchema, candidate);
  if (result.success) {
    return { ok: true, project: result.output };
  }
  return {
    ok: false,
    error: result.issues
      .map((i) => `${i.path?.map((p) => p.key).join(".")} :: ${i.message}`)
      .join("; "),
  };
}

/**
 * M14.0: canonical share URL — the compressed project lives in the hash
 * fragment (`<origin><path>#p=<lz-string>`), never transmitted to any
 * server (browsers strip the fragment from HTTP requests entirely).
 */
export function buildShareUrl(project: unknown, path = "/"): string {
  return `${window.location.origin}${path}#p=${encodeProject(project)}`;
}

/**
 * M14.0: reads the shared payload from `location.hash` (`#p=…`) with a
 * backwards-compatible fallback on the legacy `?p=` query parameter.
 * Returns `null` when neither carries a payload.
 */
export function readSharedPayload(hash: string, search: string): string | null {
  const fromHash = /(?:^|[#&])p=([^&]+)/.exec(hash)?.[1];
  if (fromHash !== undefined && fromHash.length > 0) {
    return fromHash;
  }
  // Raw regex extraction (NOT URLSearchParams): the lz-string alphabet
  // contains `+`, which URLSearchParams would decode into a space and
  // corrupt the payload.
  const fromQuery = /(?:^|[?&])p=([^&]+)/.exec(search)?.[1];
  return fromQuery !== undefined && fromQuery.length > 0 ? fromQuery : null;
}

/**
 * M14.0: strips the shared payload from the address bar (`#p=` fragment,
 * legacy `?p=` query) without a history entry — the fragment never
 * reaches the network, and the query variant must not be re-shared.
 */
export function stripSharedPayload(hash: string, search: string): void {
  if (/(?:^|[#&])p=/.test(hash)) {
    const cleaned = hash.replace(/([#&])p=[^&]+/, "$1").replace(/[#&]+$/, "");
    history.replaceState(null, "", `${location.pathname}${search}${cleaned}`);
    return;
  }
  if (/(?:^|[?&])p=/.test(search)) {
    const query = search
      .replace(/([?&])p=[^&]+/, "$1")
      .replace(/\?&/, "?")
      .replace(/[?&]+$/, "");
    history.replaceState(null, "", `${location.pathname}${query}${hash}`);
  }
}
