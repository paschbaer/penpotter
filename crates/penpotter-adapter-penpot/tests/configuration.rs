//! Configuration scenarios: Penpot origin and token resolution.

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::config::PenpotConfig;
use penpotter_adapter_penpot::dispatcher::PenpotDispatcher;
use penpotter_adapter_penpot::{
    normalize_prefix, BASE_URL_ENV, DEFAULT_BASE_URL, DEFAULT_PATH_PREFIX, LEGACY_PATH_PREFIX,
    PATH_PREFIX_ENV, TOKEN_ENV,
};
use penpotter_core::{ErrorCode, ToolDispatcher};
use serde_json::json;

use support::RecordingHttp;

fn lookup(token: Option<&str>, base_url: Option<&str>) -> PenpotConfig {
    let token = token.map(str::to_string);
    let base_url = base_url.map(str::to_string);
    PenpotConfig::from_lookup(move |key| {
        if key == TOKEN_ENV {
            token.clone()
        } else if key == BASE_URL_ENV {
            base_url.clone()
        } else {
            None
        }
    })
    .expect("configuration resolves")
}

#[test]
fn defaults_to_the_public_penpot_origin() {
    let config = lookup(Some("tok"), None);
    assert_eq!(config.base_url(), DEFAULT_BASE_URL);
    assert_eq!(config.token(), "tok");
    assert_eq!(
        config.endpoint("get-file"),
        "https://design.penpot.app/api/rpc/command/get-file"
    );
}

#[test]
fn a_configured_origin_loses_its_trailing_slash() {
    let config = lookup(Some("tok"), Some("https://penpot.example.org/"));
    assert_eq!(config.base_url(), "https://penpot.example.org");
    assert_eq!(
        config.endpoint("get-projects"),
        "https://penpot.example.org/api/rpc/command/get-projects"
    );
}

#[test]
fn a_blank_origin_falls_back_to_the_default() {
    let config = lookup(Some("tok"), Some("   "));
    assert_eq!(config.base_url(), DEFAULT_BASE_URL);
}

#[test]
fn a_missing_token_is_a_configuration_error() {
    let error = PenpotConfig::from_lookup(|_| None).expect_err("token is required");
    assert_eq!(error.code, ErrorCode::ConfigurationMissing);
    assert!(!error.retryable);
    assert!(error.message.contains(TOKEN_ENV), "{}", error.message);
}

#[test]
fn a_blank_token_is_a_configuration_error() {
    let error = PenpotConfig::from_lookup(|key| {
        (key == TOKEN_ENV).then(|| "   ".to_string())
    })
    .expect_err("token is required");
    assert_eq!(error.code, ErrorCode::ConfigurationMissing);
}

#[test]
fn a_token_with_control_characters_is_a_configuration_error() {
    let error = PenpotConfig::from_lookup(|key| {
        (key == TOKEN_ENV).then(|| "bad\ntoken".to_string())
    })
    .expect_err("control characters are rejected");
    assert_eq!(error.code, ErrorCode::ConfigurationInvalid);
    assert!(error.message.contains(TOKEN_ENV), "{}", error.message);
}

#[test]
fn debug_output_never_contains_the_token() {
    let config = lookup(Some("super-secret-token"), None);
    let rendered = format!("{config:?}");
    assert!(!rendered.contains("super-secret-token"), "{rendered}");
    assert!(rendered.contains("redacted"), "{rendered}");
}

#[test]
fn a_dispatcher_without_credentials_reports_configuration_missing() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let port: Arc<dyn penpotter_adapter_penpot::PenpotHttp> = http.clone();
    let dispatcher = PenpotDispatcher::from_lookup(port, |_| None);

    let result = dispatcher.call(
        "penpot_get_file",
        &json!({"fileId": "file-1"}),
        &json!({}),
        None,
    );

    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("contract.configuration_missing"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty(), "no request without credentials");
}

#[test]
fn the_default_prefix_is_the_command_route() {
    assert_eq!(DEFAULT_PATH_PREFIX, "/api/rpc/command/");
    let config = lookup(Some("tok"), None);
    assert_eq!(config.path_prefix(), DEFAULT_PATH_PREFIX);
}

#[test]
fn a_configured_prefix_is_normalized() {
    for raw in ["api/rpc/command", "/api/rpc/command", "/api/rpc/command/"] {
        assert_eq!(normalize_prefix(Some(raw)), "/api/rpc/command/", "raw: {raw}");
    }
    for blank in [None, Some(""), Some("   "), Some("/")] {
        assert_eq!(normalize_prefix(blank), DEFAULT_PATH_PREFIX);
    }
}

#[test]
fn the_legacy_prefix_can_be_selected_and_reaches_the_endpoint() {
    let config = PenpotConfig::from_lookup(|key| match key {
        TOKEN_ENV => Some("tok".to_string()),
        PATH_PREFIX_ENV => Some(LEGACY_PATH_PREFIX.to_string()),
        _ => None,
    })
    .expect("configuration resolves");
    assert_eq!(config.path_prefix(), "/api/main/methods/");
    assert_eq!(
        config.endpoint("get-file"),
        "https://design.penpot.app/api/main/methods/get-file"
    );
}
