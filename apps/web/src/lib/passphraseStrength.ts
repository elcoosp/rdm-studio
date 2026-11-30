// M18.21 — passphrase strength heuristic (pure, UI-free so unit tests
// import it without the Lingui macro transform): entropy bits from
// length + character-class diversity, penalized for repeated/sequential
// patterns.

/**
 * Entropy-bits estimate. Bands: < 28 very weak, < 40 weak, < 60
 * acceptable, ≥ 60 strong. The meter is advisory — the hard requirement
 * is ≥ 12 characters (enforced by the dialog).
 */
export function passphraseStrengthBits(passphrase: string): number {
  if (passphrase.length === 0) {
    return 0;
  }
  let pool = 0;
  if (/[a-z]/.test(passphrase)) pool += 26;
  if (/[A-Z]/.test(passphrase)) pool += 26;
  if (/[0-9]/.test(passphrase)) pool += 10;
  if (/[^a-zA-Z0-9]/.test(passphrase)) pool += 33;
  let bits = passphrase.length * Math.log2(Math.max(pool, 2));
  // Penalize runs of the same character (aaa) and 4+ ascending sequences.
  const repeats = /(.)\1\1/.test(passphrase) ? 6 : 0;
  const sequences = /(0123|1234|2345|3456|4567|5678|6789|abcd|bcde|cdef|qwer|asdf)/i.test(
    passphrase,
  )
    ? 6
    : 0;
  bits -= repeats + sequences;
  return Math.max(0, Math.round(bits));
}

/** Strength band of an entropy estimate (the meter's label + color). */
export function strengthBand(
  bits: number,
): "empty" | "very-weak" | "weak" | "acceptable" | "strong" {
  if (bits <= 0) return "empty";
  if (bits < 28) return "very-weak";
  if (bits < 40) return "weak";
  if (bits < 60) return "acceptable";
  return "strong";
}
