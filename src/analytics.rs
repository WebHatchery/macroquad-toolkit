//! Anonymous Hatchery Signals telemetry for native and WebGL games.
//!
//! Keep one client per game, call `update` from the frame loop, and pass the
//! game's foreground play state. Run reports, milestones, completion events
//! and session ends are retained locally until the intake acknowledges them.

mod config;
mod game;
mod protocol;
mod storage;

pub use config::AnalyticsConfig;
pub use game::{GameAnalytics, RunState};
pub use protocol::{validate_run_report, AnalyticsEventName};

use crate::net::{HttpClient, Pending};
use protocol::{identifier, BuildTags, Event, EventBatch, IngestEnvelope, QueuedEvent};
use serde_json::Value;
use std::collections::VecDeque;
use storage::Installation;

const SCHEMA_VERSION: u8 = 1;
const MAX_QUEUE: usize = 100;
const MAX_BATCH: usize = 25;
const MAX_SECONDS: u64 = 31_536_000;
const REQUEST_TIMEOUT_SECONDS: f32 = 8.0;
const RETRY_SECONDS: f32 = 15.0;

#[derive(Default)]
struct Session {
    id: String,
    sequence: u64,
    active_seconds: f64,
    elapsed_seconds: f64,
    run_seconds: f64,
    heartbeat_elapsed: f32,
    ended: bool,
}

pub struct AnalyticsClient {
    config: AnalyticsConfig,
    tags: BuildTags,
    http: HttpClient,
    allowed: bool,
    installation: Option<Installation>,
    session: Session,
    queue: VecDeque<QueuedEvent>,
    in_flight: Option<(usize, Pending<IngestEnvelope>)>,
    flush_elapsed: f32,
    retry_remaining: f32,
    flush_requested: bool,
}

impl AnalyticsClient {
    /// Start collection for a game that already checked its launch and privacy settings.
    pub fn new(config: AnalyticsConfig) -> Self {
        Self::with_collection(config, true, true)
    }

    /// `allowed` is the launch policy, including capture and headless modes.
    /// `enabled` is the player's persisted preference. Native `--no-analytics`
    /// and `--no-save` also disable collection for the whole launch.
    pub fn with_collection(config: AnalyticsConfig, allowed: bool, enabled: bool) -> Self {
        let allowed = allowed
            && launch_allows_collection()
            && match config.validate() {
                Ok(()) => true,
                Err(error) => {
                    macroquad::logging::warn!("{}", error);
                    false
                }
            };
        let tags = BuildTags {
            version: config.version.clone(),
            platform: config.platform.clone(),
            source: config.source.clone(),
        };
        let http = HttpClient::new(&config.endpoint)
            .with_header("X-WebHatchery-Analytics-Key", config.write_key.clone());
        let mut client = Self {
            config,
            tags,
            http,
            allowed,
            installation: None,
            session: Session::default(),
            queue: VecDeque::new(),
            in_flight: None,
            flush_elapsed: 0.0,
            retry_remaining: 0.0,
            flush_requested: false,
        };
        client.set_enabled(enabled);
        client
    }

    pub fn is_enabled(&self) -> bool {
        self.installation.is_some()
    }

    /// Apply the player's setting. Disabling discards unsent events and stops
    /// retries. A request already handed to the transport can still arrive.
    /// Re-enabling starts a new session with the same anonymous installation ID.
    pub fn set_enabled(&mut self, enabled: bool) {
        if !self.allowed {
            return;
        }
        if !enabled {
            self.installation = None;
            self.queue.clear();
            self.in_flight = None;
            self.save_queue();
            return;
        }
        if self.is_enabled() {
            return;
        }
        let Some(id) = storage::random_id() else {
            macroquad::logging::warn!("Could not generate an analytics session ID");
            return;
        };
        let Some(installation) = storage::installation(&self.config.game) else {
            macroquad::logging::warn!("Could not generate an analytics installation ID");
            return;
        };
        self.installation = Some(installation);
        self.session = Session {
            id,
            ..Session::default()
        };
        self.queue = storage::load_queue(&self.config.game, &self.config.endpoint);
        self.queue.truncate(MAX_QUEUE);
        self.flush_elapsed = 0.0;
        self.retry_remaining = 0.0;
        self.emit(AnalyticsEventName::SessionStarted, None, None);
        self.request_flush();
    }

    /// Advance delivery and time counters using unscaled frame seconds.
    /// Report active play only when the game is in the foreground.
    pub fn update(&mut self, dt: f32, is_active: bool) {
        if !self.is_enabled() {
            return;
        }
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.flush_elapsed += dt;
        self.retry_remaining = (self.retry_remaining - dt).max(0.0);
        if !self.session.ended {
            self.session.elapsed_seconds += f64::from(dt);
            if is_active {
                self.session.active_seconds += f64::from(dt);
                self.session.run_seconds += f64::from(dt);
                self.session.heartbeat_elapsed += dt;
                let interval = self.config.heartbeat_seconds.max(1.0);
                if self.session.heartbeat_elapsed >= interval {
                    self.session.heartbeat_elapsed -= interval;
                    self.emit(AnalyticsEventName::SessionHeartbeat, None, None);
                }
            }
        }

        self.poll_request(dt);
        let periodic_flush = self.flush_elapsed >= self.config.flush_seconds.max(1.0);
        if self.in_flight.is_none()
            && self.retry_remaining <= 0.0
            && !self.queue.is_empty()
            && (periodic_flush || self.flush_requested)
        {
            self.begin_flush();
        }
    }

    /// Send a stable ID that describes a meaningful progression moment.
    /// IDs outside the portal's allowed alphabet or length are ignored.
    pub fn milestone(&mut self, name: impl Into<String>) {
        let name = name.into();
        if !name.is_empty() && identifier(&name, 100) {
            self.track(AnalyticsEventName::Milestone, Some(name), None);
        }
    }

    /// Send this milestone at most once per installation, including across launches.
    pub fn milestone_once(&mut self, name: impl Into<String>) {
        let name = name.into();
        if name.is_empty() || !identifier(&name, 100) {
            return;
        }
        let Some(installation) = self.installation.as_mut().filter(|_| !self.session.ended) else {
            return;
        };
        if installation.milestones.insert(name.clone()) {
            storage::save_installation(&self.config.game, installation);
            self.milestone(name);
        }
    }

    /// Start the run clock and enqueue a validated report.
    pub fn run_started(&mut self, report: Value) -> Result<(), String> {
        validate_run_report(&report)?;
        self.resume_run();
        self.track(AnalyticsEventName::RunStarted, None, Some(report));
        self.milestone_once("first_run_started");
        Ok(())
    }

    /// Restart the active-time clock when continuing a saved run.
    pub fn resume_run(&mut self) {
        self.session.run_seconds = 0.0;
    }

    /// Active seconds since the last run start or resume.
    pub fn run_seconds(&self) -> u64 {
        seconds(self.session.run_seconds)
    }

    /// Enqueue a report for a run that ended. Games supply their own outcome
    /// and other dashboard fields, such as `"seconds": client.run_seconds()`.
    pub fn run_ended(&mut self, report: Value) -> Result<(), String> {
        validate_run_report(&report)?;
        self.track(AnalyticsEventName::RunEnded, None, Some(report));
        self.milestone_once("first_run_finished");
        Ok(())
    }

    pub fn demo_completed(&mut self) {
        self.track(AnalyticsEventName::DemoCompleted, None, None);
    }

    pub fn full_game_clicked(&mut self) {
        self.track(AnalyticsEventName::FullGameClicked, None, None);
    }

    pub fn game_completed(&mut self) {
        self.track(AnalyticsEventName::GameCompleted, None, None);
    }

    /// Retain the session end for delivery on a later frame or the next launch.
    pub fn end_session(&mut self) {
        if self.is_enabled() && !self.session.ended {
            self.track(AnalyticsEventName::SessionEnded, None, None);
            self.session.ended = true;
        }
    }

    pub fn request_flush(&mut self) {
        self.flush_requested = true;
    }

    /// Number of unsent or unacknowledged events.
    pub fn queued_count(&self) -> usize {
        self.queue.len()
    }

    fn track(&mut self, event: AnalyticsEventName, value: Option<String>, data: Option<Value>) {
        if !self.session.ended {
            self.emit(event, value, data);
            self.request_flush();
        }
    }

    fn emit(&mut self, event: AnalyticsEventName, value: Option<String>, data: Option<Value>) {
        let Some(installation) = &self.installation else {
            return;
        };
        let mut retained_changed = event.is_retained();
        if self.queue.len() >= MAX_QUEUE {
            let sending = self.in_flight.as_ref().map_or(0, |(count, _)| *count);
            let disposable = self
                .queue
                .iter()
                .enumerate()
                .skip(sending)
                .find_map(|(index, entry)| (!entry.event.event.is_retained()).then_some(index));
            if disposable.is_none() && !retained_changed {
                return;
            }
            if let Some(removed) = self.queue.remove(disposable.unwrap_or(sending)) {
                retained_changed |= removed.event.event.is_retained();
            }
        }
        self.session.sequence += 1;
        self.queue.push_back(QueuedEvent {
            tags: self.tags.clone(),
            event: Event {
                event_id: format!("{}-{:x}", self.session.id, self.session.sequence),
                installation_id: installation.id.clone(),
                session_id: self.session.id.clone(),
                event,
                value,
                data,
                active_seconds: seconds(self.session.active_seconds),
                session_elapsed_seconds: seconds(self.session.elapsed_seconds),
            },
        });
        if retained_changed {
            self.save_queue();
        }
    }

    fn begin_flush(&mut self) {
        let tags = &self.queue[0].tags;
        let events: Vec<_> = self
            .queue
            .iter()
            .take(MAX_BATCH)
            .take_while(|item| &item.tags == tags)
            .map(|item| &item.event)
            .collect();
        let count = events.len();
        let batch = EventBatch {
            schema_version: SCHEMA_VERSION,
            game: &self.config.game,
            tags,
            events,
        };
        self.in_flight = Some((count, self.http.post_json("", &batch)));
        self.flush_elapsed = 0.0;
        self.flush_requested = false;
    }

    fn poll_request(&mut self, dt: f32) {
        let Some((count, pending)) = &mut self.in_flight else {
            return;
        };
        let Some(result) = pending.poll_timed(dt, REQUEST_TIMEOUT_SECONDS) else {
            return;
        };
        let count = *count;
        self.in_flight = None;
        match result {
            Ok(envelope) if envelope.success => {
                let mut retained_changed = false;
                for queued in self.queue.drain(..count) {
                    retained_changed |= queued.event.event.is_retained();
                }
                if retained_changed {
                    self.save_queue();
                }
            }
            _ => self.retry_remaining = RETRY_SECONDS,
        }
        self.flush_requested = !self.queue.is_empty();
    }

    fn save_queue(&self) {
        storage::save_queue(&self.config.game, &self.config.endpoint, &self.queue);
    }
}

fn seconds(value: f64) -> u64 {
    (value as u64).min(MAX_SECONDS)
}

fn launch_allows_collection() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        !std::env::args_os().any(|arg| arg == "--no-analytics" || arg == "--no-save")
    }
    #[cfg(target_arch = "wasm32")]
    {
        true
    }
}
