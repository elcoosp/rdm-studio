# Guide de migration v2 → v3 — `.rdm` schéma v3, arènes typées, API Patch

**Version cible : `v3.0.0` (release breaking).** Ce guide couvre la migration
d'un projet `.rdm` v2 (ou v1) vers le **schéma v3** et le passage de l'API
« projet JSON complet » à l'**API Patch réversible** du `ProjectHandle`.
La version anglaise suit.

---

## 1. Ce qui change

| Avant (v2) | Après (v3) |
| --- | --- |
| `PROJECT_FORMAT_VERSION = 2`, listes indicées (`nodes`, `beams`, …) adressées par id **implicite** (position) | `PROJECT_FORMAT_VERSION = 3`, **arènes typées** : `NodeId`, `MemberId`, `SurfaceId`, `LoadId` (u32, stables, jamais réutilisés) + `NextIds` |
| Pas de charnières plastiques déclarées | Arène `hinges` (`MemberHinge`) + `stages` (phases de construction, vide par défaut) |
| Le solveur reçoit le JSON complet à chaque appel | Le **`ProjectHandle`** (worker / desktop) parse **une fois** ; chaque édition = un **`Patch`** réversible (~ centaines d'octets), jamais le JSON complet après `open` |
| Undo/redo par snapshots du store | Undo/redo par **patchs inverses** (`apply ∘ inverse = identité`, proptest) |

## 2. Migration du fichier (automatique)

Ouvrir un v1/v2 avec `migrate_project_json` (wasm `migrate_project_json`,
desktop `migrate_project_json`) enchaîne **v1 → v2 → v3** de façon
idempotente :

1. **v1 → v2** : cas de charge canoniques EN 1990 (ψ0/ψ1/ψ2), groupes par
   désignation de section.
2. **v2 → v3** : allocation des arènes (`NextIds`), `hinges: []`,
   `stages: []`, ids stables écrits explicitement sur chaque nœud/membre/
   surface/charge.

Les étapes historiques sont **préservées** : chaque fichier golden de chaque
version historique migre et résout aux **mêmes résultats à 1e-12** (tests
golden en repo). Aucune action manuelle n'est requise pour un `.rdm` v2.

## 3. Arènes typées — règles d'usage

- Les ids sont **u32, stables, jamais réutilisés** : supprimer le membre 12
  puis en recréer un **n'alloue pas** 12 (l'allocateur continue à
  `next_beam_id`).
- Le hachage canonique (`canonical_hash`) est **indépendant des trous
  d'ids et de l'ordre des clés JSON** — deux fichiers équivalents hachent
  identiquement.
- Les tables de correspondance id → slot (`StructureIndex`) sont O(1).

## 4. L'API Patch (remplace « renvoyer le projet »)

Le vocabulaire est un enum serde taggé externe (JSON) — un patch = une
édition atomique :

```json
{ "MoveNode": { "node_id": 5, "position": [1.0, 2.0, 3.0] } }
{ "AddLoad": { "load_id": 0, "load": { … } } }
{ "SetMemberReleases": { "beam_id": 12, "releases_start": […], "releases_end": […] } }
```

Variantes : `AddNode`, `MoveNode`, `DeleteNode`, `AddMember`,
`SetMemberSection`, `SetMemberMaterial`, `SetMemberReleases`,
`DeleteMember`, `AddLoad` (`load_id 0` = id alloué par le handle),
`ReplaceLoad`, `DeleteLoad`, `AddSupport`, `DeleteSupport`, `AddSurface`,
`DeleteSurface`, `AddHinge`, `DeleteHinge`, `SetSettings`.

Garanties (M19.08/M19.09) : **validate-then-commit** atomique (30+ patchs
invalides rejetés sans mutation, erreurs typées `PatchError`), **exact
inverse** dans le `PatchOutcome`, tracking de fraîcheur par type
(`DirtyKind`: `geometry` / `loads` / `sections` / `supports` / …) qui
commande la réanalyse incrémentale (une édition de charge ne ré-assemble
**pas** K — prouvé par les compteurs `HandleStats`).

Côté web : le store émet les mêmes patchs via
`apps/web/src/wasmBridge/handlePatch.ts` (budget frontière **< 2 Ko** par
édition, testé) ; côté desktop : les commandes `handle_*` de
`rdm-desktop-core` sur le même registre — l'UI est transport-blind
(M18.06).

## 5. Check-list de migration

1. **Fichiers `.rdm`** : rien à faire (migration chaînée à l'ouverture).
2. **Scripts/outils externes** qui lisaient le v2 : mapper les index
   positionnels vers les ids explicites (`nodes[i].id`), lire
   `PROJECT_FORMAT_VERSION`.
3. **Intégrations API** : remplacer « POST projet complet » par
   `handle_open` + séquence de `Patch` + `query_*` ; exporter via
   `handle_export_json` (seul payload complet, à l'initiative de l'appelant).
4. **Undo/redo** : consommer `PatchOutcome.inverse` (ou re-synchroniser le
   handle sur le snapshot restauré, comme le store web).

---

# Migrating v2 → v3 — `.rdm` schema v3, typed arenas, Patch API

**Target release: `v3.0.0` (breaking).** This guide covers migrating a v2
(or v1) `.rdm` project to **schema v3** and moving from the "whole-project
JSON" API to the **reversible Patch API** of the `ProjectHandle`.

## 1. What changes

| Before (v2) | After (v3) |
| --- | --- |
| `PROJECT_FORMAT_VERSION = 2`, id-implicit positional lists | `PROJECT_FORMAT_VERSION = 3`, **typed arenas**: `NodeId`, `MemberId`, `SurfaceId`, `LoadId` (u32, stable, never reused) + `NextIds` |
| No declared plastic hinges | `hinges` arena (`MemberHinge`) + `stages` (construction stages, empty default) |
| The solver receives the full JSON per call | The **`ProjectHandle`** (worker / desktop) parses **once**; every edit is a **reversible `Patch`** (~ hundreds of bytes) — no whole-project JSON after `open` |
| Undo/redo via store snapshots | Undo/redo via **inverse patches** (`apply ∘ inverse = identity`, proptest) |

## 2. File migration (automatic)

Opening a v1/v2 file through `migrate_project_json` chains **v1 → v2 → v3**
idempotently: EN 1990 canonical load cases (v1→v2), arena allocation +
`hinges: []` + `stages: []` + explicit stable ids (v2→v3). Every historical
golden file migrates and solves to the **same results at 1e-12** — no manual
action is required for a v2 `.rdm`.

## 3. Typed arenas — usage rules

- Ids are **u32, stable, never reused**: deleting member 12 then creating a
  member does **not** hand out 12 again (`next_beam_id` moves forward).
- The canonical hash (`canonical_hash`) is **independent of id gaps and JSON
  key order**.
- Id → slot maps (`StructureIndex`) are O(1).

## 4. The Patch API

The vocabulary is a serde externally-tagged enum — one patch = one atomic
edit (see the JSON examples above). Variants: `AddNode`, `MoveNode`,
`DeleteNode`, `AddMember`, `SetMemberSection`, `SetMemberMaterial`,
`SetMemberReleases`, `DeleteMember`, `AddLoad` (`load_id 0` = allocate),
`ReplaceLoad`, `DeleteLoad`, `AddSupport`, `DeleteSupport`, `AddSurface`,
`DeleteSurface`, `AddHinge`, `DeleteHinge`, `SetSettings`.

Guarantees (M19.08/M19.09): atomic **validate-then-commit** (30+ invalid
patches rejected without mutation, typed `PatchError`), the **exact
inverse** in `PatchOutcome`, per-kind dirty tracking (`DirtyKind`) that
drives incremental reanalysis (a load edit does **not** re-assemble K —
pinned by `HandleStats` counters).

Web side: the store emits the same patches through
`apps/web/src/wasmBridge/handlePatch.ts` (boundary budget **< 2 KB** per
edit, test-pinned); desktop side: the `handle_*` commands of
`rdm-desktop-core` over the same registry — the UI is transport-blind.

## 5. Migration checklist

1. **`.rdm` files**: nothing to do (chained migration on open).
2. **External tooling** reading v2: map positional indexes to explicit ids
   (`nodes[i].id`), honor `PROJECT_FORMAT_VERSION`.
3. **API integrations**: replace "POST whole project" with `handle_open` +
   a sequence of `Patch` + `query_*`; export through `handle_export_json`
   (the only whole-project payload, caller-initiated).
4. **Undo/redo**: consume `PatchOutcome.inverse` (or re-sync the handle on
   the restored snapshot, like the web store does).
