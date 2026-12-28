//! Progress-stream scenarios: notification shape, emission order, bounded queue.

use penpotter_core::progress::ProgressEvent;
use penpotter_mcp_server::progress_stream::{
    progress_notification, progress_stream, CHANNEL_CAPACITY,
};
use serde_json::{json, Value};

fn event(progress: usize, total: usize, message: &str) -> ProgressEvent {
    ProgressEvent::new(progress, total, message)
}

#[test]
fn notification_echoes_token_progress_total_and_message() {
    let payload = progress_notification(&json!("verify-1"), &event(2, 5, "lint: succeeded"));
    let value: Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(value["jsonrpc"], json!("2.0"));
    assert_eq!(value["method"], json!("notifications/progress"));
    assert_eq!(value["params"]["progressToken"], json!("verify-1"));
    assert_eq!(value["params"]["progress"], json!(2));
    assert_eq!(value["params"]["total"], json!(5));
    assert_eq!(value["params"]["message"], json!("lint: succeeded"));
}

#[tokio::test]
async fn frames_arrive_in_emission_order_and_the_last_frame_is_kept() {
    let (factory, mut stream) = progress_stream();
    let last = stream.last_handle();
    let sink = factory(json!(7));
    sink(event(0, 2, "pending"));
    sink(event(1, 2, "a: started"));

    assert_eq!(
        stream.recv().await.unwrap(),
        progress_notification(&json!(7), &event(0, 2, "pending"))
    );
    assert_eq!(
        stream.recv().await.unwrap(),
        progress_notification(&json!(7), &event(1, 2, "a: started"))
    );
    let heartbeat = last.lock().unwrap().clone().unwrap();
    assert!(heartbeat.contains("\"progress\":1"), "{heartbeat}");
}

#[tokio::test]
async fn a_full_queue_drops_instead_of_blocking() {
    let (factory, mut stream) = progress_stream();
    let sink = factory(json!("t"));
    for index in 0..(CHANNEL_CAPACITY * 3) {
        sink(event(index, CHANNEL_CAPACITY * 3, "x"));
    }
    let mut drained = 0;
    while stream.try_recv().is_some() {
        drained += 1;
    }
    assert_eq!(
        drained, CHANNEL_CAPACITY,
        "bounded, never more than capacity"
    );
}

#[tokio::test]
async fn drain_returns_every_queued_frame_in_order() {
    let (factory, mut stream) = progress_stream();
    let sink = factory(json!(1));
    for index in 0..3 {
        sink(event(index, 3, "x"));
    }
    let frames = stream.drain();
    assert_eq!(frames.len(), 3);
    assert!(frames[0].contains("\"progress\":0"));
    assert!(frames[2].contains("\"progress\":2"));
    assert!(stream.drain().is_empty());
}

#[tokio::test]
async fn dropping_every_sink_closes_the_stream() {
    let (factory, mut stream) = progress_stream();
    let sink = factory(json!(1));
    sink(event(0, 1, "pending"));
    drop(sink);
    drop(factory);
    assert!(stream.recv().await.is_some());
    assert!(stream.recv().await.is_none(), "producers gone");
}
