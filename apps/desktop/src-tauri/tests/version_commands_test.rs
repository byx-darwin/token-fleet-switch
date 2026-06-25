//! Integration tests for version check commands.

use token_fleet_switch_agent_config::version_check::{
    VersionStatus, compare_versions, parse_cli_version_output, parse_version_string,
};

#[test]
fn test_should_compare_semver_correctly() {
    assert_eq!(
        compare_versions("1.0.0", "1.1.0"),
        Some(VersionStatus::UpgradeAvailable)
    );
    assert_eq!(
        compare_versions("1.1.0", "1.0.0"),
        Some(VersionStatus::CurrentIsNewer)
    );
    assert_eq!(
        compare_versions("1.0.0", "1.0.0"),
        Some(VersionStatus::Equal)
    );
}

#[test]
fn test_should_parse_cli_output_formats() {
    assert_eq!(
        parse_cli_version_output("tokenless 0.3.1"),
        Some("0.3.1".to_string())
    );
    assert_eq!(
        parse_cli_version_output("rtk v1.2.0"),
        Some("1.2.0".to_string())
    );
}

#[test]
fn test_should_handle_v_prefix_in_versions() {
    assert_eq!(parse_version_string("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(
        compare_versions("v1.0.0", "v2.0.0"),
        Some(VersionStatus::UpgradeAvailable)
    );
}
