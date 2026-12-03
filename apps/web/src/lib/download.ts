/**
 * Consolidated browser-download helpers (ARCHITECTURE.md §5): the single
 * source for blob / text / data-URL downloads — replaces the duplicated
 * `URL.createObjectURL + anchor.click()` patterns previously inlined in
 * `NoteExportPanel`, `EncryptProjectModal`, `ReviewPanel`, `ShareSnapshotModal`,
 * `FeedbackModal`, `csvExport`, `noteRequest`, and `report`.
 */

/** Trigger a browser download for raw bytes with the given filename + MIME. */
export function downloadBytes(filename: string, bytes: Uint8Array, mime: string): void {
  const blob = new Blob([bytes.buffer as ArrayBuffer], { type: mime });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}

/** Trigger a browser download for a text blob (default UTF-8 CSV MIME). */
export function downloadText(
  filename: string,
  text: string,
  mime = "text/csv;charset=utf-8",
): void {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}

/** Decode a `data:` URL into raw bytes (figure / firm-logo embedding). */
export async function dataUrlToBytes(dataUrl: string): Promise<Uint8Array> {
  const response = await fetch(dataUrl);
  return new Uint8Array(await response.arrayBuffer());
}
