//! Unit tests for the transport audit port (T006).

use super::*;
use std::sync::Mutex;

#[derive(Default)]
struct RecordingAudit {
    events: Mutex<Vec<TransportAuditEvent>>,
}

impl TransportAudit for RecordingAudit {
    fn record(&self, event: &TransportAuditEvent) {
        self.events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(event.clone());
    }
}

#[test]
fn a_json_line_carries_kind_reason_and_counters() {
    let event = TransportAuditEvent::new(AuditKind::Rejected, Some("capacity"), 32, 100, 7);
    let line = to_json_line(&event);
    let value: serde_json::Value = serde_json::from_str(&line).expect("valid JSONL");
    assert_eq!(value["event"], "transport_session");
    assert_eq!(value["kind"], "rejected");
    assert_eq!(value["reason"], "capacity");
    assert_eq!(value["openSessions"], 32);
    assert_eq!(value["totalOpened"], 100);
    assert_eq!(value["totalRejected"], 7);
}

#[test]
fn a_closed_event_without_reason_serializes_null() {
    let event = TransportAuditEvent::new(AuditKind::Closed, None, 0, 1, 0);
    let value: serde_json::Value = serde_json::from_str(&to_json_line(&event)).unwrap();
    assert!(value["reason"].is_null());
}

#[test]
fn the_event_shape_has_no_identifier_or_secret_fields() {
    let event = TransportAuditEvent::new(AuditKind::Opened, None, 1, 1, 0);
    let line = to_json_line(&event);
    for forbidden in [
        "sessionId",
        "session_id",
        "token",
        "authorization",
        "client",
    ] {
        assert!(
            !line
                .to_ascii_lowercase()
                .contains(&forbidden.to_ascii_lowercase()),
            "audit line must not contain {forbidden}: {line}"
        );
    }
}

#[test]
fn the_port_is_object_safe_and_records() {
    let audit = RecordingAudit::default();
    let port: &dyn TransportAudit = &audit;
    port.record(&TransportAuditEvent::new(
        AuditKind::Closed,
        Some("shutdown"),
        0,
        3,
        1,
    ));
    let events = audit.events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AuditKind::Closed);
    assert_eq!(events[0].reason, Some("shutdown"));
    assert_eq!(events[0].total_opened, 3);
}

#[test]
fn stderr_audit_implements_the_port() {
    let port: Box<dyn TransportAudit> = Box::new(StderrAudit);
    // Emitting is side-effect-only; the assertion is that the call is possible
    // through the trait object without panicking.
    port.record(&TransportAuditEvent::new(AuditKind::Opened, None, 1, 1, 0));
}
