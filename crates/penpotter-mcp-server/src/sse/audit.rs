//! Transport audit port (specs/009-legacy-sse-transport, T006).
//!
//! Emits one structured operational event per session open/close/reject. The
//! event shape is structurally free of session identifiers, access tokens and
//! message payloads (FR-014): there is no field to carry them.

use std::io::Write;

use serde_json::json;

/// What happened to a transport session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditKind {
    Opened,
    Closed,
    Rejected,
}

impl AuditKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Closed => "closed",
            Self::Rejected => "rejected",
        }
    }
}

/// One audit event. `reason` is a stable wire string from
/// [`super::session::RejectionReason::as_str`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportAuditEvent {
    pub kind: AuditKind,
    pub reason: Option<&'static str>,
    pub open_sessions: usize,
    pub total_opened: u64,
    pub total_rejected: u64,
}

impl TransportAuditEvent {
    pub fn new(
        kind: AuditKind,
        reason: Option<&'static str>,
        open_sessions: usize,
        total_opened: u64,
        total_rejected: u64,
    ) -> Self {
        Self {
            kind,
            reason,
            open_sessions,
            total_opened,
            total_rejected,
        }
    }
}

/// Secondary port: the registry and handlers depend on this abstraction, so a
/// test can observe events without touching stderr.
pub trait TransportAudit: Send + Sync {
    fn record(&self, event: &TransportAuditEvent);
}

/// Serializes an event as exactly one JSONL line (no identifiers by design).
pub fn to_json_line(event: &TransportAuditEvent) -> String {
    json!({
        "event": "transport_session",
        "kind": event.kind.as_str(),
        "reason": event.reason,
        "openSessions": event.open_sessions,
        "totalOpened": event.total_opened,
        "totalRejected": event.total_rejected,
    })
    .to_string()
}

/// Production adapter: one JSONL line on stderr, like the server's ready line.
pub struct StderrAudit;

impl TransportAudit for StderrAudit {
    fn record(&self, event: &TransportAuditEvent) {
        let line = to_json_line(event);
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{line}");
    }
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
