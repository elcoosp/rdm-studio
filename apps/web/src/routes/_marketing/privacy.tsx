import { createFileRoute, Link } from "@tanstack/react-router";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { BRAND } from "@rdm-studio/ui/brand";

const brandName = BRAND.name;

export const Route = createFileRoute("/_marketing/privacy")({
  staticData: { surface: "marketing" },
  component: PrivacyPage,
});

/**
 * `/privacy` (M18.31): the in-app + web privacy page. Every statement
 * printed here maps to an automated proof in the repository (see the
 * "Preuve automatisée" table):
 *
 * - `node apps/web/scripts/egress-lint.mjs apps/web/dist` — static audit
 *   of every shipped asset (JS, WASM, HTML, fonts, icons): zero remote
 *   URL scheme, zero analytics/tracking SDK, zero font/icon CDN;
 * - the CI job `desktop-zero-egress` in
 *   `.github/workflows/desktop-release.yml` — the packaged desktop binary
 *   runs under `unshare -n` (no network namespace) while `strace -f -e
 *   trace=connect` records every socket attempt (expected: none).
 */

const PROOF_TESTS = [
  {
    id: "egress-lint",
    label: t`Audit statique des livrables`,
    what: t`Aucune URL distante dans les JS/WASM/HTML/polices/icônes livrées`,
    test: "node apps/web/scripts/egress-lint.mjs apps/web/dist",
  },
  {
    id: "unshare-strace",
    label: t`Interdiction réseau au niveau du noyau`,
    what: t`Le binaire de bureau démarre sans namespace réseau et n'ouvre aucune connexion`,
    test: "CI : unshare -n + strace -f -e trace=connect (desktop-release.yml)",
  },
  {
    id: "csp",
    label: t`Content-Security-Policy sans remote`,
    what: t`CSP web sans connect-src distant ; CSP Tauri en allowlist stricte`,
    test: "vite.config.ts (headers) + tauri.conf.json (security.csp)",
  },
  {
    id: "telemetry",
    label: t`Zéro télémétrie`,
    what: t`Aucun SDK d'analytics, aucun rapport de crash automatique`,
    test: t`Crash logs écrits localement uniquement (M18.38) + audit egress-lint`,
  },
  {
    id: "updates",
    label: t`Mises à jour hors ligne`,
    what: t`Manifeste de mise à jour signé à importer manuellement, jamais consulté automatiquement`,
    test: "crates/rdm-desktop-core/src/updates.rs (aucun client HTTP)",
  },
] as const;

function PrivacyPage() {
  const sections = [
    { id: "garanties", label: t`Garanties zéro fuite` },
    { id: "csp", label: t`CSP & isolation` },
    { id: "verification", label: t`Vérification par un service informatique` },
    { id: "preuve", label: t`Preuve automatisée` },
  ] as const;
  return (
    <div className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
      <div className="grid gap-8 md:grid-cols-[220px_1fr]">
        <nav
          className="top-20 hidden self-start md:sticky md:block"
          aria-label={t`Sections confidentialité`}
        >
          <p className="font-data mb-2 text-[11px] text-ink-muted">
            <Trans>Sur cette page</Trans>
          </p>
          <ul className="space-y-1">
            {sections.map((section) => (
              <li key={section.id}>
                <a
                  href={`#${section.id}`}
                  className="block rounded px-2 py-1 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
                >
                  {section.label}
                </a>
              </li>
            ))}
          </ul>
          <Link
            to="/legal"
            className="mt-4 block rounded px-2 py-1 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
          >
            <Trans>Mentions légales (LCEN)</Trans>
          </Link>
        </nav>

        <article className="min-w-0 max-w-[75ch]">
          <p className="font-data text-[11px] text-ink-muted">
            <Trans>Confidentialité</Trans>
          </p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight text-ink-primary">
            <Trans>Aucune donnée ne quitte cette machine</Trans>
          </h1>
          <p className="mt-4 text-[15px] leading-relaxed text-ink-secondary">
            <Trans>
              {brandName} est une station de calcul <strong>100 % locale</strong>. Le modèle
              structurel, les résultats, les notes de revue, les fichiers chiffrés et les journaux
              de crash restent sur votre disque. Il n'existe <strong>aucun serveur</strong>, aucun
              compte, aucune télémétrie et aucun canal réseau sortant dans le produit.
            </Trans>
          </p>

          <h2 id="garanties" className="mt-10 text-xl font-semibold text-ink-primary">
            <Trans>Garanties zéro fuite</Trans>
          </h2>
          <ul className="mt-3 list-disc space-y-2 pl-5 text-[14px] leading-relaxed text-ink-secondary">
            <li>
              <Trans>
                <strong>Aucun appel réseau :</strong> le moteur de calcul, les vérifications
                Eurocode et l'interface s'exécutent intégralement dans votre navigateur ou dans
                l'application de bureau. Aucune fonction ne construit d'URL distante.
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Fichiers locaux uniquement :</strong> les projets <code>.rdm</code>, les
                conteneurs chiffrés <code>.rdmx</code>, les revues <code>.rdmreview</code> et les
                instantanés de partage <code>.rdmshare</code> sont écrits et lus par vous, sur votre
                poste.
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Journalisation de crash locale :</strong> en cas d'incident, un rapport
                sanitisé est écrit dans le dossier de données de l'application (
                <code>crash-logs/</code>) ; il n'est <strong>jamais</strong> envoyé automatiquement
                — c'est vous qui décidez de le joindre à un ticket.
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Mises à jour manuelles :</strong> l'application de bureau vérifie un
                manifeste signé <em>que vous importez</em>. Aucun client HTTP ne sonde un serveur de
                mise à jour.
              </Trans>
            </li>
          </ul>

          <h2 id="csp" className="mt-10 text-xl font-semibold text-ink-primary">
            <Trans>CSP &amp; isolation</Trans>
          </h2>
          <p className="mt-3 text-[15px] leading-relaxed text-ink-secondary">
            <Trans>
              La politique de sécurité du contenu de la web app n'autorise aucune destination{" "}
              <code>connect-src</code> distante ; celle de l'application de bureau (Tauri) est une
              allowlist stricte sans origine externe. Toutes les polices et icônes sont embarquées
              dans le bundle (aucune CDN), et le service worker ne met en cache que les ressources
              locales de l'origine propre.
            </Trans>
          </p>

          <h2 id="verification" className="mt-10 text-xl font-semibold text-ink-primary">
            <Trans>Vérification par un service informatique</Trans>
          </h2>
          <p className="mt-3 text-[15px] leading-relaxed text-ink-secondary">
            <Trans>
              Un département IT peut vérifier chaque affirmation sans lire le code source :
            </Trans>
          </p>
          <ul className="mt-3 list-disc space-y-2 pl-5 text-[14px] leading-relaxed text-ink-secondary">
            <li>
              <Trans>
                <strong>Pare-feu :</strong> bloquez en sortie tous les domaines pour les postes
                exécutant {brandName} — l'application fonctionne à l'identique hors ligne. Un poste{" "}
                <em>jamais connecté</em> installe et exécute l'application sans aucune erreur
                réseau.
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Capture de paquets :</strong> lancez{" "}
                <code>tcpdump -i any 'tcp or udp'</code> (ou Wireshark) pendant une session complète
                — modélisation, calcul, rapport, export, chiffrement : aucune trame à destination
                d'une adresse hors de la machine (hors résolution mDNS locale du poste).
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Sandbox réseau :</strong> exécutez le binaire de bureau dans un namespace
                sans réseau : <code>unshare -n ./rdm-studio</code> puis{" "}
                <code>strace -f -e trace=connect -o /tmp/rdm.strace</code> — le journal attendu ne
                contient <strong>aucun</strong> appel <code>connect()</code>. C'est exactement le
                job CI <code>desktop-zero-egress</code> exécuté à chaque release.
              </Trans>
            </li>
            <li>
              <Trans>
                <strong>Reproductibilité :</strong> les artefacts de bureau publiés sont
                reproductibles (<code>scripts/repro-check.sh</code>) et accompagnés d'un SBOM
                CycloneDX et d'un récapitulatif SHA256 — vous auditez l'exact binaire que vous
                exécutez.
              </Trans>
            </li>
          </ul>

          <h2 id="preuve" className="mt-10 text-xl font-semibold text-ink-primary">
            <Trans>Preuve automatisée</Trans>
          </h2>
          <p className="mt-3 text-[14px] leading-relaxed text-ink-secondary">
            <Trans>
              Chaque garantie ci-dessus est couverte par une vérification automatisée du dépôt :
            </Trans>
          </p>
          <div className="mt-4 overflow-x-auto">
            <table className="w-full border-collapse text-[13px]">
              <thead>
                <tr className="border-b border-hairline text-left">
                  <th className="py-2 pr-4 font-semibold text-ink-primary">
                    <Trans>Contrôle</Trans>
                  </th>
                  <th className="py-2 pr-4 font-semibold text-ink-primary">
                    <Trans>Affirmation couverte</Trans>
                  </th>
                  <th className="py-2 font-semibold text-ink-primary">
                    <Trans>Test</Trans>
                  </th>
                </tr>
              </thead>
              <tbody>
                {PROOF_TESTS.map((row) => (
                  <tr key={row.id} className="border-b border-hairline/60 align-top">
                    <td className="py-2 pr-4 font-medium text-ink-primary">{row.label}</td>
                    <td className="py-2 pr-4 text-ink-secondary">{row.what}</td>
                    <td className="py-2 font-mono text-[12px] text-ink-secondary">{row.test}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <p className="mt-10 text-[13px] text-ink-muted">
            <Trans>
              Questions juridiques : voir{" "}
              <Link to="/legal" className="text-accent hover:underline">
                Mentions légales (LCEN)
              </Link>{" "}
              et la politique RGPD associée.
            </Trans>
          </p>
        </article>
      </div>
    </div>
  );
}
