import { getStoredUtms } from "../lib/utm";
import { useState } from "react";
import { I18nProvider, Trans } from "@lingui/react";
import { Check, Download, FileCode2, Lock, Sparkles } from "lucide-react";
import {
  Button,
  Input,
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { activateSiteLocale, i18n } from "../i18n/i18n";
import { LEAD_MAGNET_ENDPOINT, studioTemplateHref } from "../lib/env";
import { trackLeadMagnetBundleDownloaded, trackLeadMagnetSubmitted } from "../lib/productTelemetry";
import type { SiteLocale } from "../lib/i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

const makeRdmProject = (
  name: string,
  nodes: { id: number; x: number; y: number; z: number }[],
  beams: { id: number; n1: number; n2: number; section_id: string; material_id: string }[],
  supports: {
    node_id: number;
    ux: boolean;
    uy: boolean;
    uz: boolean;
    rx: boolean;
    ry: boolean;
    rz: boolean;
  }[],
  loads: unknown[],
) => ({
  schema_version: "1.0",
  name,
  structure: {
    nodes,
    beams,
    supports,
    loads,
    self_weight_enabled: true,
    national_annex: "FR",
  },
});

const STARTER_BUNDLE = {
  kit: `${BRAND.name} Eurocode Starter Pack v2.7.0`,
  standards: [
    "EN 1990",
    "EN 1991-1-1 / 1-3 / 1-4",
    "EN 1993-1-1 / 1-8",
    "EN 1995-1-1",
    "EN 1997-1",
    "EN 1998-1",
  ],
  templates: [
    {
      slug: "portal-frame",
      name: "Portique industriel IPE 300 — ELU / ELS / Flambement",
      norm: "EN 1993-1-1 §6.3",
      project: makeRdmProject(
        "Portique industriel 18 m (EC3)",
        [
          { id: 1, x: 0, y: 0, z: 0 },
          { id: 2, x: 0, y: 0, z: 6 },
          { id: 3, x: 18, y: 0, z: 6 },
          { id: 4, x: 18, y: 0, z: 0 },
        ],
        [
          { id: 1, n1: 1, n2: 2, section_id: "HEA 200", material_id: "S235JR" },
          { id: 2, n1: 2, n2: 3, section_id: "IPE 300", material_id: "S235JR" },
          { id: 3, n1: 3, n2: 4, section_id: "HEA 200", material_id: "S235JR" },
        ],
        [
          { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true },
          { node_id: 4, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true },
        ],
        [
          { kind: "Distributed", beam_id: 2, case: "G", qx: 0, qy: 0, qz: -6000 },
          { kind: "Distributed", beam_id: 2, case: "Q", qx: 0, qy: 0, qz: -9000 },
        ],
      ),
    },
    {
      slug: "warren-truss",
      name: "Treillis Warren 12 m — Flèche & barres comprimées",
      norm: "EN 1993-1-1 §6.2",
      project: makeRdmProject(
        "Treillis Warren 12 m (EC3)",
        [
          { id: 1, x: 0, y: 0, z: 0 },
          { id: 2, x: 4, y: 0, z: 0 },
          { id: 3, x: 8, y: 0, z: 0 },
          { id: 4, x: 12, y: 0, z: 0 },
          { id: 5, x: 2, y: 0, z: 2 },
          { id: 6, x: 6, y: 0, z: 2 },
          { id: 7, x: 10, y: 0, z: 2 },
        ],
        [
          { id: 1, n1: 1, n2: 2, section_id: "HEA 160", material_id: "S235JR" },
          { id: 2, n1: 2, n2: 3, section_id: "HEA 160", material_id: "S235JR" },
          { id: 3, n1: 3, n2: 4, section_id: "HEA 160", material_id: "S235JR" },
          { id: 4, n1: 5, n2: 6, section_id: "HEA 160", material_id: "S235JR" },
          { id: 5, n1: 6, n2: 7, section_id: "HEA 160", material_id: "S235JR" },
          { id: 6, n1: 1, n2: 5, section_id: "CHS 114.3x4", material_id: "S235JR" },
          { id: 7, n1: 5, n2: 2, section_id: "CHS 114.3x4", material_id: "S235JR" },
          { id: 8, n1: 2, n2: 6, section_id: "CHS 114.3x4", material_id: "S235JR" },
          { id: 9, n1: 6, n2: 3, section_id: "CHS 114.3x4", material_id: "S235JR" },
          { id: 10, n1: 3, n2: 7, section_id: "CHS 114.3x4", material_id: "S235JR" },
          { id: 11, n1: 7, n2: 4, section_id: "CHS 114.3x4", material_id: "S235JR" },
        ],
        [
          { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
          { node_id: 4, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
        ],
        [
          { kind: "Nodal", node_id: 5, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
          { kind: "Nodal", node_id: 6, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
          { kind: "Nodal", node_id: 7, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
        ],
      ),
    },
    {
      slug: "continuous-beam",
      name: "Poutre continue 3 travées — Enveloppes & convoi LM1",
      norm: "EN 1991-2",
      project: makeRdmProject(
        "Poutre continue 3x6 m (IPE 300)",
        [
          { id: 1, x: 0, y: 0, z: 0 },
          { id: 2, x: 6, y: 0, z: 0 },
          { id: 3, x: 12, y: 0, z: 0 },
          { id: 4, x: 18, y: 0, z: 0 },
        ],
        [
          { id: 1, n1: 1, n2: 2, section_id: "IPE 300", material_id: "S235JR" },
          { id: 2, n1: 2, n2: 3, section_id: "IPE 300", material_id: "S235JR" },
          { id: 3, n1: 3, n2: 4, section_id: "IPE 300", material_id: "S235JR" },
        ],
        [
          { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
          { node_id: 2, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
          { node_id: 3, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
          { node_id: 4, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
        ],
        [
          { kind: "Distributed", beam_id: 1, case: "Q", qx: 0, qy: 0, qz: -12000 },
          { kind: "Distributed", beam_id: 2, case: "Q", qx: 0, qy: 0, qz: -12000 },
          { kind: "Distributed", beam_id: 3, case: "Q", qx: 0, qy: 0, qz: -12000 },
        ],
      ),
    },
    {
      slug: "cantilever",
      name: "Console encastrée — Déversement & contrôle flèche L/250",
      norm: "EN 1993-1-1 §6.3.2",
      project: makeRdmProject(
        "Console encastree 4 m (HEA 200)",
        [
          { id: 1, x: 0, y: 0, z: 0 },
          { id: 2, x: 4, y: 0, z: 0 },
        ],
        [{ id: 1, n1: 1, n2: 2, section_id: "HEA 200", material_id: "S355JR" }],
        [{ node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true }],
        [{ kind: "Nodal", node_id: 2, case: "Q", fx: 0, fy: 0, fz: -18000, mx: 0, my: 0, mz: 0 }],
      ),
    },
    {
      slug: "naval-cradle",
      name: "Berceau de levage naval — Combinaisons dynamiques",
      norm: "EN 1990 / EC3",
      project: makeRdmProject(
        "Berceau de levage 2.4 m (IPE 200 S355)",
        [
          { id: 1, x: 0, y: 0, z: 0 },
          { id: 2, x: 1.2, y: 0, z: 0 },
          { id: 3, x: 2.4, y: 0, z: 0 },
        ],
        [
          { id: 1, n1: 1, n2: 2, section_id: "IPE 200", material_id: "S355J2" },
          { id: 2, n1: 2, n2: 3, section_id: "IPE 200", material_id: "S355J2" },
        ],
        [
          { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
          { node_id: 3, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
        ],
        [
          {
            kind: "Nodal",
            node_id: 2,
            case: "Q",
            fx: 0,
            fy: 23500,
            fz: -76500,
            mx: 0,
            my: 0,
            mz: 0,
          },
        ],
      ),
    },
  ],
};

type OrgType = "bet" | "freelance" | "contractor" | "student_research";
type CurrentTool = "none" | "robot" | "scia" | "advance_design" | "rfem" | "rdm6_excel" | "other";

interface Props {
  locale?: SiteLocale;
}

export default function LeadMagnetIsland({ locale = "fr" }: Props): React.ReactElement {
  activateSiteLocale(locale);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState("steel_ec3");
  const [orgType, setOrgType] = useState<OrgType>("bet");
  const [currentTool, setCurrentTool] = useState<CurrentTool>("none");
  const [error, setError] = useState<string | null>(null);
  const [submitted, setSubmitted] = useState(false);

  const triggerBundleDownload = () => {
    trackLeadMagnetBundleDownloaded(locale);
    const blob = new Blob([JSON.stringify(STARTER_BUNDLE, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${BRAND.slug}-eurocode-starter-kit.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = email.trim();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(trimmed)) {
      setError(
        i18n._({
          id: "site.leadMagnet.error.invalidEmail",
          message: "Veuillez saisir une adresse e-mail professionnelle valide.",
        }),
      );
      return;
    }
    setError(null);
    trackLeadMagnetSubmitted(role, locale);
    try {
      window.localStorage.setItem(
        "rdm-lead-magnet-sub",
        JSON.stringify({ email: trimmed, role, locale, ts: new Date().toISOString() }),
      );
    } catch {
      /* ignore private-mode storage */
    }
    if (LEAD_MAGNET_ENDPOINT) {
      void fetch(LEAD_MAGNET_ENDPOINT, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          email: trimmed,
          role,
          orgType,
          currentTool,
          locale,
          sourcePath: window.location.pathname,
          referrer: document.referrer || "",
          utm: getStoredUtms(),
          bundle: STARTER_BUNDLE,
        }),
        keepalive: true,
      }).catch(() => undefined);
    }
    setSubmitted(true);
    triggerBundleDownload();
  };

  return (
    <I18nProvider i18n={i18n}>
      <div
        data-testid="lead-magnet-card"
        className="rounded-lg border border-hairline bg-panel p-6 shadow-[0_1px_2px_rgba(15,23,42,0.04)] sm:p-8"
      >
        <div className="grid gap-6 lg:grid-cols-[1.15fr_1fr] lg:items-center">
          <div>
            <span className="font-data inline-flex items-center gap-1.5 rounded-xs border border-accent/25 bg-accent-tint/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
              <Sparkles size={11} aria-hidden />
              <Trans id="site.leadMagnet.eyebrow" message="KIT DÉMARRAGE EUROCODES · GRATUIT" />
            </span>
            <h2 className="mt-2.5 text-balance text-[22px] font-semibold leading-7 tracking-tight text-ink-primary sm:text-[24px]">
              <Trans
                id="site.leadMagnet.title"
                message="Aide-mémoire EC3 / EC8 + 5 modèles .rdm prêts à calculer"
              />
            </h2>
            <p className="mt-2 text-[13.5px] leading-relaxed text-ink-secondary">
              <Trans
                id="site.leadMagnet.subtitle"
                message="Recevez les fiches de vérification (flambement, déversement, spectre EN 1998-1, semelles EC7) et ouvrez directement nos 5 cas de référence dans {brandName}."
                values={{ brandName: BRAND.name }}
              />
            </p>
            <div className="mt-4 flex flex-wrap gap-1.5">
              {["EN 1993-1-1", "EN 1995-1-1", "EN 1997-1", "EN 1998-1", "5 × .rdm"].map((tag) => (
                <span
                  key={tag}
                  className="font-data inline-flex items-center gap-1 rounded-md border border-hairline bg-canvas px-2 py-0.5 text-[11px] text-ink-secondary"
                >
                  <FileCode2 size={11} className="text-accent" aria-hidden />
                  {tag}
                </span>
              ))}
            </div>
          </div>

          {!submitted ? (
            <form
              onSubmit={handleSubmit}
              noValidate
              className="space-y-3 rounded-md border border-hairline bg-canvas p-4"
            >
              <div>
                <label htmlFor="lead-magnet-email" className="sr-only">
                  <Trans id="site.leadMagnet.emailLabel" message="Adresse e-mail professionnelle" />
                </label>
                <Input
                  id="lead-magnet-email"
                  type="email"
                  required
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder={i18n._({
                    id: "site.leadMagnet.emailPlaceholder",
                    message: "prenom.nom@bureau-etudes.fr",
                  })}
                  data-testid="lead-magnet-email"
                  className="h-9 w-full bg-panel text-[13px]"
                />
              </div>
              <div>
                <label htmlFor="lead-magnet-role" className="sr-only">
                  <Trans id="site.leadMagnet.roleLabel" message="Discipline d'ingénierie" />
                </label>
                <SelectRoot
                  value={role}
                  onValueChange={(v) => {
                    if (v) setRole(v);
                  }}
                >
                  <SelectTrigger
                    id="lead-magnet-role"
                    data-testid="lead-magnet-role"
                    className="h-9 w-full text-[12.5px]"
                  >
                    <SelectValue>
                      {role === "steel_ec3"
                        ? i18n._({
                            id: "site.leadMagnet.role.steel",
                            message: "Charpente métallique (EC3)",
                          })
                        : role === "timber_ec5"
                          ? i18n._({
                              id: "site.leadMagnet.role.timber",
                              message: "Structure bois (EC5)",
                            })
                          : role === "seismic_ec8"
                            ? i18n._({
                                id: "site.leadMagnet.role.seismic",
                                message: "Sismique & Fondations (EC7/EC8)",
                              })
                            : i18n._({
                                id: "site.leadMagnet.role.shells",
                                message: "Coques & Plaques FEM 2D",
                              })}
                    </SelectValue>
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="steel_ec3">
                      {i18n._({
                        id: "site.leadMagnet.role.steel",
                        message: "Charpente métallique (EC3)",
                      })}
                    </SelectItem>
                    <SelectItem value="timber_ec5">
                      {i18n._({
                        id: "site.leadMagnet.role.timber",
                        message: "Structure bois (EC5)",
                      })}
                    </SelectItem>
                    <SelectItem value="seismic_ec8">
                      {i18n._({
                        id: "site.leadMagnet.role.seismic",
                        message: "Sismique & Fondations (EC7/EC8)",
                      })}
                    </SelectItem>
                    <SelectItem value="shells_fem">
                      {i18n._({
                        id: "site.leadMagnet.role.shells",
                        message: "Coques & Plaques FEM 2D",
                      })}
                    </SelectItem>
                  </SelectContent>
                </SelectRoot>
              </div>
              <div>
                <label htmlFor="lead-magnet-org-type" className="sr-only">
                  <Trans id="site.leadMagnet.orgTypeLabel" message="Structure / Profil" />
                </label>
                <SelectRoot
                  value={orgType}
                  onValueChange={(v) => {
                    if (v) setOrgType(v as OrgType);
                  }}
                >
                  <SelectTrigger
                    id="lead-magnet-org-type"
                    data-testid="lead-magnet-org-type"
                    className="h-9 w-full text-[12.5px]"
                  >
                    <SelectValue>
                      {orgType === "bet"
                        ? i18n._({
                            id: "site.leadMagnet.orgType.bet",
                            message: "Bureau d'études / Ingénieur conseil",
                          })
                        : orgType === "freelance"
                          ? i18n._({
                              id: "site.leadMagnet.orgType.freelance",
                              message: "Ingénieur indépendant / Freelance",
                            })
                          : orgType === "contractor"
                            ? i18n._({
                                id: "site.leadMagnet.orgType.contractor",
                                message: "Entreprise de charpente / Construction",
                              })
                            : i18n._({
                                id: "site.leadMagnet.orgType.student",
                                message: "Étudiant / Enseignement / Recherche",
                              })}
                    </SelectValue>
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="bet">
                      {i18n._({
                        id: "site.leadMagnet.orgType.bet",
                        message: "Bureau d'études / Ingénieur conseil",
                      })}
                    </SelectItem>
                    <SelectItem value="freelance">
                      {i18n._({
                        id: "site.leadMagnet.orgType.freelance",
                        message: "Ingénieur indépendant / Freelance",
                      })}
                    </SelectItem>
                    <SelectItem value="contractor">
                      {i18n._({
                        id: "site.leadMagnet.orgType.contractor",
                        message: "Entreprise de charpente / Construction",
                      })}
                    </SelectItem>
                    <SelectItem value="student_research">
                      {i18n._({
                        id: "site.leadMagnet.orgType.student",
                        message: "Étudiant / Enseignement / Recherche",
                      })}
                    </SelectItem>
                  </SelectContent>
                </SelectRoot>
              </div>
              <div>
                <label htmlFor="lead-magnet-current-tool" className="sr-only">
                  <Trans
                    id="site.leadMagnet.currentToolLabel"
                    message="Logiciel actuel principal"
                  />
                </label>
                <SelectRoot
                  value={currentTool}
                  onValueChange={(v) => {
                    if (v) setCurrentTool(v as CurrentTool);
                  }}
                >
                  <SelectTrigger
                    id="lead-magnet-current-tool"
                    data-testid="lead-magnet-current-tool"
                    className="h-9 w-full text-[12.5px]"
                  >
                    <SelectValue>
                      {currentTool === "none"
                        ? i18n._({
                            id: "site.leadMagnet.currentTool.none",
                            message: "Logiciel actuel (optionnel)",
                          })
                        : currentTool === "robot"
                          ? i18n._({
                              id: "site.leadMagnet.currentTool.robot",
                              message: "Autodesk Robot Structural Analysis",
                            })
                          : currentTool === "scia"
                            ? i18n._({
                                id: "site.leadMagnet.currentTool.scia",
                                message: "SCIA Engineer",
                              })
                            : currentTool === "advance_design"
                              ? i18n._({
                                  id: "site.leadMagnet.currentTool.advance",
                                  message: "Graitec Advance Design",
                                })
                              : currentTool === "rfem"
                                ? i18n._({
                                    id: "site.leadMagnet.currentTool.rfem",
                                    message: "Dlubal RFEM / RSTAB",
                                  })
                                : currentTool === "rdm6_excel"
                                  ? i18n._({
                                      id: "site.leadMagnet.currentTool.rdm6",
                                      message: "RDM6 / RDM7 / Feuilles Excel",
                                    })
                                  : i18n._({
                                      id: "site.leadMagnet.currentTool.other",
                                      message: "Autre logiciel",
                                    })}
                    </SelectValue>
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="none">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.none",
                        message: "Logiciel actuel (optionnel)",
                      })}
                    </SelectItem>
                    <SelectItem value="robot">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.robot",
                        message: "Autodesk Robot Structural Analysis",
                      })}
                    </SelectItem>
                    <SelectItem value="scia">
                      {i18n._({ id: "site.leadMagnet.currentTool.scia", message: "SCIA Engineer" })}
                    </SelectItem>
                    <SelectItem value="advance_design">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.advance",
                        message: "Graitec Advance Design",
                      })}
                    </SelectItem>
                    <SelectItem value="rfem">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.rfem",
                        message: "Dlubal RFEM / RSTAB",
                      })}
                    </SelectItem>
                    <SelectItem value="rdm6_excel">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.rdm6",
                        message: "RDM6 / RDM7 / Feuilles Excel",
                      })}
                    </SelectItem>
                    <SelectItem value="other">
                      {i18n._({
                        id: "site.leadMagnet.currentTool.other",
                        message: "Autre logiciel",
                      })}
                    </SelectItem>
                  </SelectContent>
                </SelectRoot>
              </div>
              {error ? (
                <p className="text-[11.5px] font-medium text-red-600" role="alert">
                  {error}
                </p>
              ) : null}
              <Button
                type="submit"
                variant="primary"
                size="md"
                data-testid="lead-magnet-submit"
                className="w-full justify-center"
              >
                <Trans id="site.leadMagnet.cta" message="Télécharger le kit gratuit →" />
              </Button>
              <div className="flex items-center gap-2.5 pt-0.5 text-[11px] leading-[1.35] text-ink-muted">
                <Lock size={13} className="shrink-0 text-ink-secondary" aria-hidden />
                <div className="space-y-0.5">
                  <p>
                    <Trans
                      id="site.leadMagnet.privacyLine1"
                      message="Zéro spam · Désinscription en 1 clic"
                    />
                  </p>
                  <p>
                    <Trans
                      id="site.leadMagnet.privacyLine2"
                      message="Aucune donnée modèle envoyée."
                    />
                  </p>
                </div>
              </div>
            </form>
          ) : (
            <div
              data-testid="lead-magnet-success"
              className="space-y-3 rounded-md border border-emerald-600/30 bg-emerald-50/60 p-4"
            >
              <div className="flex items-center gap-2 text-[13.5px] font-semibold text-emerald-900">
                <Check size={16} className="shrink-0 text-emerald-700" aria-hidden />
                <span>
                  <Trans
                    id="site.leadMagnet.successTitle"
                    message="Kit Eurocodes débloqué — prêt au téléchargement"
                  />
                </span>
              </div>
              <p className="text-[12.5px] text-emerald-800">
                <Trans
                  id="site.leadMagnet.successBody"
                  message="Votre pack de 5 modèles .rdm + aide-mémoire Eurocode est prêt ci-dessous."
                />
              </p>
              <div className="flex flex-col gap-2 pt-1">
                <button
                  type="button"
                  onClick={triggerBundleDownload}
                  className="flex h-8 items-center justify-center gap-1.5 rounded-sm border border-emerald-700/30 bg-panel px-3 text-[12px] font-semibold text-emerald-900 hover:bg-emerald-100/60"
                >
                  <Download size={13} aria-hidden />
                  <span>
                    <Trans
                      id="site.leadMagnet.downloadLabel"
                      message="Télécharger le pack .json (5 modèles)"
                    />
                  </span>
                </button>

                <a
                  href={studioTemplateHref("portal-frame", locale)}
                  className="flex h-8 items-center justify-center rounded-sm bg-accent px-3 text-[12px] font-semibold text-white hover:bg-accent-hover"
                >
                  <Trans
                    id="site.leadMagnet.openStudioLabel"
                    message="Ouvrir le portique EC3 dans le Studio ↗"
                  />
                </a>
              </div>
            </div>
          )}
        </div>
      </div>
    </I18nProvider>
  );
}
