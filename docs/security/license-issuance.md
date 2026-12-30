# Issuing a partner licence

The application's only paid-access mechanism is the offline Ed25519-signed
`RDM-LIC2` licence key. There is no paywall bypass or hidden flag: a partner
key is issued through the same signed pipeline used by Stripe subscriptions
and is verified offline by the same embedded vendor public key.

## What a partner licence grants

The `team` plan grants every feature in the capability matrix:

- `note_signable_export`, `custom_firm_branding`, `bim_interop_pro`
- `connections_ec3`, `second_order_p_delta`, `dynamics_seismic_ec8`
- `fire_design_ec3`, `geotech_foundations_ec7`, `section_optimizer`
- `shared_firm_libraries`

The partner preset also adds all ten feature ids to `extra_features`, so the
key continues to grant every feature even if the plan matrix is reorganised.

## Prerequisites

- The vendor signing key, stored in a secret manager as
  `LICENSE_PRIVATE_KEY_B64` (base64-encoded PKCS#8 DER or PEM Ed25519 key).
  It must never be committed, emailed, or placed in a shell profile.
- A checkout with `node` 22+ available.

The issuer validates that the signing key's public half matches one of the
trusted vendor keys in `DEFAULT_LICENSE_PUBLIC_KEYS_B64` shipped in
`apps/web/src/state/licenseStore.ts`. If the key does not match, the command
fails instead of producing a key the app cannot verify.

## Issue the key

```bash
LICENSE_PRIVATE_KEY_B64="$(op read op://rdm/production/LICENSE_PRIVATE_KEY_B64)" \
  node scripts/mint-license.mjs --partner --firm "Partner name" --seats 1
```

`--partner` expands to `--plan team --all-features --ttl-days 3650`. Override
the TTL or seats explicitly when the partnership agreement calls for it:

```bash
LICENSE_PRIVATE_KEY_B64="$(...)" node scripts/mint-license.mjs \
  --plan team --all-features --firm "Partner name" --seats 2 --ttl-days 365
```

The licence key is the only stdout output. Metadata (plan, firm, expiry,
feature count) goes to stderr so the key can be captured safely:

```bash
LICENSE_PRIVATE_KEY_B64="$(...)" node scripts/mint-license.mjs \
  --partner --firm "Partner name" > partner.rdmlic
```

`partner.rdmlic` is a bearer credential: send it over an encrypted channel
(shared vault, encrypted message, or in person) and delete the temporary
file afterward.

## Activation in the app

1. Open the entitlement drawer (or the upgrade sheet on any gated feature).
2. Choose **Activer une clé**.
3. Paste the base64 `RDM-LIC2` key.

Verification is fully offline. The app stores the key and claims under the
existing local `rdm-license` store. No cloud activation request is made.

## Security properties and operating limits

- **Key custody:** the private signing key stays in the secret manager. Only
  the vendor public key is embedded in shipped builds.
- **No backdoors:** the partner path uses the same `RDM-LIC2` format,
  signature check, clock-rollback guard, and optional machine binding as
  every paid key.
- **Revocation:** offline keys cannot be revoked instantly. Use a bounded
  TTL for normal subscriptions and for partner agreements where continued
  access should depend on an active relationship. If a key leaks, rotate the
  vendor keypair, rebuild the front-end with the new public key, and reissue
  all live licences. Use `--machine-hash` when binding to one desktop host.
- **Never commit generated keys.** `.gitignore` already excludes `.env*`; do
  not paste keys into issues, pull requests, or commit messages.
- **Never use a developer key in production.** `--dev-ephemeral` generates a
  throwaway keypair for local verification only and prints a matching
  `DEV_PUBLIC_KEY_B64`; production builds will reject that key.
