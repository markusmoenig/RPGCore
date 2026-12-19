//! Renderer-independent appearance settings. All timestamps use the host's
//! authoritative simulation clock in milliseconds. Sampling is stateless.
use serde::{Deserialize, Serialize};

pub type StyleId = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    #[default]
    Instant,
    Fade,
    Blend,
}

/// Entry settings belong to the destination. Color is packed 0xRRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration_ms: u32,
    pub color: u32,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            kind: TransitionKind::Instant,
            duration_ms: 800,
            color: 0,
        }
    }
}

impl Transition {
    pub fn valid(self) -> bool {
        self.color <= 0xffffff && self.duration_ms <= 60_000
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapVisual {
    /// None follows the project's current default.
    pub style: Option<StyleId>,
    pub outdoors: bool,
    pub entry: Transition,
}

impl MapVisual {
    pub fn resolve(self, project: StyleId) -> StyleId {
        self.style.unwrap_or(project)
    }
}

/// Endpoints may be map IDs, style IDs or a host-specific combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline<T> {
    pub from: T,
    pub to: T,
    pub start_ms: u64,
    pub transition: Transition,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Mix from the source (0) to the destination (1).
    pub mix: f32,
    /// Apply the fade color after mixing the scenes.
    pub cover: f32,
    pub finished: bool,
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl<T> Timeline<T> {
    pub fn sample(&self, now_ms: u64) -> Sample {
        let duration = u64::from(self.transition.duration_ms);
        let elapsed = now_ms.saturating_sub(self.start_ms);
        if now_ms < self.start_ms {
            return Sample {
                mix: 0.,
                cover: 0.,
                finished: false,
            };
        }
        if elapsed >= duration || self.transition.kind == TransitionKind::Instant {
            return Sample {
                mix: 1.,
                cover: 0.,
                finished: true,
            };
        }
        let t = elapsed as f32 / duration as f32;
        let (mix, cover) = match self.transition.kind {
            TransitionKind::Fade => (if t < 0.5 { 0. } else { 1. }, smooth(t.min(1. - t) * 2.)),
            _ => (smooth(t), 0.),
        };
        Sample {
            mix,
            cover,
            finished: false,
        }
    }
}

/// A single clock anchor for the world. Zero ms per minute freezes time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldClock {
    pub start_ms: u64,
    pub minute: u16,
    pub ms_per_minute: u32,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            start_ms: 0,
            minute: 720,
            ms_per_minute: 1000,
        }
    }
}

impl WorldClock {
    pub fn minute_at(self, now_ms: u64) -> f32 {
        let rate = u64::from(self.ms_per_minute);
        let elapsed = now_ms.saturating_sub(self.start_ms);
        let offset = if rate == 0 {
            0.
        } else {
            (elapsed % (1440 * rate)) as f64 / rate as f64
        };
        ((f64::from(self.minute) + offset) % 1440.) as f32 % 1440.
    }
}

/// Two-hour twilight windows centered on 06:00 and 18:00.
pub fn daylight(minute: f32) -> f32 {
    smooth(((420. - (minute.rem_euclid(1440.) - 720.).abs()) / 120.).clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_from_a_serialized_event() {
        let mut event = Timeline {
            from: 14u32,
            to: 2,
            start_ms: 1000,
            transition: Transition {
                kind: TransitionKind::Fade,
                ..Default::default()
            },
        };
        let late: Timeline<u32> =
            serde_json::from_str(&serde_json::to_string(&event).unwrap()).unwrap();
        assert_eq!(late.sample(1600), event.sample(1600));
        assert_eq!(late.sample(999).mix, 0.);
        assert_eq!(late.sample(1200).cover, 0.5);
        assert_eq!(late.sample(1400).cover, 1.);
        assert_eq!(late.sample(1600).mix, 1.);
        assert!(late.sample(u64::MAX).finished);
        event.transition.kind = TransitionKind::Blend;
        assert_eq!(event.sample(1400).mix, 0.5);
        assert_eq!(event.sample(1400).cover, 0.);
        event.transition.duration_ms = 0;
        assert!(event.sample(1000).finished);
        event.transition = Transition::default();
        assert!(event.sample(1000).finished);
    }

    #[test]
    fn clock_wraps_without_accumulating_frame_time() {
        let mut clock = WorldClock {
            start_ms: 50,
            minute: 1439,
            ..Default::default()
        };
        assert_eq!(clock.minute_at(0), 1439.);
        assert_eq!(clock.minute_at(1050), 0.);
        assert_eq!(clock.minute_at(1_441_550), 0.5);
        assert!((0.0..1440.).contains(&clock.minute_at(u64::MAX)));
        clock.ms_per_minute = 0;
        assert_eq!(clock.minute_at(u64::MAX), 1439.);
        assert_eq!(
            [300., 360., 420., 720., 1020., 1080., 1140.].map(daylight),
            [0., 0.5, 1., 1., 1., 0.5, 0.]
        );
    }

    #[test]
    fn inherited_style_is_resolved_at_use() {
        let mut settings: MapVisual = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.resolve(42), 42);
        settings.style = Some(3);
        assert_eq!(settings.resolve(42), 3);
    }
}
