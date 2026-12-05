use std::time::{SystemTime, UNIX_EPOCH};

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn bb() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("bb"))
}

#[test]
fn help_and_version_work() {
    bb().arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("The official Bytebury CLI"));

    Command::new(assert_cmd::cargo::cargo_bin!("bytebury"))
        .arg("--version")
        .assert()
        .success();
}

#[test]
fn completions_generate_successfully() {
    bb().args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("_bb"));
}

#[test]
fn offline_webhook_verify_works_without_token() {
    let secret = "whsec_cli_test_secret";
    let body = r#"{"event":"order.created"}"#;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let sig = bibby::webhooks::sign_payload(secret, now, body.as_bytes());

    bb().env_remove("BYTEBURY_API_TOKEN")
        .args([
            "webhooks",
            "verify",
            "--secret",
            secret,
            "--signature",
            &sig,
            "--body",
            body,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Signature is valid."));

    bb().env_remove("BYTEBURY_API_TOKEN")
        .args([
            "webhooks",
            "verify",
            "--secret",
            "whsec_wrong",
            "--signature",
            &sig,
            "--body",
            body,
        ])
        .assert()
        .failure();
}

#[tokio::test]
async fn geo_lookup_against_mock_gateway() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/geo/v1/ips/8.8.8.8"))
        .and(header("authorization", "Bearer bb_live_cli"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ip": "8.8.8.8",
            "country": { "code": "US", "name": "United States" },
            "country_flag_url": "https://bytebury.com/assets/images/flags/us.svg",
            "region": { "code": "US-CA", "name": "California" },
            "possible_regions": [],
            "city": "Mountain View",
            "city_estimated": false,
            "postal_code": "94035",
            "latitude": 37.386,
            "longitude": -122.0838,
            "connection": "hosting",
            "timezone": "America/Los_Angeles",
            "network": { "asn": 15169, "organisation": "Google LLC" },
            "risk": { "level": "low", "reasons": ["hosting"] },
            "source": "geofeed",
            "confidence": "confirmed",
            "confidence_score": 0.99,
            "map": null
        })))
        .mount(&server)
        .await;

    bb().args([
        "--token",
        "bb_live_cli",
        "--api-url",
        &server.uri(),
        "geo",
        "lookup",
        "8.8.8.8",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("United States (US)"));

    bb().args([
        "--json",
        "--token",
        "bb_live_cli",
        "--api-url",
        &server.uri(),
        "geo",
        "lookup",
        "8.8.8.8",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains(r#""code": "US""#));
}

#[tokio::test]
async fn vault_export_and_cron_preview_against_mock_gateway() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/vault/v1/projects/5/export"))
        .and(query_param("environment", "production"))
        .and(query_param("format", "dotenv"))
        .respond_with(ResponseTemplate::new(200).set_body_string("DB_URL=postgres://prod\n"))
        .mount(&server)
        .await;

    bb().args([
        "--token",
        "bb_live_cli",
        "--api-url",
        &server.uri(),
        "vault",
        "export",
        "5",
        "--env",
        "production",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("DB_URL=postgres://prod"));

    Mock::given(method("GET"))
        .and(path("/cron/v1/schedules/preview"))
        .and(query_param("schedule", "@daily"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "schedule": "0 0 * * *",
            "description": "Every day at 00:00 UTC",
            "next_runs": ["2026-12-05T00:00:00Z"]
        })))
        .mount(&server)
        .await;

    bb().args([
        "--token",
        "bb_live_cli",
        "--api-url",
        &server.uri(),
        "cron",
        "preview",
        "@daily",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("Every day at 00:00 UTC"));
}
