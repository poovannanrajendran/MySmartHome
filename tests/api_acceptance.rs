use std::process::Command;

#[test]
fn api_requires_authentication_configuration_at_startup() {
    let output = Command::new(env!("CARGO_BIN_EXE_smarthome"))
        .arg("serve")
        .env_remove("SMARTHOME_API_TOKEN")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("API token is required"));
    let invalid = Command::new(env!("CARGO_BIN_EXE_smarthome"))
        .arg("serve")
        .env("SMARTHOME_API_TOKEN", "short")
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("API token is required"));
}

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use smarthome_cli::{
    api::{HistoryReader, router},
    storage::{HistoryCursor, HistoryObservation, HistoryPage},
};
use std::{io, sync::Arc};
use tower::ServiceExt;

struct Synthetic;
impl HistoryReader for Synthetic {
    fn read_filtered(
        &self,
        device: &str,
        source: &str,
        limit: usize,
        cursor: Option<(&str, &str)>,
        from: Option<&str>,
        to: Option<&str>,
    ) -> io::Result<HistoryPage> {
        assert!(from.is_none() && to.is_none());
        if source == "tuya_local" {
            return Err(io::Error::other("private database detail"));
        }
        assert_eq!(device, "00000000-0000-0000-0000-000000000001");
        assert_eq!(source, "simulator");
        assert_eq!(limit, 1);
        let second = cursor.is_some();
        Ok(HistoryPage {
            observations: vec![HistoryObservation {
                id: if second { "b" } else { "a" }.into(),
                observed_at: "2026-06-01T00:00:00.000000Z".into(),
                state: "waiting".into(),
                power_w: None,
            }],
            next_cursor: if second {
                None
            } else {
                Some(HistoryCursor {
                    time: "2026-06-01T00:00:00.000000Z".into(),
                    id: "a".into(),
                })
            },
        })
    }
}
#[test]
fn read_only_api_contract() {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(async {
        let app = router("test-token".into(), Arc::new(Synthetic));
        async fn request(app: &axum::Router, path: &str, token: Option<&str>, method: &str) -> (StatusCode, String) {
            let mut b = Request::builder().uri(path).method(method);
            if let Some(t) = token { b = b.header("authorization", t); }
            let r = app.clone().oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
            let status = r.status();
            let body = to_bytes(r.into_body(), 10000).await.unwrap();
            (status, String::from_utf8(body.to_vec()).unwrap())
        }
        assert_eq!(request(&app, "/api/v1/charging/sessions", None, "GET").await.0, StatusCode::UNAUTHORIZED);
        let base = "/api/v1/devices/00000000-0000-0000-0000-000000000001/telemetry";
        let response = app.clone().oneshot(Request::builder().uri(base).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["www-authenticate"], "Bearer");
        let body = to_bytes(response.into_body(), 10000).await.unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&body).unwrap()["error"], "unauthorized");
        assert_eq!(request(&app, "/health/live", None, "GET").await.0, StatusCode::OK);
        assert_eq!(request(&app, "/health/ready", None, "GET").await.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(request(&app, base, None, "GET").await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(request(&app, base, Some("Bearer wrong"), "GET").await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(request(&app, base, Some("Bearer test-token"), "GET").await.0, StatusCode::BAD_REQUEST);
        for q in ["?source=simulator&limit=0", "?source=simulator&cursor_time=bad&cursor_id=a", "?source=simulator&cursor_id=a"] {
            assert_eq!(request(&app, &format!("{base}{q}"), Some("Bearer test-token"), "GET").await.0, StatusCode::BAD_REQUEST);
        }
        let (code, body) = request(&app, &format!("{base}?source=simulator&limit=1"), Some("Bearer test-token"), "GET").await;
        assert_eq!(code, StatusCode::OK);
        let value: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["observations"][0]["id"], "a");
        assert_eq!(value["source"], "simulator");
        assert!(value["observations"][0]["power_w"].is_null());
        assert_eq!(value["next_cursor"]["id"], "a");
        let (code, body) = request(&app, &format!("{base}?source=simulator&limit=1&cursor_time=2026-06-01T00%3A00%3A00.000000Z&cursor_id=a"), Some("Bearer test-token"), "GET").await;
        assert_eq!(code, StatusCode::OK);
        let value: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["observations"][0]["id"], "b");
        assert!(value["next_cursor"].is_null());
        let (code, body) = request(&app, &format!("{base}?source=tuya_local"), Some("Bearer test-token"), "GET").await;
        assert_eq!(code, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!body.contains("private"));
        assert_eq!(request(&app, base, Some("Bearer test-token"), "POST").await.0, StatusCode::METHOD_NOT_ALLOWED);
    });
}
