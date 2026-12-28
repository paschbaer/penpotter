//! Legacy-SSE domain scenarios: audit port, session types and the registry
//! aggregate (capacity, expiry, shutdown) over an injected clock.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use penpotter_mcp_server::sse::audit::{
    to_json_line, AuditKind, StderrAudit, TransportAudit, TransportAuditEvent,
};
use penpotter_mcp_server::sse::registry::{CreateError, SessionRegistry};
use penpotter_mcp_server::sse::session::{
    Limits, OutboundFrame, RejectionReason, SessionState, TransportSession, TransportSessionId,
    OUTBOUND_CAPACITY,
};
use tokio::sync::mpsc;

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

impl RecordingAudit {
    fn events(&self) -> Vec<TransportAuditEvent> {
        self.events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn reasons(&self, kind: AuditKind) -> Vec<Option<&'static str>> {
        self.events()
            .into_iter()
            .filter(|event| event.kind == kind)
            .map(|event| event.reason)
            .collect()
    }
}

fn limits(max: usize, idle_s: u64, life_s: u64) -> Limits {
    Limits::new(
        max,
        Duration::from_secs(idle_s),
        Duration::from_secs(life_s),
    )
    .expect("valid limits")
}

fn registry(limits: Limits) -> (SessionRegistry, Arc<RecordingAudit>) {
    let audit = Arc::new(RecordingAudit::default());
    (
        SessionRegistry::new(limits, Arc::clone(&audit) as Arc<dyn TransportAudit>),
        audit,
    )
}

// ---- audit port ----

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
    port.record(&TransportAuditEvent::new(AuditKind::Opened, None, 1, 1, 0));
}

// ---- session domain types ----

#[test]
fn ids_are_32_hex_chars_and_unique() {
    let mut seen = HashSet::new();
    for _ in 0..100 {
        let id = TransportSessionId::new_random().expect("entropy available");
        assert_eq!(id.as_str().len(), TransportSessionId::HEX_LEN);
        assert!(
            id.as_str().bytes().all(|b| b.is_ascii_hexdigit()),
            "{} is not hex",
            id.as_str()
        );
        assert!(seen.insert(id.as_str().to_string()), "duplicate id");
    }
}

#[test]
fn debug_never_prints_the_id() {
    let id = TransportSessionId::new_random().unwrap();
    let rendered = format!("{id:?}");
    assert_eq!(rendered, "<session>");
    assert!(!rendered.contains(id.as_str()));
}

#[test]
fn from_hex_accepts_only_32_hex_chars() {
    let valid = "0123456789abcdef0123456789abcdef";
    assert_eq!(TransportSessionId::from_hex(valid).unwrap().as_str(), valid);
    assert_eq!(
        TransportSessionId::from_hex(&valid.to_ascii_uppercase())
            .unwrap()
            .as_str(),
        valid
    );
    assert!(TransportSessionId::from_hex("short").is_none());
    assert!(TransportSessionId::from_hex(&"g".repeat(32)).is_none());
    assert!(TransportSessionId::from_hex(&"a".repeat(33)).is_none());
}

#[test]
fn limits_reject_zero_values() {
    assert!(Limits::new(0, Duration::from_secs(1), Duration::from_secs(1)).is_err());
    assert!(Limits::new(1, Duration::ZERO, Duration::from_secs(1)).is_err());
    assert!(Limits::new(1, Duration::from_secs(1), Duration::ZERO).is_err());
    assert!(Limits::new(
        1,
        Duration::from_secs(1),
        Duration::from_secs(31 * 24 * 60 * 60)
    )
    .is_err());
}

#[test]
fn defaults_match_the_documented_values() {
    let defaults = Limits::defaults();
    assert_eq!(defaults.max_sessions(), 32);
    assert_eq!(defaults.idle(), Duration::from_secs(15 * 60));
    assert_eq!(defaults.max_lifetime(), Duration::from_secs(8 * 60 * 60));
}

#[test]
fn touch_moves_the_idle_clock() {
    let now = Instant::now();
    let (session, _frames, _shutdown) =
        TransportSession::open(TransportSessionId::new_random().unwrap(), now, limits(4, 60, 600));
    let later = now + Duration::from_secs(30);
    session.touch(later);
    assert_eq!(session.last_activity(), later);
    assert!(!session.is_expired_at(later));
}

#[test]
fn idle_and_max_lifetime_expire_independently() {
    let now = Instant::now();
    let short_idle = Limits::new(4, Duration::from_secs(10), Duration::from_secs(600)).unwrap();
    let (idle_session, _f, _s) = TransportSession::open(
        TransportSessionId::new_random().unwrap(),
        now,
        short_idle,
    );
    assert!(!idle_session.is_expired_at(now + Duration::from_secs(9)));
    assert!(idle_session.is_expired_at(now + Duration::from_secs(10)));
    idle_session.touch(now + Duration::from_secs(9));
    assert!(!idle_session.is_expired_at(now + Duration::from_secs(15)));

    let short_life = Limits::new(4, Duration::from_secs(600), Duration::from_secs(20)).unwrap();
    let (life_session, _f, _s) = TransportSession::open(
        TransportSessionId::new_random().unwrap(),
        now,
        short_life,
    );
    life_session.touch(now + Duration::from_secs(19));
    assert!(life_session.is_expired_at(now + Duration::from_secs(20)));
}

#[test]
fn initialize_moves_to_active() {
    let now = Instant::now();
    let (session, _frames, _shutdown) =
        TransportSession::open(TransportSessionId::new_random().unwrap(), now, limits(4, 60, 600));
    assert_eq!(session.state(), SessionState::AwaitingInitialize);
    session.mark_initialized();
    assert_eq!(session.state(), SessionState::Active);
    session.mark_initialized();
    assert_eq!(session.state(), SessionState::Active);
}

#[test]
fn shutdown_signal_is_visible_to_the_stream() {
    let now = Instant::now();
    let (session, _frames, shutdown) =
        TransportSession::open(TransportSessionId::new_random().unwrap(), now, limits(4, 60, 600));
    assert!(!*shutdown.borrow());
    session.signal_shutdown();
    assert!(*shutdown.borrow());
}

#[test]
fn outbound_queue_is_bounded() {
    let now = Instant::now();
    let (session, _frames, _shutdown) =
        TransportSession::open(TransportSessionId::new_random().unwrap(), now, limits(4, 60, 600));
    let sender = session.outbound();
    for _ in 0..OUTBOUND_CAPACITY {
        sender
            .try_send(OutboundFrame::Response("{}".into()))
            .expect("queue has room");
    }
    assert!(matches!(
        sender.try_send(OutboundFrame::Progress("{}".into())),
        Err(mpsc::error::TrySendError::Full(_))
    ));
}

#[test]
fn rejection_reasons_have_stable_wire_strings() {
    assert_eq!(RejectionReason::Capacity.as_str(), "capacity");
    assert_eq!(RejectionReason::IdleTimeout.as_str(), "idle_timeout");
    assert_eq!(RejectionReason::MaxLifetime.as_str(), "max_lifetime");
    assert_eq!(
        RejectionReason::ClientDisconnect.as_str(),
        "client_disconnect"
    );
    assert_eq!(RejectionReason::Shutdown.as_str(), "shutdown");
    assert_eq!(RejectionReason::DeliveryFailed.as_str(), "delivery_failed");
    assert_eq!(
        RejectionReason::UnsupportedMedia.as_str(),
        "unsupported_media_type"
    );
}

// ---- registry aggregate ----

#[test]
fn create_registers_a_session_and_lookup_finds_it() {
    let (reg, audit) = registry(limits(4, 60, 600));
    let created = reg.create(Instant::now()).expect("capacity available");
    let id = created.session.id().clone();

    let found = reg.lookup(&id).expect("registered");
    assert_eq!(found.id(), &id);
    assert_eq!(reg.snapshot().open, 1);
    assert_eq!(audit.reasons(AuditKind::Opened), vec![None]);
}

#[test]
fn capacity_rejects_the_extra_session_and_audits_it() {
    let (reg, audit) = registry(limits(1, 60, 600));
    let first = reg.create(Instant::now()).expect("first fits");
    let second = reg.create(Instant::now());

    assert_eq!(second.err(), Some(CreateError::CapacityReached));
    assert_eq!(reg.snapshot().open, 1);
    assert_eq!(reg.snapshot().total_rejected, 1);
    assert_eq!(audit.reasons(AuditKind::Rejected), vec![Some("capacity")]);
    assert!(reg.lookup(first.session.id()).is_some());
}

#[test]
fn remove_is_idempotent_and_audits_the_disconnect() {
    let (reg, audit) = registry(limits(4, 60, 600));
    let created = reg.create(Instant::now()).unwrap();
    let id = created.session.id().clone();

    assert!(reg.remove(&id, RejectionReason::ClientDisconnect).is_some());
    assert!(reg.remove(&id, RejectionReason::ClientDisconnect).is_none());
    assert!(reg.lookup(&id).is_none());
    assert_eq!(
        audit.reasons(AuditKind::Closed),
        vec![Some("client_disconnect")]
    );
}

#[test]
fn sweep_closes_idle_sessions() {
    let now = Instant::now();
    let (reg, audit) = registry(limits(4, 10, 600));
    let created = reg.create(now).unwrap();
    let id = created.session.id().clone();

    assert!(reg.sweep_at(now + Duration::from_secs(9)).is_empty());
    let closed = reg.sweep_at(now + Duration::from_secs(10));
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].id, id);
    assert_eq!(closed[0].reason, RejectionReason::IdleTimeout);
    assert_eq!(reg.snapshot().open, 0);
    assert_eq!(audit.reasons(AuditKind::Closed), vec![Some("idle_timeout")]);
}

#[test]
fn sweep_closes_sessions_past_the_lifetime_even_when_touched() {
    let now = Instant::now();
    let (reg, audit) = registry(limits(4, 600, 20));
    let created = reg.create(now).unwrap();
    created.session.touch(now + Duration::from_secs(19));

    assert!(reg.sweep_at(now + Duration::from_secs(19)).is_empty());
    let closed = reg.sweep_at(now + Duration::from_secs(20));
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].reason, RejectionReason::MaxLifetime);
    assert_eq!(audit.reasons(AuditKind::Closed), vec![Some("max_lifetime")]);
}

#[test]
fn sweep_keeps_active_sessions() {
    let now = Instant::now();
    let (reg, _audit) = registry(limits(4, 10, 600));
    let created = reg.create(now).unwrap();
    created.session.touch(now + Duration::from_secs(9));

    assert!(reg.sweep_at(now + Duration::from_secs(15)).is_empty());
    assert_eq!(reg.snapshot().open, 1);
}

#[test]
fn close_all_ends_every_stream_and_keeps_counters() {
    let now = Instant::now();
    let (reg, audit) = registry(limits(4, 60, 600));
    let first = reg.create(now).unwrap();
    let second = reg.create(now).unwrap();

    let closed = reg.close_all(RejectionReason::Shutdown);
    assert_eq!(closed.len(), 2);
    assert_eq!(reg.snapshot().open, 0);
    assert_eq!(
        audit.reasons(AuditKind::Closed),
        vec![Some("shutdown"), Some("shutdown")]
    );
    assert!(*first.shutdown.borrow());
    assert!(*second.shutdown.borrow());
}

#[test]
fn a_session_at_both_limits_reports_max_lifetime() {
    let now = Instant::now();
    let (reg, _audit) = registry(limits(4, 10, 10));
    let _created = reg.create(now).unwrap();

    let closed = reg.sweep_at(now + Duration::from_secs(10));
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].reason, RejectionReason::MaxLifetime);
}

#[test]
fn close_all_does_not_wait_for_a_full_response_channel() {
    let (reg, _audit) = registry(limits(4, 60, 600));
    let created = reg.create(Instant::now()).unwrap();
    let sender = created.session.outbound();
    for _ in 0..OUTBOUND_CAPACITY {
        sender
            .try_send(OutboundFrame::Response("{}".into()))
            .expect("queue has room");
    }
    assert!(matches!(
        sender.try_send(OutboundFrame::Progress("{}".into())),
        Err(mpsc::error::TrySendError::Full(_))
    ));

    let closed = reg.close_all(RejectionReason::Shutdown);
    assert_eq!(closed.len(), 1);
    assert_eq!(reg.snapshot().open, 0);
    assert!(*created.shutdown.borrow());
}

#[test]
fn counters_track_openings_and_rejections() {
    let (reg, _audit) = registry(limits(1, 60, 600));
    let _first = reg.create(Instant::now()).unwrap();
    let _rejected = reg.create(Instant::now());
    reg.record_rejection(RejectionReason::Auth);

    let stats = reg.snapshot();
    assert_eq!(stats.open, 1);
    assert_eq!(stats.total_opened, 1);
    assert_eq!(stats.total_rejected, 2);
}

#[test]
fn record_rejection_audits_the_reason_without_opening_a_session() {
    let (reg, audit) = registry(limits(4, 60, 600));
    reg.record_rejection(RejectionReason::MalformedBody);

    assert_eq!(
        audit.reasons(AuditKind::Rejected),
        vec![Some("malformed_body")]
    );
    assert_eq!(reg.snapshot().open, 0);
}

#[test]
fn a_removed_id_is_never_revived() {
    let (reg, _audit) = registry(limits(4, 60, 600));
    let created = reg.create(Instant::now()).unwrap();
    let id = created.session.id().clone();
    reg.remove(&id, RejectionReason::ClientDisconnect);
    reg.sweep_at(Instant::now() + Duration::from_secs(3600));
    assert!(reg.lookup(&id).is_none());
    assert_eq!(reg.snapshot().open, 0);
}

#[test]
fn created_ids_are_unique() {
    let (reg, _audit) = registry(limits(4, 60, 600));
    let first = reg.create(Instant::now()).unwrap();
    let second = reg.create(Instant::now()).unwrap();
    assert_ne!(first.session.id(), second.session.id());
}
