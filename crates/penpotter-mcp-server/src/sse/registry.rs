//! Session registry aggregate (specs/009-legacy-sse-transport, T008).
//!
//! The registry owns every open transport session and is the single
//! consistency boundary for capacity (FR-007), expiry (FR-008) and shutdown
//! (FR-017). Expiry decisions are a pure operation over an injected `Instant`,
//! so the domain is testable without timers.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use tokio::sync::{mpsc, watch};

use super::audit::{AuditKind, TransportAudit, TransportAuditEvent};
use super::session::{
    Limits, OutboundFrame, RejectionReason, TransportSession, TransportSessionId,
};

/// Why a session could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateError {
    CapacityReached,
    EntropyUnavailable,
}

/// Counter snapshot of the registry (FR-014 reporting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryStats {
    pub open: usize,
    pub total_opened: u64,
    pub total_rejected: u64,
}

/// A freshly created session plus the two receiver halves its stream needs.
pub struct CreatedSession {
    pub session: Arc<TransportSession>,
    pub frames: mpsc::Receiver<OutboundFrame>,
    pub shutdown: watch::Receiver<bool>,
}

/// One session that the registry closed, with the audit reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedSession {
    pub id: TransportSessionId,
    pub reason: RejectionReason,
}

struct Inner {
    sessions: HashMap<TransportSessionId, Arc<TransportSession>>,
    total_opened: u64,
    total_rejected: u64,
}

impl Inner {
    fn stats(&self) -> RegistryStats {
        RegistryStats {
            open: self.sessions.len(),
            total_opened: self.total_opened,
            total_rejected: self.total_rejected,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The session aggregate: capacity, expiry, lookup and shutdown.
pub struct SessionRegistry {
    limits: Limits,
    audit: Arc<dyn TransportAudit>,
    inner: Mutex<Inner>,
}

impl SessionRegistry {
    pub fn new(limits: Limits, audit: Arc<dyn TransportAudit>) -> Self {
        Self {
            limits,
            audit,
            inner: Mutex::new(Inner {
                sessions: HashMap::new(),
                total_opened: 0,
                total_rejected: 0,
            }),
        }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Creates a session; capacity is checked and inserted atomically.
    pub fn create(&self, now: Instant) -> Result<CreatedSession, CreateError> {
        let mut inner = lock(&self.inner);
        if inner.sessions.len() >= self.limits.max_sessions() {
            inner.total_rejected += 1;
            let stats = inner.stats();
            drop(inner);
            self.audit.record(&TransportAuditEvent::new(
                AuditKind::Rejected,
                Some(RejectionReason::Capacity.as_str()),
                stats.open,
                stats.total_opened,
                stats.total_rejected,
            ));
            return Err(CreateError::CapacityReached);
        }

        // Minted only after the capacity gate, so a full registry can never
        // surface an entropy failure instead of `CapacityReached`.
        let id = TransportSessionId::new_random().map_err(|_| CreateError::EntropyUnavailable)?;
        let (session, frames, shutdown) = TransportSession::open(id.clone(), now, self.limits);
        let session = Arc::new(session);
        inner.sessions.insert(id, Arc::clone(&session));
        inner.total_opened += 1;
        let stats = inner.stats();
        drop(inner);

        self.audit.record(&TransportAuditEvent::new(
            AuditKind::Opened,
            None,
            stats.open,
            stats.total_opened,
            stats.total_rejected,
        ));
        Ok(CreatedSession {
            session,
            frames,
            shutdown,
        })
    }

    pub fn lookup(&self, id: &TransportSessionId) -> Option<Arc<TransportSession>> {
        lock(&self.inner).sessions.get(id).cloned()
    }

    /// Removes a live session, ends its stream and audits the reason.
    /// Idempotent: a second call returns `None` and emits nothing.
    pub fn remove(
        &self,
        id: &TransportSessionId,
        reason: RejectionReason,
    ) -> Option<Arc<TransportSession>> {
        let (removed, stats) = {
            let mut inner = lock(&self.inner);
            let removed = inner.sessions.remove(id);
            (removed, inner.stats())
        };
        if let Some(session) = &removed {
            session.signal_shutdown();
            self.audit.record(&TransportAuditEvent::new(
                AuditKind::Closed,
                Some(reason.as_str()),
                stats.open,
                stats.total_opened,
                stats.total_rejected,
            ));
        }
        removed
    }

    /// Closes every session whose idle window or lifetime elapsed at `now`.
    pub fn sweep_at(&self, now: Instant) -> Vec<ClosedSession> {
        let (closed, to_signal, stats) = {
            let mut inner = lock(&self.inner);
            let expired: Vec<TransportSessionId> = inner
                .sessions
                .iter()
                .filter(|(_, session)| session.is_expired_at(now))
                .map(|(id, _)| id.clone())
                .collect();
            let mut closed = Vec::with_capacity(expired.len());
            let mut to_signal = Vec::with_capacity(expired.len());
            for id in expired {
                if let Some(session) = inner.sessions.remove(&id) {
                    let reason = if now >= session.expires_at() {
                        RejectionReason::MaxLifetime
                    } else {
                        RejectionReason::IdleTimeout
                    };
                    closed.push(ClosedSession { id, reason });
                    to_signal.push(session);
                }
            }
            (closed, to_signal, inner.stats())
        };
        for session in &to_signal {
            session.signal_shutdown();
        }
        for session in &closed {
            self.audit.record(&TransportAuditEvent::new(
                AuditKind::Closed,
                Some(session.reason.as_str()),
                stats.open,
                stats.total_opened,
                stats.total_rejected,
            ));
        }
        closed
    }

    /// Ends every open session (FR-017). Never waits on a response channel.
    pub fn close_all(&self, reason: RejectionReason) -> Vec<ClosedSession> {
        let (closed, stats) = {
            let mut inner = lock(&self.inner);
            let drained: Vec<(TransportSessionId, Arc<TransportSession>)> =
                inner.sessions.drain().collect();
            let closed: Vec<ClosedSession> = drained
                .iter()
                .map(|(id, _)| ClosedSession {
                    id: id.clone(),
                    reason,
                })
                .collect();
            for (_, session) in &drained {
                session.signal_shutdown();
            }
            (closed, inner.stats())
        };
        for session in &closed {
            self.audit.record(&TransportAuditEvent::new(
                AuditKind::Closed,
                Some(session.reason.as_str()),
                stats.open,
                stats.total_opened,
                stats.total_rejected,
            ));
        }
        closed
    }

    /// Counts and audits a rejection that never reached session creation
    /// (unknown session, unauthenticated, malformed body).
    pub fn record_rejection(&self, reason: RejectionReason) {
        let stats = {
            let mut inner = lock(&self.inner);
            inner.total_rejected += 1;
            inner.stats()
        };
        self.audit.record(&TransportAuditEvent::new(
            AuditKind::Rejected,
            Some(reason.as_str()),
            stats.open,
            stats.total_opened,
            stats.total_rejected,
        ));
    }

    pub fn snapshot(&self) -> RegistryStats {
        lock(&self.inner).stats()
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
