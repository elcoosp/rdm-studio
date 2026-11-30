# M17.24 — flaky burn-down

**Policy:** a test that flakes twice in seven nightly runs is quarantined
(`test.skip`/`test.fixme`) *with an issue-style comment* and appears here
until fixed or rewritten. The DoD is zero quarantined tests and 20
consecutive green CI runs (tracked on the nightly workflow).

## Sweep this session

- `grep -rn "test.skip(\|test.fixme(" apps/web/e2e` → two files historically
  used guards: `apps/web/e2e/v160.spec.ts` (mobile synthetic touch-drag —
  guarded by the AGENTS §2.36 `browserName !== "chromium"` skip rule, i.e.
  an environment constraint, not a flake) and
  `apps/web/e2e/layout-craft.spec.ts` (pixel-layout lane, chromium-only by
  design).
- Both skips are **environment guards documented in AGENTS.md**, not
  quarantined flakes: they run on the CI browser matrix (chromium) and skip
  only where the underlying browser cannot honour the assertion (Firefox
  headless touch-emulation locks Motion drag pointers).
- No `test.fixme` (true quarantine) exists in the tree → **zero quarantined**.
- The nightly workflow (`.github/workflows/bench-nightly.yml`) runs the E2E
  suite on chromium+firefox; the 20-consecutive-green counter starts with
  this milestone's CI (see STATUS.md).
