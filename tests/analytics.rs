#![cfg(all(feature = "analytics", not(target_arch = "wasm32")))]

use macroquad_toolkit::persistence::{
    delete_json_key, json_key_exists, load_string_key, save_json_key, save_string_key,
};
use macroquad_toolkit::prelude_analytics::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const IDS: &str = "analytics_ids";
const LEGACY_ID: &str = "analytics_installation_id";
const QUEUE: &str = "analytics_queue_v1";

struct Game(AnalyticsConfig);

impl Game {
    fn new(endpoint: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let game = format!(
            "macroquad_toolkit_analytics_test_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        Self(AnalyticsConfig::web(
            endpoint, "test-key", game, "0.1.0", "dev",
        ))
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        for key in [IDS, LEGACY_ID, QUEUE] {
            delete_json_key(&self.0.game, key).unwrap();
        }
    }
}

#[test]
fn config_and_run_reports_follow_the_intake_contract() {
    let settings = json!({
        "schema_version": 1,
        "endpoint": "https://example.test/events",
        "game": "test_game",
        "write_key": "test-key"
    });
    let config = AnalyticsConfig::from_json(&settings.to_string(), "0.1.0", "steam").unwrap();
    assert_eq!(config.platform, std::env::consts::OS);
    assert_eq!(config.source, "steam");
    assert!(AnalyticsConfig::from_json(&settings.to_string(), "bad version", "steam").is_err());
    assert!(validate_run_report(&json!({
        "player": {"thick_hide": 2}, "sets": ["blight"], "outcome": "died", "wave": 14
    }))
    .is_ok());
    for invalid in [
        json!([]),
        json!({"killer": "free text"}),
        json!({"player": {"0": 2}}),
        json!({"Player": 2}),
        json!({"player": {"build": []}}),
        json!({"sets": vec![true; 65]}),
        json!({"big": vec!["a".repeat(100); 64], "more": vec!["a".repeat(100); 64]}),
    ] {
        assert!(validate_run_report(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn launch_policy_and_opt_out_separately_control_storage() {
    let game = Game::new("https://example.test/events");
    let mut blocked = AnalyticsClient::with_collection(game.0.clone(), false, true);
    blocked.set_enabled(true);
    assert!(!blocked.is_enabled());
    assert!(!json_key_exists(&game.0.game, IDS));

    let mut client = AnalyticsClient::new(game.0.clone());
    assert_eq!(client.queued_count(), 1);
    client.run_ended(json!({"wave": 14})).unwrap();
    assert!(json_key_exists(&game.0.game, QUEUE));
    client.set_enabled(false);
    client.end_session();
    assert_eq!(client.queued_count(), 0);
    assert!(!json_key_exists(&game.0.game, QUEUE));
    client.set_enabled(true);
    assert_eq!(client.queued_count(), 1);
}

#[test]
fn sends_restored_run_reports_with_original_tags_and_tracks_foreground_time() {
    let (endpoint, requests, start) = intake(&[202, 202]);
    let game = Game::new(&endpoint);
    let mut previous = AnalyticsClient::new(game.0.clone());
    previous.run_started(json!({"mode": "normal"})).unwrap();
    assert!(previous.run_ended(json!({"killer": "free text"})).is_err());
    previous
        .run_ended(json!({"wave": 14, "player": {"thick_hide": 2}}))
        .unwrap();
    previous.end_session();
    previous.end_session();
    assert_eq!(previous.queued_count(), 6);
    drop(previous);

    let mut updated_config = game.0.clone();
    updated_config.version = "0.2.0".into();
    updated_config.heartbeat_seconds = 2.0;
    let mut client = AnalyticsClient::new(updated_config);
    assert_eq!(client.queued_count(), 6);
    client.milestone_once("first_run_finished");
    client.resume_run();
    client.update(1.0, false);
    client.update(1.0, true);
    client.update(1.0, true);
    assert_eq!(client.run_seconds(), 2);
    start.send(()).unwrap();
    let old = next_batch(&mut client, &requests);
    assert_eq!(old["schema_version"], 1);
    assert_eq!(old["game"], game.0.game);
    assert_eq!(old["version"], "0.1.0");
    assert_eq!(old["platform"], "web");
    assert_eq!(old["source"], "dev");
    let old_events = old["events"].as_array().unwrap();
    assert_eq!(old_events.len(), 5);
    assert_eq!(old_events[0]["event"], "run_started");
    assert_eq!(old_events[2]["event"], "run_ended");
    assert_eq!(old_events[2]["data"]["player"]["thick_hide"], 2);
    assert_eq!(old_events[4]["event"], "session_ended");
    let new = next_batch(&mut client, &requests);
    assert_eq!(new["version"], "0.2.0");
    let new_events = new["events"].as_array().unwrap();
    assert_eq!(new_events.len(), 2);
    assert_eq!(new_events[0]["event"], "session_started");
    assert_eq!(new_events[1]["event"], "session_heartbeat");
    assert_eq!(new_events[1]["active_seconds"], 2);
    assert_eq!(new_events[1]["session_elapsed_seconds"], 3);
    for event in old_events.iter().chain(new_events) {
        assert!(event.get("installation_id").is_none());
    }
    assert_ne!(old_events[0]["session_id"], new_events[0]["session_id"]);
    assert_ne!(old_events[0]["event_id"], new_events[0]["event_id"]);
    wait_until(&mut client, |client| {
        (client.queued_count() == 0).then_some(())
    });
    assert!(!json_key_exists(&game.0.game, QUEUE));
}

#[test]
fn a_permanent_id_from_an_older_build_is_erased_and_never_sent() {
    const OLD_ID: &str = "0123456789abcdef0123456789abcdef";
    let (endpoint, requests, start) = intake(&[202, 202]);
    let game = Game::new(&endpoint);
    let name = &game.0.game;
    save_json_key(
        name,
        IDS,
        &json!({"id": OLD_ID, "milestones": ["first_win"]}),
    )
    .unwrap();
    save_string_key(name, LEGACY_ID, OLD_ID).unwrap();
    save_json_key(
        name,
        QUEUE,
        &json!({"endpoint": endpoint, "events": [{
            "tags": {"version": "0.0.9", "platform": "web", "source": "dev"},
            "event": {
                "event_id": "old-1", "installation_id": OLD_ID, "session_id": "old",
                "event": "session_ended", "active_seconds": 5, "session_elapsed_seconds": 6
            }
        }]}),
    )
    .unwrap();

    // A launch that may not save leaves the files alone.
    drop(AnalyticsClient::with_collection(
        game.0.clone(),
        false,
        true,
    ));
    assert!(json_key_exists(name, LEGACY_ID));

    let mut client = AnalyticsClient::new(game.0.clone());
    assert!(!json_key_exists(name, LEGACY_ID));
    let saved = load_string_key(name, IDS).unwrap();
    assert!(!saved.contains(OLD_ID) && saved.contains("first_win"));
    client.milestone_once("first_win");
    assert_eq!(client.queued_count(), 2);
    start.send(()).unwrap();
    for _ in 0..2 {
        assert!(!next_batch(&mut client, &requests)
            .to_string()
            .contains(OLD_ID));
    }
}

#[test]
fn a_permanent_id_is_erased_even_with_sharing_switched_off() {
    let game = Game::new("https://example.test/events");
    save_json_key(
        &game.0.game,
        IDS,
        &json!({"id": "old-id", "milestones": []}),
    )
    .unwrap();
    save_string_key(&game.0.game, LEGACY_ID, "old-id").unwrap();
    let client = AnalyticsClient::with_collection(game.0.clone(), true, false);
    assert!(!client.is_enabled());
    assert!(!json_key_exists(&game.0.game, LEGACY_ID));
    assert!(!load_string_key(&game.0.game, IDS)
        .unwrap()
        .contains("old-id"));
}

#[test]
fn failed_batches_retry_with_the_same_ids_and_at_most_25_events() {
    let (endpoint, requests, start) = intake(&[503, 202, 202]);
    let game = Game::new(&endpoint);
    let mut client = AnalyticsClient::new(game.0.clone());
    for i in 0..30 {
        client.milestone(format!("progress_{i}"));
    }
    start.send(()).unwrap();
    let first = next_batch(&mut client, &requests);
    assert_eq!(first["events"].as_array().unwrap().len(), 25);
    assert_eq!(next_batch(&mut client, &requests), first);
    assert_eq!(
        next_batch(&mut client, &requests)["events"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    wait_until(&mut client, |client| {
        (client.queued_count() == 0).then_some(())
    });
}

fn intake(statuses: &'static [u16]) -> (String, Receiver<Value>, Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/events", listener.local_addr().unwrap());
    let (send, receive) = mpsc::channel();
    let (start, gate) = mpsc::channel();
    std::thread::spawn(move || {
        gate.recv().unwrap();
        for status in statuses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line.trim_end(), "POST /events HTTP/1.1");
            let mut key = false;
            let mut json_header = false;
            let mut length = 0;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                let (name, value) = line.trim_end().split_once(": ").unwrap();
                match name.to_ascii_lowercase().as_str() {
                    "x-webhatchery-analytics-key" => key = value == "test-key",
                    "content-type" => json_header = value == "application/json",
                    "content-length" => length = value.parse().unwrap(),
                    _ => {}
                }
            }
            assert!(key && json_header);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            send.send(serde_json::from_slice(&body).unwrap()).unwrap();
            let (reason, response) = if *status == 202 {
                ("Accepted", r#"{"success":true,"data":{"accepted":0}}"#)
            } else {
                ("Service Unavailable", r#"{"success":false}"#)
            };
            write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        }
    });
    (endpoint, receive, start)
}

fn next_batch(client: &mut AnalyticsClient, requests: &Receiver<Value>) -> Value {
    wait_until(client, |_| requests.try_recv().ok())
}

fn wait_until<T>(
    client: &mut AnalyticsClient,
    mut ready: impl FnMut(&AnalyticsClient) -> Option<T>,
) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        client.update(0.1, false);
        if let Some(value) = ready(client) {
            return value;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("Analytics did not finish before the timeout");
}
