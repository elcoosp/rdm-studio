//! Build script: embeds the root `brand.config.json` at compile time so the
//! brand identity is available as zero-allocation `&'static str` constants in
//! [`crate::brand`] (single source of truth — `packages/ui/src/brand.ts` for
//! the TypeScript side).

use std::{env, fs, path::PathBuf};

/// Compile-time brand fields exposed to `src/brand.rs` via `cargo:rustc-env`.
const BRAND_FIELDS: [(&str, &str); 8] = [
    ("name", "BRAND_CONFIG_NAME"),
    ("shortName", "BRAND_CONFIG_SHORT_NAME"),
    ("slug", "BRAND_CONFIG_SLUG"),
    ("bundleId", "BRAND_CONFIG_BUNDLE_ID"),
    ("appUrl", "BRAND_CONFIG_APP_URL"),
    ("siteUrl", "BRAND_CONFIG_SITE_URL"),
    ("docsUrl", "BRAND_CONFIG_DOCS_URL"),
    ("licensePrefix", "BRAND_CONFIG_LICENSE_PREFIX"),
];

fn main() {
    println!("cargo:rerun-if-changed=../../brand.config.json");
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"));
    let config_path = manifest_dir.join("../../brand.config.json");
    let raw = fs::read_to_string(&config_path).unwrap_or_else(|err| {
        panic!(
            "brand.config.json must exist at {} (single source of truth): {err}",
            config_path.display()
        )
    });
    let config: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&raw).expect("brand.config.json must be a valid JSON object");
    for (field, env_key) in BRAND_FIELDS {
        let value = config
            .get(field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("brand.config.json must declare the string field `{field}`"));
        println!("cargo:rustc-env={env_key}={value}");
    }
}
