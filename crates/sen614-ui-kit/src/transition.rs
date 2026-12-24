use std::time::{Duration, Instant};

use iced::{Color, Subscription};

const DURATION: Duration = Duration::from_millis(380);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Console-style port switch transition shared by Hermes and Fusion.
///
/// The transition only requests animation frames while it is active; idle
/// screens keep their normal low-frequency subscriptions.
#[derive(Debug, Default)]
pub struct Transition {
    started: Option<(Instant, i8)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub active: bool,
    pub progress: f32,
    pub direction: i8,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            active: false,
            progress: 1.0,
            direction: 1,
        }
    }
}

impl Frame {
    pub fn slide_x(&self, distance: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        (1.0 - self.progress) * distance * f32::from(self.direction)
    }

    pub fn opacity(&self) -> f32 {
        if self.active {
            0.2 + 0.8 * self.progress
        } else {
            1.0
        }
    }

    pub fn scale(&self) -> f32 {
        if self.active {
            1.0 + 0.07 * (1.0 - self.progress)
        } else {
            1.0
        }
    }

    pub fn detail_alpha(&self) -> f32 {
        if self.active {
            0.15 + 0.85 * self.progress
        } else {
            1.0
        }
    }
}

impl Transition {
    pub fn start(&mut self, direction: i8) {
        let direction = if direction < 0 { -1 } else { 1 };
        self.started = Some((Instant::now(), direction));
    }

    pub fn is_active(&self) -> bool {
        self.is_active_at(Instant::now())
    }

    pub fn frame(&self) -> Frame {
        self.frame_at(Instant::now())
    }

    fn is_active_at(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|(started, _)| now.duration_since(started) < DURATION)
    }

    fn frame_at(&self, now: Instant) -> Frame {
        let Some((started, direction)) = self.started else {
            return Frame::default();
        };
        let elapsed = now.duration_since(started);
        if elapsed >= DURATION {
            return Frame {
                active: false,
                progress: 1.0,
                direction,
            };
        }
        let raw = (elapsed.as_secs_f32() / DURATION.as_secs_f32()).clamp(0.0, 1.0);
        let progress = 1.0 - (1.0 - raw).powi(3);
        Frame {
            active: true,
            progress,
            direction,
        }
    }
}

pub fn tick_subscription() -> Subscription<()> {
    iced::time::every(FRAME_INTERVAL).map(|_| ())
}

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha.clamp(0.0, 1.0),
        ..color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_transition_is_fully_settled() {
        let transition = Transition::default();
        let frame = transition.frame();
        assert!(!frame.active);
        assert_eq!(frame.progress, 1.0);
        assert_eq!(frame.slide_x(80.0), 0.0);
        assert_eq!(frame.opacity(), 1.0);
        assert_eq!(frame.scale(), 1.0);
        assert_eq!(frame.detail_alpha(), 1.0);
    }

    #[test]
    fn transition_slides_from_the_selected_direction_and_settles() {
        let mut transition = Transition::default();
        transition.start(1);
        let (started, direction) = transition.started.unwrap();
        assert_eq!(direction, 1);
        let start = transition.frame_at(started);
        assert!(start.active);
        assert_eq!(start.progress, 0.0);
        assert_eq!(start.slide_x(80.0), 80.0);
        assert!((start.scale() - 1.07).abs() < 0.001);

        let middle = transition.frame_at(started + DURATION / 2);
        assert!(middle.active);
        assert!(middle.slide_x(80.0) > 0.0 && middle.slide_x(80.0) < 80.0);

        let done = transition.frame_at(started + DURATION);
        assert!(!done.active);
        assert_eq!(done.slide_x(80.0), 0.0);
        assert_eq!(done.scale(), 1.0);

        transition.start(-1);
        let (started, direction) = transition.started.unwrap();
        assert_eq!(direction, -1);
        assert_eq!(transition.frame_at(started).slide_x(80.0), -80.0);
    }
}
