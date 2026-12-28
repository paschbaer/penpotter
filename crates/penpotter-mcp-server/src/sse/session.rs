//! Transport session domain types (specs/009-legacy-sse-transport, T005).
//!
//! A [`TransportSession`] is a protocol-level connection unit owned by the
//! session registry. It is explicitly **not** the Guidance workflow session
//! (FR-020), carries **no workspace binding** (FR-021) and is never persisted
//! (FR-017).

use std::fmt;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};

/// Bounded outbound queue depth (responses are reliable, progress is not).
pub const OUTBOUND_CAPACITY: usize = 64;

/// Opaque, cryptographically random session identifier (FR-002).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TransportSessionId(String);

impl TransportSessionId {
    /// Length of the hex representation (16 random bytes).
    pub const HEX_LEN: usize = 32;

    /// Mints a fresh identifier from 16 `getrandom` bytes.
    pub fn new_random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes)?;
        Ok(Self(hex(&bytes)))
    }

    /// Parses a hex identifier; anything but 32 hex characters is rejected.
    pub fn from_hex(value: &str) -> Option<Self> {
        if value.len() == Self::HEX_LEN && value.bytes().all(|b| b.is_ascii_hexdigit()) {
            Some(Self(value.to_ascii_lowercase()))
        } else {
            None
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for TransportSessionId {
    /// Never print the identifier: FR-014 keeps it out of logs and audits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<session>")
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Protocol state of a legacy session (FR-018).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    AwaitingInitialize,
    Active,
}

/// One outbound frame on the session stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundFrame {
    /// Progress notification; best-effort, may be dropped under backpressure.
    Progress(String),
    /// JSON-RPC response; reliable, a delivery failure closes the session.
    Response(String),
}

/// Why a session event happened (audit reason, FR-014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectionReason {
    Capacity,
    Auth,
    NotAcceptable,
    UnknownSession,
    MalformedBody,
    UnsupportedMedia,
    NotInitialized,
    DeliveryFailed,
    IdleTimeout,
    MaxLifetime,
    ClientDisconnect,
    Shutdown,
}

impl RejectionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Capacity => "capacity",
            Self::Auth => "auth",
            Self::NotAcceptable => "not_acceptable",
            Self::UnknownSession => "unknown_session",
            Self::MalformedBody => "malformed_body",
            Self::UnsupportedMedia => "unsupported_media_type",
            Self::NotInitialized => "not_initialized",
            Self::DeliveryFailed => "delivery_failed",
            Self::IdleTimeout => "idle_timeout",
            Self::MaxLifetime => "max_lifetime",
            Self::ClientDisconnect => "client_disconnect",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Resource limits of the registry (FR-007/FR-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    max_sessions: usize,
    idle: Duration,
    max_lifetime: Duration,
}

/// A rejected limit table; the message names the offending field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitsError(pub &'static str);

impl fmt::Display for LimitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid session limits: {}", self.0)
    }
}

impl std::error::Error for LimitsError {}

impl Limits {
    pub const DEFAULT_MAX_SESSIONS: usize = 32;
    pub const DEFAULT_IDLE: Duration = Duration::from_secs(15 * 60);
    pub const DEFAULT_MAX_LIFETIME: Duration = Duration::from_secs(8 * 60 * 60);

    /// `max_sessions > 0`, `idle > 0`, `max_lifetime > 0`.
    pub fn new(
        max_sessions: usize,
        idle: Duration,
        max_lifetime: Duration,
    ) -> Result<Self, LimitsError> {
        if max_sessions == 0 {
            return Err(LimitsError("max_sessions must be greater than zero"));
        }
        if idle.is_zero() {
            return Err(LimitsError("idle must be greater than zero"));
        }
        if max_lifetime.is_zero() {
            return Err(LimitsError("max_lifetime must be greater than zero"));
        }
        if max_lifetime > Duration::from_secs(30 * 24 * 60 * 60) {
            return Err(LimitsError("max_lifetime must not exceed 30 days"));
        }
        Ok(Self {
            max_sessions,
            idle,
            max_lifetime,
        })
    }

    pub fn defaults() -> Self {
        Self {
            max_sessions: Self::DEFAULT_MAX_SESSIONS,
            idle: Self::DEFAULT_IDLE,
            max_lifetime: Self::DEFAULT_MAX_LIFETIME,
        }
    }

    pub fn max_sessions(self) -> usize {
        self.max_sessions
    }

    pub fn idle(self) -> Duration {
        self.idle
    }

    pub fn max_lifetime(self) -> Duration {
        self.max_lifetime
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One legacy transport session.
pub struct TransportSession {
    id: TransportSessionId,
    opened_at: Instant,
    expires_at: Instant,
    limits: Limits,
    last_activity: Mutex<Instant>,
    state: Mutex<SessionState>,
    outbound: mpsc::Sender<OutboundFrame>,
    shutdown: watch::Sender<bool>,
}

impl TransportSession {
    /// Creates the session and the two receiver halves the stream needs.
    pub fn open(
        id: TransportSessionId,
        now: Instant,
        limits: Limits,
    ) -> (Self, mpsc::Receiver<OutboundFrame>, watch::Receiver<bool>) {
        let (outbound, frames) = mpsc::channel(OUTBOUND_CAPACITY);
        let (shutdown, shutdown_rx) = watch::channel(false);
        let session = Self {
            id,
            opened_at: now,
            expires_at: now + limits.max_lifetime(),
            limits,
            last_activity: Mutex::new(now),
            state: Mutex::new(SessionState::AwaitingInitialize),
            outbound,
            shutdown,
        };
        (session, frames, shutdown_rx)
    }

    pub fn id(&self) -> &TransportSessionId {
        &self.id
    }

    pub fn opened_at(&self) -> Instant {
        self.opened_at
    }

    pub fn expires_at(&self) -> Instant {
        self.expires_at
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn last_activity(&self) -> Instant {
        *lock(&self.last_activity)
    }

    /// Records an accepted inbound message (FR-008 idle clock).
    pub fn touch(&self, now: Instant) {
        *lock(&self.last_activity) = now;
    }

    pub fn state(&self) -> SessionState {
        *lock(&self.state)
    }

    /// Marks the `initialize` handshake as answered (FR-018).
    pub fn mark_initialized(&self) {
        *lock(&self.state) = SessionState::Active;
    }

    pub fn outbound(&self) -> mpsc::Sender<OutboundFrame> {
        self.outbound.clone()
    }

    /// Deterministically ends the stream through the watch channel.
    pub fn signal_shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    /// True when the idle window or the absolute lifetime has elapsed.
    pub fn is_expired_at(&self, now: Instant) -> bool {
        if now >= self.expires_at {
            return true;
        }
        now.saturating_duration_since(self.last_activity()) >= self.limits.idle()
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
