//! Unit tests for the session registry aggregate (T008).

use super::*;
use crate::sse::audit::{AuditKind, TransportAudit, TransportAuditEvent};
use crate::sse::session::{OutboundFrame, OUTBOUND_CAPACITY};
use std::sync::Mutex;
use std::time::{Duration, Instant};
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
    // The first session is untouched.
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
    // Both watch channels saw the shutdown; the registry never touched the
    // (possibly full) response channels.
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

    // Shutdown must not touch the (full) response channel.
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
