//! A short summary of the last session from `logs\play.log`: the frame rate
//! in the world, from the minute lines fervor's session watch writes
//! ("session watch ...: minute N: in the world 27.1 fps with ...").

use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub build: Option<String>,
    /// The in-world frame rate of each minute.
    pub minutes: Vec<f64>,
    /// The most of the card's memory in use, with the budget Windows gave
    /// the game at that moment.
    pub card: Option<CardMemory>,
}

/// The card's own memory in MB, as the engine's memory lines count it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardMemory {
    pub used: u64,
    pub budget: u64,
}

impl CardMemory {
    pub fn share(self) -> f32 {
        self.used as f32 / self.budget.max(1) as f32
    }
}

/// The memory line of the engine's report (`fervor_gpu::host`): "card memory,
/// the system's count: the card's own in use N MB of a budget of M MB".
fn card_memory(line: &str) -> Option<CardMemory> {
    let (_, rest) = line.split_once("the system's count: the card's own in use ")?;
    let (used, rest) = rest.split_once(" MB of a budget of ")?;
    let (budget, _) = rest.split_once(" MB")?;
    Some(CardMemory {
        used: used.parse().ok()?,
        budget: budget.parse().ok().filter(|n| *n > 0)?,
    })
}

impl Session {
    pub fn average(&self) -> Option<f64> {
        (!self.minutes.is_empty())
            .then(|| self.minutes.iter().sum::<f64>() / self.minutes.len() as f64)
    }
    pub fn lowest(&self) -> Option<f64> {
        self.minutes.iter().copied().reduce(f64::min)
    }
    pub fn highest(&self) -> Option<f64> {
        self.minutes.iter().copied().reduce(f64::max)
    }
}

use crate::console::plain;

pub fn parse(text: &str) -> Session {
    let mut s = Session {
        build: None,
        minutes: Vec::new(),
        card: None,
    };
    for raw in text.lines() {
        let line = plain(raw);
        if s.build.is_none()
            && let Some(rest) = line.strip_prefix("fervor ")
        {
            s.build = rest
                .trim()
                .strip_prefix("build ")
                .and_then(|b| b.split([' ', ',']).next())
                .map(str::to_owned);
        }
        if let Some(now) = card_memory(&line) {
            if s.card.is_none_or(|peak| now.used > peak.used) {
                s.card = Some(now);
            }
            continue;
        }
        let Some((_, after)) = line.split_once(": in the world ") else {
            continue;
        };
        if !line.contains("session watch") || !line.contains(": minute ") {
            continue;
        }
        if let Some(fps) = after
            .split_whitespace()
            .next()
            .and_then(|n| n.parse::<f64>().ok())
        {
            s.minutes.push(fps);
        }
    }
    s
}

/// The last session's summary, from `play.log` (or the error half a running
/// or interrupted session leaves in `play.log.err`).
pub fn last_session(root: &Path) -> Option<Session> {
    let logs = root.join("logs");
    let mut text = String::new();
    for name in ["play.log", "play.log.err"] {
        if let Ok(bytes) = std::fs::read(logs.join(name)) {
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
    }
    (!text.trim().is_empty()).then(|| parse(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_minutes_and_build_from_a_log_with_colour_codes() {
        let log = "fervor         build v1.3.1 (release line not named by the build), commit 01a5913403c7\n\
                   2026-12-11T23:45:36Z \u{1b}[32m INFO\u{1b}[0m fervor_gpu::sessionwatch: session watch (FERVOR_SESSION_WATCH=0 for none): minute 1: in the world 30.1 fps with 0.0 ms a frame\n\
                   2026-12-11T23:46:37Z  INFO fervor_gpu::sessionwatch: session watch: scene break 1 (3 s ...) and 20 s of the world since: before it 27.1 fps\n\
                   2026-12-11T23:47:37Z  INFO fervor_gpu::sessionwatch: session watch (FERVOR_SESSION_WATCH=0 for none): minute 2: in the world 22.6 fps with 0.0 ms a frame\n";
        let s = parse(log);
        assert_eq!(s.minutes, vec![30.1, 22.6]);
        assert_eq!(s.build.as_deref(), Some("v1.3.1"));
        assert_eq!(s.lowest(), Some(22.6));
        assert_eq!(s.highest(), Some(30.1));
        assert!((s.average().unwrap() - 26.35).abs() < 1e-9);
        assert_eq!(s.card, None);
    }

    #[test]
    fn the_peak_of_the_card_memory_keeps_the_budget_of_its_moment() {
        let line = |used: u32, budget: u32| {
            format!(
                "\u{1b}[2m2026-12-17T00:40:03Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m fervor_gpu::host:   card memory, the system's count: the card's own in use {used} MB of a budget of {budget} MB, the PC's shared with the card in use 7900 MB of 15469 MB\n"
            )
        };
        let log = line(683, 7122) + &line(6588, 6929) + &line(1599, 7122);
        let peak = CardMemory {
            used: 6588,
            budget: 6929,
        };
        assert_eq!(parse(&log).card, Some(peak));
        assert!((peak.share() - 0.9508).abs() < 1e-3);
        assert_eq!(parse(&line(5, 0)).card, None, "no budget, no share");
    }
}
