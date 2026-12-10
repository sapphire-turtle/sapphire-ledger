use crate::config::LEGACY_CACHE_KEY;

/// Sweep a top-level `[cache]` table out of `config.toml`, keeping comments
/// and the framework's own tables as written.
///
/// `Some(swept)` when the table was there and is now gone; `None` when there
/// was nothing to sweep. Only the table's lines go — its header, its keys —
/// so the rest of the file reads the same as before.
pub(crate) fn sweep_legacy_cache(config_text: &str) -> Option<String> {
    let mut out = String::with_capacity(config_text.len());
    let mut in_table = false;
    let mut swept = false;
    for line in config_text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            // The header's own name: everything between `[` and the closing
            // `]`, whitespace ignored. `[cache]` and `[ cache ]` match.
            let rest = trimmed.trim_start_matches('[');
            let header = rest.split(']').next().unwrap_or(rest);
            in_table = header.trim() == LEGACY_CACHE_KEY;
        }
        if in_table {
            swept = true;
            continue;
        }
        out.push_str(line);
    }
    if !swept {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_legacy_cache_table_is_swept_and_the_rest_survives() {
        let text = "# my ledger\nschema_version = 2\nbase_currency = \"JPY\"\n\n[cache]\nscan_interval = 60\n\n[workspace.sync]\nenabled = true\n";
        let swept = sweep_legacy_cache(text).expect("swept");
        assert!(swept.starts_with("# my ledger\n"));
        assert!(swept.contains("base_currency = \"JPY\""));
        assert!(swept.contains("[workspace.sync]"));
        assert!(!swept.contains("[cache]"));
        assert!(!swept.contains("scan_interval"));
        // The swept file still parses as a ledger.
        let _: toml::Table = swept.parse().expect("swept text parses");
    }

    #[test]
    fn a_file_without_the_cache_table_is_untouched() {
        let text = "schema_version = 3\nbase_currency = \"JPY\"\n";
        assert!(sweep_legacy_cache(text).is_none());
    }

    #[test]
    fn sweep_leaves_other_tables_alone() {
        let text =
            "[workspace.sync]\nenabled = true\n\n[cache]\nscan_interval = 60\n\n[extra]\nx = 1\n";
        let swept = sweep_legacy_cache(text).expect("swept");
        assert!(!swept.contains("scan_interval"));
        assert!(swept.contains("[workspace.sync]"));
        assert!(swept.contains("[extra]"));
    }
}
