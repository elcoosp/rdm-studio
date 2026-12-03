import { useEffect } from "react";
import { driver, type Driver } from "driver.js";
import { useLingui } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { useNavigate } from "@tanstack/react-router";
import "driver.js/dist/driver.css";
import "@rdm-studio/ui/tour.css";
import { trackProductEvent } from "@/lib/productTelemetry";
import { STEEL_GRADE_235 } from "@/lib/catalogDefaults";

const TOUR_DONE_KEY = "rdm-tour-done";

type Stage = {
  to: string;
  element: string;
  svg: string;
  title: string;
  description: string;
};

const TOUR_SVGS = {
  cadImport: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <line x1="24" y1="92" x2="284" y2="92" stroke="#CBD5E1" stroke-width="1" stroke-dasharray="3 3"/>
    <path pathLength="100" class="rdm-anim-draw" d="M58 92V44L154 22L250 44V92" stroke="#0F172A" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>
    <line class="rdm-anim-dash" x1="58" y1="44" x2="250" y2="44" stroke="#94A3B8" stroke-width="1"/>
    <line x1="154" y1="22" x2="154" y2="44" stroke="#1D4ED8" stroke-width="1.5"/>
    <circle cx="58" cy="92" r="3.5" fill="#FFFFFF" stroke="#0F172A" stroke-width="2"/>
    <circle cx="250" cy="92" r="3.5" fill="#FFFFFF" stroke="#0F172A" stroke-width="2"/>
    <circle cx="58" cy="44" r="3.5" fill="#1D4ED8"/>
    <circle class="rdm-anim-pulse" cx="154" cy="22" r="4" fill="#1D4ED8"/>
    <circle cx="250" cy="44" r="3.5" fill="#1D4ED8"/>
    <path d="M58 14H250" stroke="#1D4ED8" stroke-width="1"/>
    <line x1="58" y1="10" x2="58" y2="18" stroke="#1D4ED8" stroke-width="1.2"/>
    <line x1="250" y1="10" x2="250" y2="18" stroke="#1D4ED8" stroke-width="1.2"/>
    <text x="154" y="11" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9.5" font-weight="600">L = 12.00 m · DXF / STEP</text>
  </svg>`,
  viewportSnap: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <path d="M84 74L154 44L224 74L154 100Z" stroke="#CBD5E1" stroke-width="1" stroke-dasharray="3 3"/>
    <line x1="84" y1="74" x2="84" y2="30" stroke="#0F172A" stroke-width="2" stroke-linecap="round"/>
    <line x1="224" y1="74" x2="224" y2="30" stroke="#0F172A" stroke-width="2" stroke-linecap="round"/>
    <line x1="84" y1="30" x2="154" y2="14" stroke="#0F172A" stroke-width="2" stroke-linecap="round"/>
    <line x1="154" y1="14" x2="224" y2="30" stroke="#1D4ED8" stroke-width="2.2" stroke-linecap="round"/>
    <circle class="rdm-anim-pulse" cx="189" cy="22" r="9" stroke="#1D4ED8" stroke-width="1.2" stroke-dasharray="2.5 2"/>
    <circle cx="189" cy="22" r="3" fill="#1D4ED8"/>
    <path d="M36 86V64M36 86H58M36 86L23 95" stroke="#64748B" stroke-width="1.4" stroke-linecap="round"/>
    <text x="36" y="59" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="8.5" font-weight="700">Z</text>
    <text x="64" y="89" fill="#059669" font-family="ui-monospace, monospace" font-size="8.5" font-weight="700">X</text>
    <text x="16" y="99" fill="#D97706" font-family="ui-monospace, monospace" font-size="8.5" font-weight="700">Y</text>
    <text x="205" y="16" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9" font-weight="600">SNAP ½L</text>
  </svg>`,
  sectionsCatalog: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <path pathLength="100" class="rdm-anim-draw" d="M92 18H156V27H129V81H156V90H92V81H119V27H92V18Z" fill="#EFF6FF" stroke="#0F172A" stroke-width="2" stroke-linejoin="round"/>
    <line x1="76" y1="18" x2="76" y2="90" stroke="#1D4ED8" stroke-width="1.2"/>
    <text x="68" y="57" text-anchor="end" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9" font-weight="600">h=200</text>
    <line x1="92" y1="100" x2="156" y2="100" stroke="#1D4ED8" stroke-width="1.2"/>
    <text x="124" y="107" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="8.5" font-weight="600">b=100</text>
    <text x="178" y="34" fill="#0F172A" font-family="ui-monospace, monospace" font-size="10.5" font-weight="700">IPE 200 · ${STEEL_GRADE_235}JR</text>
    <text x="178" y="52" fill="#475569" font-family="ui-monospace, monospace" font-size="9">A  = 28.5 cm²</text>
    <text x="178" y="67" fill="#475569" font-family="ui-monospace, monospace" font-size="9">Iy = 1943 cm⁴</text>
    <text x="178" y="82" fill="#059669" font-family="ui-monospace, monospace" font-size="9" font-weight="600">22.4 kg/m · EN 10365</text>
  </svg>`,
  supportsRdm7: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <line x1="42" y1="36" x2="266" y2="36" stroke="#0F172A" stroke-width="2.4" stroke-linecap="round"/>
    <line x1="42" y1="20" x2="42" y2="54" stroke="#0F172A" stroke-width="2.4" stroke-linecap="round"/>
    <path d="M42 24L33 31M42 33L33 40M42 42L33 49M42 50L33 57" stroke="#64748B" stroke-width="1.3"/>
    <polygon points="154,38 143,56 165,56" fill="#EFF6FF" stroke="#1D4ED8" stroke-width="1.8" stroke-linejoin="round"/>
    <line x1="138" y1="56" x2="170" y2="56" stroke="#0F172A" stroke-width="1.8"/>
    <path class="rdm-anim-float" d="M266 38V44L259 47L273 52L259 57L273 62L266 65V71" stroke="#059669" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
    <line x1="254" y1="71" x2="278" y2="71" stroke="#0F172A" stroke-width="1.8"/>
    <text x="42" y="76" text-anchor="middle" fill="#0F172A" font-family="ui-monospace, monospace" font-size="8.5" font-weight="600">Encastré</text>
    <text x="154" y="76" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="8.5" font-weight="600">Articulé</text>
    <text x="266" y="86" text-anchor="middle" fill="#059669" font-family="ui-monospace, monospace" font-size="8.5" font-weight="600">kz (kN/m)</text>
    <text x="154" y="99" text-anchor="middle" fill="#059669" font-family="ui-monospace, monospace" font-size="9" font-weight="700">6 DDL · HYPERSTATIQUE (h = 2)</text>
  </svg>`,
  loadsEn1990: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <line x1="36" y1="68" x2="272" y2="68" stroke="#0F172A" stroke-width="2.4" stroke-linecap="round"/>
    <line x1="56" y1="26" x2="252" y2="26" stroke="#D97706" stroke-width="1.8"/>
    <path class="rdm-anim-float" d="M56 26V60M52 54L56 61L60 54M95 26V60M91 54L95 61L99 54M134 26V60M130 54L134 61L138 54M173 26V60M169 54L173 61L177 54M212 26V60M208 54L212 61L216 54M252 26V60M248 54L252 61L256 54" stroke="#D97706" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
    <polygon points="36,70 28,83 44,83" fill="#FFFFFF" stroke="#0F172A" stroke-width="1.6"/>
    <polygon points="272,70 264,83 280,83" fill="#FFFFFF" stroke="#0F172A" stroke-width="1.6"/>
    <text x="154" y="16" text-anchor="middle" fill="#D97706" font-family="ui-monospace, monospace" font-size="9.5" font-weight="700">1.35 G + 1.50 Q + 0.90 W (EN 1990)</text>
    <text x="154" y="99" text-anchor="middle" fill="#475569" font-family="ui-monospace, monospace" font-size="9">L = 6.00 m · qEd = 24.8 kN/m · ΣFz = -148.8 kN</text>
  </svg>`,
  resultsSectionCut: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <line x1="32" y1="30" x2="276" y2="30" stroke="#94A3B8" stroke-width="1.2" stroke-dasharray="4 3"/>
    <path pathLength="100" class="rdm-anim-draw" d="M32 30Q154 94 276 30" fill="#DBEAFE" fill-opacity="0.55" stroke="#1D4ED8" stroke-width="2.2"/>
    <line x1="154" y1="12" x2="154" y2="88" stroke="#059669" stroke-width="1.5" stroke-dasharray="3 2"/>
    <circle class="rdm-anim-pulse" cx="154" cy="62" r="4" fill="#059669"/>
    <text x="154" y="10" text-anchor="middle" fill="#059669" font-family="ui-monospace, monospace" font-size="8.5" font-weight="700">x = 0.50 L</text>
    <text x="154" y="101" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9.5" font-weight="700">My,max = 84.2 kN·m · Ratio EC3 = 68.4 %</text>
  </svg>`,
  settingsBenchmarks: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <circle class="rdm-anim-pulse" cx="76" cy="52" r="30" fill="#ECFDF5" stroke="#059669" stroke-width="2"/>
    <path pathLength="100" class="rdm-anim-draw" d="M63 52L72 61L90 43" stroke="#059669" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>
    <text x="122" y="34" fill="#0F172A" font-family="ui-monospace, monospace" font-size="11" font-weight="700">41 / 41 BENCHMARKS</text>
    <text x="122" y="52" fill="#059669" font-family="ui-monospace, monospace" font-size="9.5" font-weight="600">NF EN 1990 · EC3 · EC7 · EC8</text>
    <text x="122" y="69" fill="#475569" font-family="ui-monospace, monospace" font-size="9">6.10a/b · Timoshenko · P-Δ</text>
    <text x="122" y="85" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9" font-weight="600">Écart analytique &lt; 0.01 %</text>
  </svg>`,
  reportBim: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <path d="M68 14H126L142 30V94H68V14Z" fill="#FFFFFF" stroke="#0F172A" stroke-width="1.8" stroke-linejoin="round"/>
    <path d="M126 14V30H142" stroke="#0F172A" stroke-width="1.6" stroke-linejoin="round"/>
    <line x1="80" y1="36" x2="116" y2="36" stroke="#1D4ED8" stroke-width="2"/>
    <line x1="80" y1="48" x2="130" y2="48" stroke="#94A3B8" stroke-width="1.4"/>
    <line x1="80" y1="58" x2="124" y2="58" stroke="#94A3B8" stroke-width="1.4"/>
    <path pathLength="100" class="rdm-anim-draw" d="M80 78Q105 64 130 78" stroke="#1D4ED8" stroke-width="1.8" fill="none"/>
    <text x="162" y="34" fill="#0F172A" font-family="ui-monospace, monospace" font-size="10" font-weight="700">NOTE DE CALCUL A4</text>
    <text x="162" y="52" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="9" font-weight="600">PDF Vectoriel · .docx · CSV</text>
    <text x="162" y="68" fill="#475569" font-family="ui-monospace, monospace" font-size="9">IFC4 · SAF · HTML 3D</text>
    <text x="162" y="84" fill="#059669" font-family="ui-monospace, monospace" font-size="8.5" font-weight="600">SHA-256 · Prêt à signer</text>
  </svg>`,
  solverPdelta: `<svg width="308" height="108" viewBox="0 0 308 108" fill="none" aria-hidden="true">
    <rect class="rdm-anim-pulse" x="64" y="20" width="54" height="32" rx="6" fill="#EFF6FF" stroke="#1D4ED8" stroke-width="1.8"/>
    <rect x="130" y="20" width="54" height="32" rx="6" fill="#F8FAFC" stroke="#CBD5E1" stroke-width="1.4"/>
    <rect x="196" y="20" width="54" height="32" rx="6" fill="#F8FAFC" stroke="#CBD5E1" stroke-width="1.4"/>
    <text x="91" y="40" text-anchor="middle" fill="#1D4ED8" font-family="ui-monospace, monospace" font-size="13" font-weight="700">⌘K</text>
    <text x="157" y="40" text-anchor="middle" fill="#0F172A" font-family="ui-monospace, monospace" font-size="13" font-weight="700">⌘↵</text>
    <text x="223" y="40" text-anchor="middle" fill="#0F172A" font-family="ui-monospace, monospace" font-size="13" font-weight="700">⌘P</text>
    <text x="154" y="76" text-anchor="middle" fill="#0F172A" font-family="ui-monospace, monospace" font-size="10" font-weight="700">RUST / WASM · &lt; 20 ms</text>
    <text x="154" y="93" text-anchor="middle" fill="#059669" font-family="ui-monospace, monospace" font-size="9" font-weight="600">100 % Local-first · Hors-ligne</text>
  </svg>`,
} as const;
function buildStages(): Stage[] {
  return [
    {
      to: "/geometry",
      element: '#rdm-logo, [data-testid="project-title"]',
      svg: TOUR_SVGS.cadImport,
      title: t`Projets & Modèles paramétriques`,
      description: t`Ouvrez la galerie, chargez un modèle type ou importez une CAO .dxf / .step / .igs — le titre du projet est éditable en place (Entrée pour enregistrer).`,
    },
    {
      to: "/geometry",
      element: '[data-testid="viewport-canvas"]',
      svg: TOUR_SVGS.viewportSnap,
      title: t`Scène 3D métrologique`,
      description: t`Orbite librement, basculez les vues Iso / XY / XZ / YZ, profitez de l'accrochage aimanté sur nœuds et milieux — et clic droit sur une poutre pour le menu contextuel.`,
    },
    {
      to: "/geometry",
      element: '[data-testid="inspector-sheet"]',
      svg: TOUR_SVGS.sectionsCatalog,
      title: t`Bibliothèque normalisée EN 10365`,
      description: t`Recherche instantanée de profilés (IPE, HEA, CHS…), inerties Iy/Iz, relâchements et flambement ky/kz — chaque ligne affiche sa masse kg/m et sa hauteur h.`,
    },
    {
      to: "/supports",
      element: '[data-testid="inspector-sheet"]',
      svg: TOUR_SVGS.supportsRdm7,
      title: t`Conditions aux limites RDM 7`,
      description: t`15 liaisons normalisées, matrice 6 DDL et contrôle d'isostaticité en temps réel — appuis élastiques kx..krz inclus.`,
    },
    {
      to: "/loads",
      element: '[data-testid="inspector-sheet"]',
      svg: TOUR_SVGS.loadsEn1990,
      title: t`Actions & Combinaisons EN 1990`,
      description: t`Cas G / Q / W / S / Acc, générateurs EN 1991 (imposée, neige, vent, ΔT) et résultante globale en direct.`,
    },
    {
      to: "/results",
      element: '[data-testid="kpi-strip"]',
      svg: TOUR_SVGS.resultsSectionCut,
      title: t`Calcul 3D & Vérification Eurocode 3`,
      description: t`Déformée amplifiée, diagnostic de flambement/déversement, coupe 2D σvM, curseur x ∈ [0, L] à crans aimantés et diagrammes synchronisés.`,
    },
    {
      to: "/results",
      element: '[aria-label="Réglages"]',
      svg: TOUR_SVGS.settingsBenchmarks,
      title: t`Réglages normatifs & 41 benchmarks`,
      description: t`Annexe nationale (FR / BE / DE / UK / EN), méthode EN 1990 6.10 ou 6.10a/b, cisaillement Timoshenko, P-Δ second ordre — et la suite de validation 41 / 41 benchmarks analytiques vérifie le solveur.`,
    },
    {
      to: "/report",
      element: ".print-sheet",
      svg: TOUR_SVGS.reportBim,
      title: t`Note de calcul A4 & Exports`,
      description: t`PDF vectoriel Takumi, .docx structuré, CSV Excel, maquette 3D HTML autonome, BIM IFC4 / SAF et empreinte SHA-256.`,
    },
    {
      to: "/geometry",
      element: "#rdm-cmdk",
      svg: TOUR_SVGS.solverPdelta,
      title: t`Productivité clavier ⌘K`,
      description: t`Palette de commandes contextuelle, ⌘Entrée pour calculer, ⌘P pour le rapport, Alt pour les raccourcis — tout tourne en moins de 20 ms, hors-ligne.`,
    },
  ];
}
export function OnboardingTour(): null {
  const navigate = useNavigate();
  const { i18n } = useLingui();
  void i18n.locale;
  useEffect(() => {
      let driverInstance: Driver | null = null;
      let index = 0;
      let cancelled = false;
      const go = (stage: Stage, done: () => void) => {
        const pathname = window.location.pathname;
        if (pathname !== stage.to) {
          void navigate({ to: stage.to });
          window.setTimeout(done, 150);
        } else {
          done();
        }
      };
      const start = () => {
        const stages = buildStages();
        index = 0;
        void trackProductEvent("tour_started");
        driverInstance = driver({
            popoverClass: "driver-popover-rdm",
            showProgress: true,
            allowClose: true,
            overlayOpacity: 0.55,
            nextBtnText: t`Suivant`,
            prevBtnText: t`Précédent`,
            doneBtnText: t`Terminer`,
            progressText: "{{current}} / 9",
            onDestroyed: () => {
              localStorage.setItem(TOUR_DONE_KEY, "1");
              if (index >= stages.length - 1) {
                void trackProductEvent("tour_completed");
              } else {
                void trackProductEvent("tour_skipped");
              }
            },
            steps: stages.map((stage) => ({
                  element: stage.element,
                  popover: {
                    title: `${stage.title}`,
                    description: `<div class="rdm-tour-illustration" aria-hidden="true"></div>${stage.description}`,
            onPopoverRender: (popover) => { const slot = popover.wrapper.querySelector(".rdm-tour-illustration"); if (slot) slot.innerHTML = stage.svg; },
                    onNextClick: () => {
                      index += 1;
                      const next = stages[index];
                      if (next === undefined) {
                        driverInstance?.destroy();
                        document.querySelector(".driver-popover-rdm")?.remove();
                        return;
                      }
                      go(next, () => driverInstance?.moveNext());
                    },
                    onPrevClick: () => {
                      index = Math.max(0, index - 1);
                      go(stages[index] ?? stage, () => driverInstance?.movePrevious());
                    },
                  },
            })),
        });
        const first = stages[0];
        if (first !== undefined) {
          go(first, () => {
              if (!cancelled) {
                driverInstance?.drive();
              }
          });
        }
      };
      const shouldAutoStart = (): boolean => {
        if (localStorage.getItem(TOUR_DONE_KEY) === "1") {
          return false;
        }
        if (window.location.search.includes("?p=")) {
          return false;
        }
        if (navigator.webdriver === true) {
          return false;
        }
        return true;
      };
      const onStartEvent = () => start();
      window.addEventListener("rdm-start-tour", onStartEvent);
      if (shouldAutoStart()) {
        window.setTimeout(() => {
            if (!cancelled) {
              start();
            }
          }, 400);
      }
      return () => {
        cancelled = true;
        window.removeEventListener("rdm-start-tour", onStartEvent);
        driverInstance?.destroy();
      };
    }, [navigate]);
  return null;
}
