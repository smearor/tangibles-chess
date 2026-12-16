pub use smearor_commons_i18n::L10n;
use smearor_commons_i18n::LanguageIdentifier;

/// Compile-time embedded Fluent bundles - English first (the
/// fallback that fills gaps), German second.
const RESOURCES: &[(&str, &str)] = &[
    ("en", include_str!("../../../i18n/en/main.ftl")),
    ("de", include_str!("../../../i18n/de/main.ftl")),
];

/// A bundle negotiated from the process locale environment
/// (`LANGUAGE`/`LANG`), with English fallback.
pub fn system() -> L10n {
    L10n::system(RESOURCES)
}

/// A bundle for a concrete locale.
pub fn for_locale(locale: LanguageIdentifier) -> L10n {
    L10n::for_locale(RESOURCES, locale)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::path::PathBuf;

    use smearor_commons_i18n::HasL10nKey;

    use super::RESOURCES;
    use crate::labels::Labels;

    /// Every `Labels` variant and every literal `fl!` id in the app
    /// sources resolves to a Fluent id in each embedded catalog. `fl!`
    /// falls back to the key itself, so a typo otherwise surfaces only
    /// as an untranslated line at runtime.
    #[test]
    fn message_ids_exist_in_every_locale() {
        for key in Labels::ALL.iter().map(|label| label.l10n_key().to_string()) {
            for (locale, ftl) in RESOURCES {
                assert!(ftl_ids(ftl).contains(&key.as_str()), "`{key}` declared in Labels but missing in i18n/{locale}/main.ftl");
            }
        }
        for key in literal_fl_ids() {
            for (locale, ftl) in RESOURCES {
                assert!(ftl_ids(ftl).contains(&key.as_str()), "`{key}` used via fl! but missing in i18n/{locale}/main.ftl");
            }
        }
    }

    /// Fluent ids defined in a catalog (top-level `id =` lines).
    fn ftl_ids(ftl: &str) -> BTreeSet<&str> {
        ftl.lines()
            .filter_map(|line| line.split_once('=').map(|(id, _)| id.trim()))
            .filter(|id| !id.is_empty())
            .collect()
    }

    /// Message ids passed literally to `fl!` (second argument starting
    /// with a `"`) across the app sources.
    fn literal_fl_ids() -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for file in rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
            // Skip this module: its test names the call sites and would
            // match the scan needles itself.
            if file.file_name().is_some_and(|name| name == "l10n.rs") {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            for (index, _) in source.match_indices("fl!(") {
                let rest = &source[index + 4..];
                // Skip the loader argument (up to the first comma not
                // nested in brackets or parens), then check whether the
                // id position holds a string literal.
                let mut depth = 0i32;
                let comma = rest
                    .char_indices()
                    .find(|(_, ch)| match ch {
                        '(' | '[' | '{' => {
                            depth += 1;
                            false
                        }
                        ')' | ']' | '}' => {
                            depth -= 1;
                            false
                        }
                        ',' => depth == 0,
                        _ => false,
                    })
                    .map(|(offset, _)| offset);
                let Some(comma) = comma else { continue };
                let id = rest[comma + 1..].trim_start();
                if !id.starts_with('"') {
                    continue;
                }
                if let Some(end) = id[1..].find('"') {
                    ids.insert(id[1..1 + end].to_string());
                }
            }
        }
        ids
    }

    /// All `.rs` files below `dir`, recursively.
    fn rust_files(dir: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return files;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rust_files(&path));
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
        files
    }
}
