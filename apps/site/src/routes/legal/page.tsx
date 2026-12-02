import { I18nProvider, Trans } from "@lingui/react";
import { i18n as siteI18n } from "../../i18n/i18n";
import { i18n } from "@lingui/core";
import type { ReactNode } from "react";
import { FileText, ScrollText, ShieldCheck, TriangleAlert } from "lucide-react";
import { docsHref } from "../../lib/env";
import { currentSiteLocale } from "../../i18n/i18n";
import { sectionHash, type SiteLocale } from "../../lib/i18nRoutes";

/**
 * `/legal` (v3.1.0) — Mentions légales (LCEN), CGU/CGV, Politique de
 * Confidentialité RGPD (100 % local — aucune donnée envoyée sur un serveur)
 * et Clause de Responsabilité Technique Ingénieur.
 *
 * v3.1.0 — jumpable Table of Contents (responsive: a sticky sidebar on
 * desktop and a horizontal scroll pill row on mobile, both preserving the
 * exact `sectionHash(...)` anchors `#editeur`, `#cgu`, `#rgpd`,
 * `#responsabilite`) and structured Swiss Metrology cards per legal block
 * (icon badge + clause pill). Every Lingui call uses static `id`/`message`
 * literals so `lingui extract` can harvest them.
 */

/** The 4 legal sections (subset of `SectionHashKey`). */
type LegalSectionKey = "notices" | "terms" | "privacy" | "liability";

type Icon = React.ComponentType<{ size?: number }>;

const SECTION_META: { key: LegalSectionKey; icon: Icon }[] = [
  { key: "notices", icon: FileText },
  { key: "terms", icon: ScrollText },
  { key: "privacy", icon: ShieldCheck },
  { key: "liability", icon: TriangleAlert },
];

function navLabel(key: LegalSectionKey): string {
  switch (key) {
    case "notices":
      return i18n._({ id: "site.legal.nav.editeur", message: "Mentions légales (LCEN)" });
    case "terms":
      return i18n._({ id: "site.legal.nav.cgu", message: "CGU & CGV" });
    case "privacy":
      return i18n._({ id: "site.legal.nav.rgpd", message: "Confidentialité RGPD" });
    case "liability":
      return i18n._({ id: "site.legal.nav.liability", message: "Responsabilité de l'ingénieur" });
  }
}

function clauseLabel(key: LegalSectionKey): string {
  switch (key) {
    case "notices":
      return i18n._({ id: "site.legal.clause.notices", message: "LCEN art. 6 III 1°" });
    case "terms":
      return i18n._({ id: "site.legal.clause.terms", message: "Conditions d'utilisation & de vente" });
    case "privacy":
      return i18n._({ id: "site.legal.clause.privacy", message: "RGPD · 0 octet cloud" });
    case "liability":
      return i18n._({ id: "site.legal.clause.liability", message: "Responsabilité de l'ingénieur" });
  }
}

function sectionTitle(key: LegalSectionKey): ReactNode {
  switch (key) {
    case "notices":
      return <Trans id="site.legal.editeur.title" message="Mentions légales (LCEN)" />;
    case "terms":
      return <Trans id="site.legal.cgu.title" message="Conditions Générales d'Utilisation & de Vente" />;
    case "privacy":
      return <Trans id="site.legal.rgpd.title" message="Politique de Confidentialité RGPD" />;
    case "liability":
      return <Trans id="site.legal.liability.title" message="Clause de Responsabilité Technique Ingénieur" />;
  }
}

export default function LegalPage(): React.ReactElement {
  const locale: SiteLocale = currentSiteLocale();
  const home = locale === "fr" ? "/" : `/${locale}`;
  const nav = SECTION_META.map((s) => ({ id: sectionHash(s.key), label: navLabel(s.key) }));
  return (
    <I18nProvider i18n={siteI18n}>
      <div className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <div className="grid gap-8 md:grid-cols-[220px_1fr]">
          {/* Desktop sticky ToC (anchor-synced with the footer links). */}
          <nav
            className="top-20 hidden self-start md:sticky md:block"
            aria-label={i18n._({ id: "site.legal.nav.aria", message: "Sections légales" })}
          >
            <p className="font-data mb-2 text-[11px] text-ink-muted">
              <Trans id="site.legal.nav.title" message="Sur cette page" />
            </p>
            <ul className="space-y-1">
              {nav.map((section) => (
                <li key={section.id}>
                  <a
                    href={`#${section.id}`}
                    onClick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      window.history.replaceState(null, "", `#${section.id}`);
                      document.getElementById(section.id)?.scrollIntoView({ behavior: "smooth" });
                    }}
                    className="block rounded px-2 py-1 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
                  >
                    {section.label}
                  </a>
                </li>
              ))}
            </ul>
            <a href={home} onClick={(e) => { e.preventDefault(); e.stopPropagation(); window.location.assign(home); }} className="mt-4 block rounded px-2 py-1 text-[13px] text-accent hover:bg-accent-tint">
              <Trans id="site.legal.nav.backHome" message="← Retour à l'accueil" />
            </a>
            <a
              href={docsHref("/")}
              target="_blank"
              rel="noreferrer"
              className="mt-1 block rounded px-2 py-1 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.docs" message="Documentation" /> <span aria-hidden>↗</span>
            </a>
          </nav>

          <div className="max-w-[72ch] space-y-8">
            <header className="rounded-lg border border-hairline bg-panel p-5 sm:p-6">
              <span className="font-data inline-flex items-center rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
                <Trans id="site.legal.eyebrow" message="Cadre juridique · local-first" />
              </span>
              <h1 className="text-balance mt-3 text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
                <Trans id="site.legal.h1" message="Informations légales & confidentialité" />
              </h1>
              <p className="mt-2 text-[14px] leading-6 text-ink-secondary">
                <Trans
                  id="site.legal.intro"
                  message="RDM Studio est un logiciel d'ingénierie local-first : cette page décrit le cadre juridique de son édition unique, gratuite et open source, et la manière dont vos données de calcul — qui ne quittent jamais votre poste — sont traitées."
                />
              </p>
            </header>

            {/* Mobile jumpable ToC — horizontal scroll pills (hidden on desktop). */}
            <nav
              className="-mx-4 flex gap-2 overflow-x-auto px-4 pb-1 md:hidden"
              aria-label={i18n._({ id: "site.legal.nav.aria", message: "Sections légales" })}
            >
              {nav.map((section) => (
                <a
                  key={section.id}
                  href={`#${section.id}`}
                  onClick={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    window.history.replaceState(null, "", `#${section.id}`);
                    document.getElementById(section.id)?.scrollIntoView({ behavior: "smooth" });
                  }}
                  className="font-data shrink-0 rounded-sm border border-hairline bg-panel px-2.5 py-1.5 text-[12px] font-medium text-ink-secondary hover:border-accent hover:text-accent"
                >
                  {section.label}
                </a>
              ))}
            </nav>

            {/* Mentions légales (LCEN art. 6 III 1°). */}
            <LegalCard sectionKey="notices">
              <p>
                <Trans
                  id="site.legal.editeur.p1"
                  message="Ce site et le logiciel RDM Studio sont édités dans le cadre d'un projet open source. Le logiciel est gratuit et libre : il n'y a ni boutique, ni vente, ni abonnement. Les coordonnées complètes de l'éditeur — raison sociale, siège, numéro d'immatriculation et adresse de courrier électronique — seront publiées sur la présente page dès la création de la structure éditrice, conformément à l'article 6 III 1° de la LCEN."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.editeur.p2"
                  message="Directeur de la publication : le responsable éditorial du projet RDM Studio. Hébergeur du site et de la documentation : l'hébergeur statique du projet, dont les coordonnées seront publiées à la même date. Le logiciel lui-même, une fois installé comme PWA, s'exécute intégralement sur votre poste et n'est plus hébergé par qui que ce soit."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.editeur.p3"
                  message="Signalement d'un contenu illicite : un courrier électronique de contact sera publié sur la présente page ; les demandes reçoivent une réponse dans un délai raisonnable conformément à la LCEN."
                />
              </p>
            </LegalCard>

            {/* CGU / CGV. */}
            <LegalCard sectionKey="terms">
              <p>
                <Trans
                  id="site.legal.cgu.p1"
                  message="Licence d'utilisation. RDM Studio est un logiciel libre, fourni gratuitement — pour un usage professionnel ou pédagogique — sous les termes de sa licence open source. L'édition Open Source est complète, gratuite à vie, sans compte et sans aucun bridage des calculs. Seule l'option Branding Bureau d'Études (29 €/mois, sans engagement) personnalise le logo et le cartouche de vos résultats, notes PDF A4 et rapports .docx."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.cgu.p2"
                  message="Vente. Le moteur de calcul étant 100 % gratuit, aucun paiement n'est requis pour calculer. L'option Branding Bureau d'Études (29 €/mois) est souscrite en ligne sans engagement et résiliable à tout moment ; le droit de rétractation de 14 jours s'applique conformément à la loi."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.cgu.p4"
                  message="Facturation B2B & TVA. Les tarifs sont exprimés en euros hors taxes (HT), majorés de la TVA applicable ou soumis à l'autoliquidation intracommunautaire pour les bureaux d'études assujettis disposant d'un numéro de TVA valide (article L. 221-3 du Code de la consommation)."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.cgu.p3"
                  message="Disponibilité. Le service étant local-first, aucune disponibilité serveur n'est requise pour calculer : les mises à jour, la documentation et le support sont les seuls services en ligne. L'éditeur s'engage à publier chaque version avec son journal de modifications et ses 49 benchmarks de validation."
                />
              </p>
            </LegalCard>

            {/* RGPD — the zero-cloud stance IS the policy. */}
            <LegalCard sectionKey="privacy">
              <p>
                <Trans
                  id="site.legal.rgpd.p1"
                  message="Aucune donnée envoyée sur un serveur. Vos modèles, sections, charges, résultats et notes de calcul sont traités et stockés exclusivement dans votre navigateur (IndexedDB, localStorage). RDM Studio ne comporte aucun outil de mesure télémétrique, aucun traceur tiers et aucun transfert vers un pays tiers : le responsable de traitement de vos données d'ingénierie, c'est vous."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.rgpd.p2"
                  message="Données traitées localement : le projet courant (géométrie, profilés, charges, résultats), vos préférences d'affichage (perspective, calques, accrochage — conservées dans l'URL), votre préférence de langue et, si vous les saisissez, les métadonnées de branding de la couverture de rapport. Effacer les données du navigateur efface définitivement l'ensemble — aucune copie existe ailleurs."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.rgpd.p3"
                  message="Partage par URL : si vous utilisez le lien de partage, le modèle est compressé dans l'URL elle-même. Ne transmettez ce lien qu'aux destinataires visés ; il ne transite par aucun serveur de RDM Studio, mais il figure dans l'historique de votre navigateur et celui de vos correspondants."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.rgpd.p4"
                  message="Vos droits (accès, rectification, effacement, portabilité) s'exercent directement sur votre poste : export .rdm pour la portabilité, suppression du stockage local pour l'effacement. Pour toute question relative à cette page, les coordonnées de contact publiées aux mentions légales s'appliquent."
                />
              </p>
            </LegalCard>

            {/* Engineer responsibility clause. */}
            <LegalCard sectionKey="liability">
              <p>
                <Trans
                  id="site.legal.liability.p1"
                  message="RDM Studio est un outil d'aide au calcul : les hypothèses, le dimensionnement des sections, les charges introduites et l'interprétation des résultats relèvent de la responsabilité professionnelle de l'ingénieur qui signe la note de calcul. Le logiciel reproduit les formules des normes citées, y compris leurs limites d'application ; hors de ces limites (élancement excessif, assemblages non modélisés, effets dynamiques non couverts), le résultat doit être invalidé par une expertise."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.liability.p2"
                  message="Vérification croisée. Les 49 benchmarks analytiques embarqués vérifient le solveur à chaque version, et chaque note de calcul porte l'empreinte SHA-256 du modèle calculé. L'éditeur ne saurait être tenu responsable d'une utilisation hors du périmètre normatif, de données d'entrée erronées ou de l'omission des vérifications incombant au concepteur."
                />
              </p>
              <p>
                <Trans
                  id="site.legal.liability.p3"
                  message="Périmètre normatif & plafond. Le contrôle des paramètres d'Annexe Nationale (EN 1990 à EN 1998) incombe exclusivement à l'ingénieur signataire. La responsabilité financière cumulée de l'éditeur est plafonnée au montant hors taxes des redevances perçues au cours des douze (12) derniers mois."
                />
              </p>
            </LegalCard>

            <p className="font-data border-t border-hairline pt-4 text-[11px] text-ink-muted">
              <Trans id="site.legal.updated" message="Dernière mise à jour : novembre 2026 — v2.7.0." />
            </p>
          </div>
        </div>
      </div>
    </I18nProvider>
  );
}

/** A structured Swiss Metrology legal card — icon badge + clause pill header. */
function LegalCard({ sectionKey, children }: { sectionKey: LegalSectionKey; children: ReactNode }) {
  const meta = SECTION_META.find((s) => s.key === sectionKey);
  const Icon = meta ? meta.icon : FileText;
  return (
    <section id={sectionHash(sectionKey)} className="scroll-mt-20 rounded-lg border border-hairline bg-panel p-4 sm:p-5">
      <div className="flex items-center gap-3 border-b border-hairline pb-3">
        <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-sm bg-accent-tint text-accent">
          <Icon size={18} />
        </span>
        <div className="min-w-0">
          <span className="font-data block text-[10px] font-medium uppercase tracking-wider text-ink-muted">
            {clauseLabel(sectionKey)}
          </span>
          <h2 className="text-[18px] font-semibold leading-6 text-ink-primary">
            {sectionTitle(sectionKey)}
          </h2>
        </div>
      </div>
      <div className="mt-3 space-y-3 text-[14px] leading-6 text-ink-secondary">{children}</div>
    </section>
  );
}
