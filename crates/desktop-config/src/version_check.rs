//! Semantic version comparison utilities.
//!
//! Provides parsing and comparison of `semver` version strings for checking
//! whether installed tool versions match the latest GitHub release.

/// Result of comparing two semantic versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionStatus {
    /// Versions are equal.
    Equal,
    /// The "latest" version is newer than "current".
    UpgradeAvailable,
    /// The "current" version is newer than "latest" (e.g. pre-release).
    CurrentIsNewer,
}

/// Compares two semver strings (e.g. `"1.0.0"`, `"v1.2.3"`).
///
/// Returns [`VersionStatus::Equal`] when both parse to the same
/// `(major, minor, patch)` triple.  Returns [`VersionStatus::UpgradeAvailable`]
/// when `latest` is strictly greater than `current`.
///
/// Returns `None` if either string cannot be parsed.
#[must_use]
pub fn compare_versions(current: &str, latest: &str) -> Option<VersionStatus> {
    let c = parse_version_string(current)?;
    let l = parse_version_string(latest)?;
    Some(match l.cmp(&c) {
        std::cmp::Ordering::Equal => VersionStatus::Equal,
        std::cmp::Ordering::Greater => VersionStatus::UpgradeAvailable,
        std::cmp::Ordering::Less => VersionStatus::CurrentIsNewer,
    })
}

/// Parses a version string like `"1.2.3"` or `"v1.2.3"` into `(major, minor, patch)`.
#[must_use]
pub fn parse_version_string(version: &str) -> Option<(u64, u64, u64)> {
    let trimmed = version
        .trim()
        .strip_prefix('v')
        .or_else(|| version.trim().strip_prefix('V'))
        .unwrap_or(version.trim());
    let parts: Vec<&str> = trimmed.split('.').collect();
    let major = parts.first()?.parse().ok()?;
    let minor = parts.get(1)?.parse().ok()?;
    let patch_raw = parts.get(2)?;
    // Strip pre-release suffix from patch (e.g. "1-beta" → "1")
    let patch_clean = patch_raw.split('-').next().unwrap_or(patch_raw);
    let patch = patch_clean.parse().ok()?;
    Some((major, minor, patch))
}

/// Extracts a version string from CLI `--version` output.
///
/// Handles formats like:
/// - `"tokenless 0.3.1"` → `Some("0.3.1")`
/// - `"rtk v1.2.0"` → `Some("1.2.0")`
/// - `"1.0.0"` → `Some("1.0.0")`
#[must_use]
pub fn parse_cli_version_output(output: &str) -> Option<String> {
    let first_line = output.lines().next()?.trim();
    // Strategy: find a token that looks like a semver
    for token in first_line.split_whitespace().rev() {
        let cleaned = token
            .strip_prefix('v')
            .or_else(|| token.strip_prefix('V'))
            .unwrap_or(token);
        if parse_version_string(cleaned).is_some() {
            return Some(cleaned.to_string());
        }
    }
    None
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    reason = "test module relaxes production lint strictness"
)]
mod tests {
    use super::*;

    // ── compare_versions ──────────────────────────────────────

    #[test]
    fn test_should_return_equal_for_same_versions() {
        assert_eq!(
            compare_versions("1.0.0", "1.0.0"),
            Some(VersionStatus::Equal)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_minor_bump() {
        assert_eq!(
            compare_versions("1.0.0", "1.1.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_patch_bump() {
        assert_eq!(
            compare_versions("1.0.0", "1.0.1"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_major_bump() {
        assert_eq!(
            compare_versions("1.9.9", "2.0.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_current_is_newer() {
        assert_eq!(
            compare_versions("2.0.0", "1.9.9"),
            Some(VersionStatus::CurrentIsNewer)
        );
    }

    #[test]
    fn test_should_strip_v_prefix() {
        assert_eq!(
            compare_versions("v1.0.0", "v1.1.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_handle_mixed_prefixes() {
        assert_eq!(
            compare_versions("1.0.0", "v1.0.1"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_return_none_for_invalid_current() {
        assert_eq!(compare_versions("not-a-version", "1.0.0"), None);
    }

    #[test]
    fn test_should_return_none_for_invalid_latest() {
        assert_eq!(compare_versions("1.0.0", "garbage"), None);
    }

    #[test]
    fn test_should_return_none_for_empty_strings() {
        assert_eq!(compare_versions("", ""), None);
    }

    #[test]
    fn test_should_strip_prerelease_suffix() {
        assert_eq!(
            compare_versions("1.0.0-beta", "1.0.0"),
            Some(VersionStatus::Equal)
        );
    }

    // ── parse_version_string ──────────────────────────────────

    #[test]
    fn test_should_parse_simple_version() {
        assert_eq!(parse_version_string("1.2.3"), Some((1, 2, 3)));
    }

    #[test]
    fn test_should_parse_v_prefixed_version() {
        assert_eq!(parse_version_string("v0.3.1"), Some((0, 3, 1)));
    }

    #[test]
    fn test_should_parse_prerelease_version() {
        assert_eq!(parse_version_string("1.0.0-rc1"), Some((1, 0, 0)));
    }

    #[test]
    fn test_should_return_none_for_two_part_version() {
        assert_eq!(parse_version_string("1.0"), None);
    }

    #[test]
    fn test_should_return_none_for_non_numeric() {
        assert_eq!(parse_version_string("a.b.c"), None);
    }

    // ── parse_cli_version_output ──────────────────────────────

    #[test]
    fn test_should_parse_name_and_version() {
        assert_eq!(
            parse_cli_version_output("tokenless 0.3.1"),
            Some("0.3.1".to_string())
        );
    }

    #[test]
    fn test_should_parse_v_prefix_in_output() {
        assert_eq!(
            parse_cli_version_output("rtk v1.2.0"),
            Some("1.2.0".to_string())
        );
    }

    #[test]
    fn test_should_parse_bare_version() {
        assert_eq!(parse_cli_version_output("1.0.0"), Some("1.0.0".to_string()));
    }

    #[test]
    fn test_should_use_first_line_only() {
        assert_eq!(
            parse_cli_version_output("tokenless 0.3.1\nsome other info"),
            Some("0.3.1".to_string())
        );
    }

    #[test]
    fn test_should_return_none_for_empty_output() {
        assert_eq!(parse_cli_version_output(""), None);
    }

    #[test]
    fn test_should_return_none_for_no_version_token() {
        assert_eq!(parse_cli_version_output("no version here"), None);
    }
}
