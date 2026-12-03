import { useState } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { toast } from "sonner";
import { CheckCircle2, KeyRound } from "lucide-react";
import { Input } from "@rdm-studio/ui/primitives";
import { StatusBadge, StudioModal } from "@rdm-studio/ui/interior";
import { useLicenseStore } from "@/state/licenseStore";
import { useEntitlement } from "@/entitlements";
import { trackProductEvent } from "@/lib/productTelemetry";
export function LicenseModal({ onClose }: { onClose: () => void }): React.ReactElement {
  const claims = useLicenseStore((s) => s.claims);
  const activateKey = useLicenseStore((s) => s.activateKey);
  const resetToFree = useLicenseStore((s) => s.resetToFree);
  const firmName = useLicenseStore((s) => s.firmName);
  const engineerName = useLicenseStore((s) => s.engineerName);
  const checkerName = useLicenseStore((s) => s.checkerName);
  const firmLogoDataUrl = useLicenseStore((s) => s.firmLogoDataUrl);
  const [keyInput, setKeyInput] = useState("");
  const [firm, setFirm] = useState(firmName);
  const [engineer, setEngineer] = useState(engineerName);
  const [checker, setChecker] = useState(checkerName);
  const [logoUrl, setLogoUrl] = useState<string | null>(firmLogoDataUrl);
  const isPro = useEntitlement("custom_firm_branding").allowed;
  const handleActivate = async () => {
    const res = await activateKey(keyInput);
    if (!res.ok) {
      toast.error(t`Clé de licence invalide`, { description: res.error ?? "invalid-signature" });
      return;
    }
    setKeyInput("");
    toast.success(t`Licence Pro activée`);
    void trackProductEvent("firm_branding_saved");
  };
  const handleLogoFile = (file: File | undefined) => {
    if (!file || !isPro) return;
    if (file.size > 512 * 1024) {
      toast.error(t`Logo trop volumineux (max 512 Ko)`);
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") setLogoUrl(reader.result);
    };
    reader.readAsDataURL(file);
  };
  const saveBranding = () => {
    if (!isPro) {
      toast.error(t`Activez une licence Pro (79 €/mois) pour personnaliser le cartouche`);
      return;
    }
    useLicenseStore.setState({
      firmName: firm,
      engineerName: engineer,
      checkerName: checker,
      firmLogoDataUrl: logoUrl,
    });
    toast.info(t`Branding enregistré`, {
      description: t`La couverture des notes de calcul pré-remplira ces champs.`,
    });
    void trackProductEvent("firm_branding_saved");
  };
  return (
    <StudioModal
      open
      onOpenChange={(next) => (next ? undefined : onClose())}
      title={t`Édition & branding`}
      subtitle={t`Le moteur de calcul est 100 % gratuit et open source. La licence Pro (79 €/mois ou 790 €/an) déverrouille le cartouche bureau d’études sans filigrane.`}
      size="md"
      testId="license-modal"
    >
      <section
        className="mt-3 border border-hairline rounded-lg bg-panel p-3"
        data-testid="license-edition"
      >
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-[14px] font-semibold text-ink-primary">
            <Trans>Édition Open Source</Trans>
          </h3>
          <StatusBadge tone="accent" mono>
            <Trans>Gratuit — illimité</Trans>
          </StatusBadge>
        </div>
        <p className="font-data mt-1 text-[12px] text-ink-primary">0 €</p>
        <ul className="mt-2 space-y-1 text-[12px] text-ink-secondary">
          {[
            t`100 % du solveur poutres 3D Timoshenko (EC3, P-Δ, flambement)`,
            t`Tous les Eurocodes (EN 1990 → 1998)`,
            t`Les 15 modèles métiers (naval, levage, charpente, bois, mixte)`,
            t`Tous les exports (PDF A4, .docx, IFC4, SAF, CSV, .rdm)`,
          ].map((point) => (
            <li key={point} className="flex gap-1.5">
              <CheckCircle2
                size={13}
                strokeWidth={1.5}
                className="mt-0.5 shrink-0 text-accent"
                aria-hidden
              />
              {point}
            </li>
          ))}
        </ul>
      </section>
      <div className="mt-3 border-t border-hairline pt-3">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-[13px] font-semibold text-ink-primary">
            <Trans>Branding du bureau d’études — Pro (79 €/mois)</Trans>
          </h3>
          <StatusBadge tone={isPro ? "pass" : "neutral"} mono>
            {isPro ? t`Pro actif` : t`Filigrane actif`}
          </StatusBadge>
        </div>
        {!isPro ? (
          <div className="mt-2 flex flex-col gap-2 sm:flex-row">
            <Input
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
              placeholder="RDM-PRO|email@bet.fr|cus_...|sub_...|..."
              data-testid="license-key-input"
              className="font-data h-8 flex-1 text-[12px]"
            />
            <button
              type="button"
              onClick={() => void handleActivate()}
              data-testid="license-activate-btn"
              className="inline-flex items-center justify-center gap-1.5 rounded-sm bg-accent px-3 py-1.5 text-[12px] font-semibold text-white hover:bg-accent-hover"
            >
              <KeyRound size={13} />
              <Trans>Activer la clé</Trans>
            </button>
          </div>
        ) : (
          <div className="mt-2 flex items-center justify-between rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11px] text-ink-secondary">
            <span className="font-data truncate">
              {claims?.email ?? "Pro"} · exp.{" "}
              {claims ? new Date(claims.expiresAt * 1000).toISOString().slice(0, 10) : "—"}
            </span>
            <button
              type="button"
              onClick={resetToFree}
              className="ml-2 text-ink-muted hover:text-fail-text"
            >
              <Trans>Désactiver</Trans>
            </button>
          </div>
        )}
        <div className="mt-2 grid gap-2 sm:grid-cols-3">
          {(
            [
              [t`Cabinet`, firm, setFirm, "Cabinet — "],
              [t`Ingénieur`, engineer, setEngineer, "Ingénieur : "],
              [t`Vérificateur`, checker, setChecker, "Vérificateur : "],
            ] as const
          ).map(([label, value, setter, fallback]) => (
            <label key={label} className="grid gap-1 text-[12px] text-ink-secondary">
              {label}
              <Input
                value={value}
                disabled={!isPro}
                onChange={(e) => setter(e.target.value)}
                placeholder={fallback}
                className="h-8 text-[13px]"
              />
            </label>
          ))}
        </div>
        <div className="mt-2 flex flex-wrap items-center gap-3">
          {logoUrl ? (
            <img
              src={logoUrl}
              alt={t`Logo du bureau d’études`}
              data-testid="license-firm-logo-preview"
              className="h-10 max-w-[140px] rounded border border-hairline bg-white object-contain p-1"
            />
          ) : null}
          <label
            className={
              "rounded-sm border border-hairline bg-panel-subtle px-2.5 py-1 text-[12px] font-medium " +
              (isPro
                ? "cursor-pointer text-ink-primary hover:bg-accent-tint"
                : "cursor-not-allowed opacity-50")
            }
          >
            <Trans>Importer le logo (PNG / SVG)</Trans>
            <input
              type="file"
              disabled={!isPro}
              accept="image/png,image/jpeg,image/svg+xml,image/webp"
              data-testid="license-firm-logo-input"
              className="hidden"
              onChange={(e) => handleLogoFile(e.target.files?.[0])}
            />
          </label>
          {logoUrl && isPro ? (
            <button
              type="button"
              onClick={() => setLogoUrl(null)}
              className="text-[12px] text-ink-muted hover:text-fail-text"
            >
              <Trans>Supprimer le logo</Trans>
            </button>
          ) : null}
        </div>
        <button
          type="button"
          disabled={!isPro}
          onClick={saveBranding}
          className="mt-2 rounded-sm border border-accent px-3 py-1.5 text-[13px] font-semibold text-accent hover:bg-accent-tint disabled:cursor-not-allowed disabled:opacity-50"
        >
          <Trans>Enregistrer le branding</Trans>
        </button>
      </div>
    </StudioModal>
  );
}
