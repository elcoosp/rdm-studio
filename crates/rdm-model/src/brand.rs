//! Compile-time brand identity — the Rust half of the single source of truth.
//!
//! The canonical data lives in the repository root `brand.config.json`,
//! embedded by `build.rs` (`cargo:rerun-if-changed`) and exposed here as
//! zero-allocation `&'static str` constants. Every customer-facing string in
//! the Rust workspace (PDF metadata, IFC/SAF/OpenSees/glTF headers, IGES
//! records, ICC copyright, crash reports, validation books, desktop shell)
//! reads [`BRAND_NAME`] (or a sibling constant) instead of a hardcoded
//! literal. The TypeScript counterpart is `packages/ui/src/brand.ts`; the
//! drift guard is `scripts/check-brand.mjs`.

/// Full customer-facing product name (headers, PDF metadata, exports).
pub const BRAND_NAME: &str = env!("BRAND_CONFIG_NAME");
/// Compact product name (PWA-style short label).
pub const BRAND_SHORT_NAME: &str = env!("BRAND_CONFIG_SHORT_NAME");
/// URL-safe product slug (asset stems, derived hosts).
pub const BRAND_SLUG: &str = env!("BRAND_CONFIG_SLUG");
/// Desktop bundle identifier (Tauri `identifier`, app-data directory).
pub const BRAND_BUNDLE_ID: &str = env!("BRAND_CONFIG_BUNDLE_ID");
/// Application deployment URL.
pub const BRAND_APP_URL: &str = env!("BRAND_CONFIG_APP_URL");
/// Marketing site deployment URL.
pub const BRAND_SITE_URL: &str = env!("BRAND_CONFIG_SITE_URL");
/// Documentation deployment URL.
pub const BRAND_DOCS_URL: &str = env!("BRAND_CONFIG_DOCS_URL");
/// Pro license key prefix (e.g. `RDM-PRO-…`).
pub const BRAND_LICENSE_PREFIX: &str = env!("BRAND_CONFIG_LICENSE_PREFIX");

/// Deep Cobalt accent from `DESIGN.md` §2 — the default brand accent used by
/// generated deliverables when a tenant does not override it.
pub const BRAND_ACCENT_HEX: &str = "#1D4ED8";

/// Runtime white-label overrides for B2B firm/partner branding
/// ("Branding Bureau d'Études" tier). Every field is optional: absent fields
/// fall back to the canonical brand identity, so a tenant can override as
/// little as the firm name on a calculation note.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TenantBranding {
    /// Firm name replacing the platform name on customer-facing deliverables.
    pub firm_name: Option<String>,
    /// Raw logo bytes (PNG/JPEG) embedded in generated PDF/A notes.
    pub logo_bytes: Option<Vec<u8>>,
    /// Inline SVG logo markup for vector deliverables.
    pub logo_svg: Option<String>,
    /// Accent hex overriding [`BRAND_ACCENT_HEX`] for tenant theming.
    pub accent_hex: Option<String>,
    /// Legal footer line replacing the default platform credit on exports.
    pub legal_footer: Option<String>,
    /// Hide the platform credit watermark entirely (full white-label).
    pub hide_platform_credit: bool,
}

/// Effective branding resolved for one generated document (calculation note,
/// repro stamps, exports): canonical [`BRAND_NAME`] by default, tenant
/// overrides when a white-label [`TenantBranding`] is supplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentBranding {
    /// Display name printed on the document header and producer attribution.
    pub display_name: String,
    /// Accent hex used for document chrome (headers, stamp rules).
    pub accent_hex: String,
    /// Legal footer line; `None` keeps the default platform credit.
    pub legal_footer: Option<String>,
    /// Hide the platform credit watermark entirely (full white-label).
    pub hide_platform_credit: bool,
}

impl DocumentBranding {
    /// Canonical branding (no tenant override) — [`BRAND_NAME`] and the
    /// Deep Cobalt accent.
    #[must_use]
    pub fn canonical() -> Self {
        Self {
            display_name: BRAND_NAME.to_owned(),
            accent_hex: BRAND_ACCENT_HEX.to_owned(),
            legal_footer: None,
            hide_platform_credit: false,
        }
    }

    /// Resolve effective branding from an optional tenant configuration.
    #[must_use]
    pub fn resolve(tenant: Option<&TenantBranding>) -> Self {
        let Some(tenant) = tenant else {
            return Self::canonical();
        };
        Self {
            display_name: match &tenant.firm_name {
                Some(firm_name) => firm_name.clone(),
                None => BRAND_NAME.to_owned(),
            },
            accent_hex: match &tenant.accent_hex {
                Some(accent_hex) => accent_hex.clone(),
                None => BRAND_ACCENT_HEX.to_owned(),
            },
            legal_footer: tenant.legal_footer.clone(),
            hide_platform_credit: tenant.hide_platform_credit,
        }
    }

    /// Resolve effective branding from an owned tenant configuration.
    #[must_use]
    pub fn with_tenant(tenant: &TenantBranding) -> Self {
        Self::resolve(Some(tenant))
    }
}

impl Default for DocumentBranding {
    fn default() -> Self {
        Self::canonical()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_constants_are_embedded_from_config() {
        assert_ne!(BRAND_NAME, "");
        assert_ne!(BRAND_SLUG, "");
        assert!(BRAND_BUNDLE_ID.contains('.'));
        assert!(BRAND_LICENSE_PREFIX.ends_with('-'));
        assert!(BRAND_APP_URL.starts_with("https://"));
        assert!(BRAND_SITE_URL.starts_with("https://"));
        assert!(BRAND_DOCS_URL.starts_with("https://"));
        assert_ne!(BRAND_SHORT_NAME, "");
    }

    #[test]
    fn document_branding_defaults_to_canonical_identity() {
        let branding = DocumentBranding::default();
        assert_eq!(branding.display_name, BRAND_NAME);
        assert_eq!(branding.accent_hex, BRAND_ACCENT_HEX);
        assert!(!branding.hide_platform_credit);
        assert!(branding.legal_footer.is_none());
    }

    #[test]
    fn tenant_branding_overrides_display_name_and_credit() {
        let tenant = TenantBranding {
            firm_name: Some("BET Dupont & Associés".to_owned()),
            accent_hex: Some("#0F766E".to_owned()),
            legal_footer: Some("BET Dupont & Associés — 12 rue des Forges, Lyon".to_owned()),
            hide_platform_credit: true,
            ..TenantBranding::default()
        };
        let branding = DocumentBranding::with_tenant(&tenant);
        assert_eq!(branding.display_name, "BET Dupont & Associés");
        assert_eq!(branding.accent_hex, "#0F766E");
        assert!(branding.hide_platform_credit);
        assert_eq!(
            branding.legal_footer,
            Some("BET Dupont & Associés — 12 rue des Forges, Lyon".to_owned())
        );
    }

    #[test]
    fn tenant_branding_partial_override_keeps_canonical_identity() {
        let tenant = TenantBranding {
            firm_name: Some("BET Dupont & Associés".to_owned()),
            ..TenantBranding::default()
        };
        let branding = DocumentBranding::with_tenant(&tenant);
        assert_eq!(branding.display_name, "BET Dupont & Associés");
        assert_eq!(branding.accent_hex, BRAND_ACCENT_HEX);
        assert!(!branding.hide_platform_credit);
    }
}
