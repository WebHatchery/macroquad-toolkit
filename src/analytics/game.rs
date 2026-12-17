//! Shared privacy and frame-loop policy for interactive games.

mod privacy;

use super::{launch_allows_collection, AnalyticsClient, AnalyticsConfig};
use macroquad::prelude::*;
use serde_json::json;

const INPUT_GRACE_SECONDS: f32 = 30.0;

/// A game's own definition of a finite attempt. Use session analytics alone
/// for games with an open-ended world or a persistent campaign.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Outside,
    Started {
        mode: &'static str,
    },
    Resumed {
        mode: &'static str,
    },
    Playing {
        mode: &'static str,
    },
    Paused,
    Suspended,
    Finished {
        outcome: &'static str,
        wave: Option<u32>,
    },
}

impl RunState {
    pub fn is_playing(self) -> bool {
        matches!(
            self,
            Self::Started { .. } | Self::Resumed { .. } | Self::Playing { .. }
        )
    }
}

/// Analytics for a game's regular interactive loop.
#[derive(Default)]
pub struct GameAnalytics {
    client: Option<AnalyticsClient>,
    recent_input: f32,
    reached_gameplay: bool,
    run: Option<&'static str>,
}

impl GameAnalytics {
    /// Call after automated launch branches and before the interactive loop.
    pub async fn start(json: &str, version: &str, allowed: bool, source: Option<&str>) -> Self {
        Self {
            client: Self::start_client(json, version, allowed, source).await,
            ..Self::default()
        }
    }

    /// Start with a game-owned preference instead of showing the shared
    /// analytics choice screen. The game owns the preference and its UI.
    pub async fn start_with_preference(
        json: &str,
        version: &str,
        allowed: bool,
        source: Option<&str>,
        enabled: bool,
    ) -> Self {
        Self {
            client: Self::start_client_with_preference(json, version, allowed, source, enabled),
            ..Self::default()
        }
    }

    /// Apply the shared privacy policy to games that manage their own events.
    pub async fn start_client(
        json: &str,
        version: &str,
        allowed: bool,
        source: Option<&str>,
    ) -> Option<AnalyticsClient> {
        if !allowed || !launch_allows_collection() {
            return None;
        }
        let host = privacy::host();
        if host.disabled {
            return None;
        }
        let config = match AnalyticsConfig::from_json(json, version, source.unwrap_or(host.source))
        {
            Ok(config) => config,
            Err(error) => {
                macroquad::logging::warn!("{}", error);
                return None;
            }
        };
        let enabled = privacy::choice(&config.game, host.configure).await;
        Some(AnalyticsClient::with_collection(config, true, enabled))
    }

    fn start_client_with_preference(
        json: &str,
        version: &str,
        allowed: bool,
        source: Option<&str>,
        enabled: bool,
    ) -> Option<AnalyticsClient> {
        if !allowed || !launch_allows_collection() {
            return None;
        }
        let host = privacy::host();
        if host.disabled {
            return None;
        }
        let config = match AnalyticsConfig::from_json(json, version, source.unwrap_or(host.source))
        {
            Ok(config) => config,
            Err(error) => {
                macroquad::logging::warn!("{}", error);
                return None;
            }
        };
        Some(AnalyticsClient::with_collection(config, true, enabled))
    }

    pub fn is_foreground() -> bool {
        privacy::foreground()
    }

    /// Count foreground gameplay for up to 30 seconds after direct input.
    pub fn update(&mut self, is_playing: bool) {
        let Some(client) = self.client.as_mut().filter(|client| client.is_enabled()) else {
            return;
        };
        let dt = get_frame_time();
        if !is_playing || !privacy::foreground() || dt > 1.0 {
            self.recent_input = 0.0;
        } else if has_input() {
            self.recent_input = INPUT_GRACE_SECONDS;
        } else {
            self.recent_input = (self.recent_input - dt.max(0.0)).max(0.0);
        }
        let active = is_playing && self.recent_input > 0.0;
        if active && !self.reached_gameplay {
            client.milestone_once("first_gameplay_entered");
            self.reached_gameplay = true;
        }
        client.update(dt, active);
    }

    /// Record a one-time, game-specific progression event.
    pub fn milestone_once(&mut self, name: &str) {
        if let Some(client) = self.client.as_mut() {
            client.milestone_once(name);
        }
    }

    /// Track transitions for a finite attempt independently of input or pause.
    /// Call before updating play time for the frame.
    pub fn observe_run(&mut self, state: RunState) {
        if matches!(state, RunState::Started { .. }) {
            self.finish_run("abandoned", None);
        }
        let Some(client) = self.client.as_mut().filter(|client| client.is_enabled()) else {
            return;
        };
        match state {
            RunState::Started { mode } | RunState::Playing { mode } if self.run.is_none() => {
                match client.run_started(json!({ "mode": mode })) {
                    Ok(()) => self.run = Some(mode),
                    Err(error) => macroquad::logging::warn!("{}", error),
                }
            }
            RunState::Resumed { mode } => {
                client.resume_run();
                self.run = Some(mode);
            }
            RunState::Finished { outcome, wave } => self.finish_run(outcome, wave),
            RunState::Outside => self.finish_run("abandoned", None),
            RunState::Suspended => self.run = None,
            RunState::Paused | RunState::Playing { .. } | RunState::Started { .. } => {}
        }
    }

    fn finish_run(&mut self, outcome: &'static str, wave: Option<u32>) {
        let (Some(mode), Some(client)) = (self.run.take(), self.client.as_mut()) else {
            return;
        };
        let mut report = json!({
            "mode": mode,
            "outcome": outcome,
            "seconds": client.run_seconds(),
        });
        if let Some(wave) = wave {
            report["wave"] = json!(wave);
        }
        if let Err(error) = client.run_ended(report) {
            macroquad::logging::warn!("{}", error);
        }
    }
}

impl Drop for GameAnalytics {
    fn drop(&mut self) {
        // A clean exit can leave a saved run to continue on the next launch.
        // Only game state transitions determine whether a run has finished.
        if let Some(client) = self.client.as_mut() {
            client.end_session();
            client.request_flush();
            client.update(0.0, false);
        }
    }
}

fn has_input() -> bool {
    is_any_key_down()
        || [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
            .into_iter()
            .any(is_mouse_button_down)
        || mouse_wheel() != (0.0, 0.0)
        || touches().iter().any(|touch| {
            matches!(
                touch.phase,
                TouchPhase::Started | TouchPhase::Moved | TouchPhase::Ended
            )
        })
}
