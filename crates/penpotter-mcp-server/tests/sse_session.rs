//! Session domain scenarios: opaque identifiers, limits, expiry clocks and
//! the bounded outbound queue.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use penpotter_mcp_server::sse::session::{
    Limits, OutboundFrame, RejectionReason, SessionState, TransportSession,
    TransportSessionId, OUTBOUND_CAPACITY,
};
use tokio::sync::mpsc;

fn limits(max: usize, idle_s: u64, life_s: u64) -> Limits {
    Limits::new(
        max,
        Duration::from_secs(idle_s),
        Duration::from_secs(life_s),
    )
    .expect("valid limits")
}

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

