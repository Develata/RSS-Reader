//! Pull-to-refresh policy for the global article list.
//! Feed samples in order and drop the gesture when its view goes away.
use serde::Deserialize;

const THRESHOLD: f64 = 80.0;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TouchKind {
    Start,
    Move,
    End,
    Cancel,
}

/// Viewport coordinates in logical pixels (CSS px), with y increasing downwards.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Facts at the time of this event. Report both scroll directions so a
/// reversal can be checked against the last point, including on release.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct TouchSample {
    pub kind: TouchKind,
    /// Current contact, or the released contact on End. Missing points cancel.
    pub point: Option<Point>,
    /// The outer page is at its upper edge.
    pub at_top: bool,
    pub on_control: bool,
    pub has_selection: bool,
    /// Any nested scroll ancestor has content above its visible area.
    pub nested_above: bool,
    /// Any nested scroll ancestor has content below its visible area.
    pub nested_below: bool,
    /// Contacts still down after this event (zero on a valid release).
    pub touches: usize,
}

/// Feedback only. Even an armed pull can be cancelled at release.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Pulling,
    Armed,
}

impl Phase {
    pub fn announcement(self) -> Option<&'static str> {
        match self {
            Self::Idle => None,
            Self::Pulling => Some("继续下拉刷新"),
            Self::Armed => Some("松开刷新"),
        }
    }
}

struct Tracking {
    start: Point,
    last_y: f64,
}

/// One instance per mounted list. The visible phase does not authorize a job.
///
/// ```
/// use rssr_presentation::pull_refresh::{Gesture, Phase, Point, TouchKind, TouchSample};
///
/// let mut gesture = Gesture::default();
/// let start = TouchSample {
///     kind: TouchKind::Start, point: Some(Point { x: 30.0, y: 100.0 }),
///     at_top: true, on_control: false, has_selection: false,
///     nested_above: false, nested_below: false, touches: 1,
/// };
/// let drag = TouchSample {
///     kind: TouchKind::Move, point: Some(Point { x: 30.0, y: 185.0 }), ..start
/// };
/// let release = TouchSample { kind: TouchKind::End, touches: 0, ..drag };
/// assert!(!gesture.update(start, false));
/// assert!(!gesture.update(drag, false));
/// assert_eq!(gesture.phase(), Phase::Armed);
/// // Another control started a refresh before the finger lifted.
/// assert!(!gesture.update(release, true));
/// assert_eq!(gesture.phase(), Phase::Idle);
/// assert!(!gesture.update(release, false));
/// // A fresh gesture can request one refresh even without a move sample.
/// assert!(!gesture.update(start, false));
/// assert!(gesture.update(release, false));
/// ```
#[derive(Default)]
pub struct Gesture(Option<Tracking>);

impl Gesture {
    pub fn phase(&self) -> Phase {
        let Some(tracking) = &self.0 else { return Phase::Idle };
        let distance = tracking.last_y - tracking.start.y;
        if distance >= THRESHOLD {
            Phase::Armed
        } else if distance > 8.0 {
            Phase::Pulling
        } else {
            Phase::Idle
        }
    }

    /// Returns true once on an eligible release. The host owns the refresh
    /// job and reports whether it is in progress on each sample.
    pub fn update(&mut self, sample: TouchSample, refreshing: bool) -> bool {
        // Only a valid start or move continues tracking. Every early return
        // consumes the previous state, including an armed but invalid release.
        let previous = self.0.take();
        let expected_touches = match sample.kind {
            TouchKind::Start | TouchKind::Move => 1,
            TouchKind::End => 0,
            TouchKind::Cancel => return false,
        };
        let Some(point) = sample.point else { return false };
        if refreshing
            || !sample.at_top
            || sample.on_control
            || sample.has_selection
            || sample.touches != expected_touches
            || !point.x.is_finite()
            || !point.y.is_finite()
        {
            return false;
        }
        if matches!(sample.kind, TouchKind::Start) {
            // No movement yet, even if a nested scroller has room.
            self.0 = Some(Tracking { start: point, last_y: point.y });
            return false;
        }
        let Some(tracking) = previous else { return false };
        let delta_y = point.y - tracking.last_y;
        let nested_consumes = delta_y.abs() >= 0.5
            && ((delta_y > 0.0 && sample.nested_above) || (delta_y < 0.0 && sample.nested_below));
        let distance = point.y - tracking.start.y;
        let valid_direction = distance.is_finite()
            && distance >= -8.0
            && (point.x - tracking.start.x).abs() <= distance.max(12.0);
        if nested_consumes || !valid_direction {
            return false;
        }
        // The final point can differ from the last delivered move.
        if matches!(sample.kind, TouchKind::End) {
            return distance >= THRESHOLD;
        }
        self.0 = Some(Tracking { last_y: point.y, ..tracking });
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(kind: TouchKind, y: f64) -> TouchSample {
        let touches = match kind {
            TouchKind::Start | TouchKind::Move => 1,
            TouchKind::End | TouchKind::Cancel => 0,
        };
        TouchSample {
            kind,
            point: Some(Point { x: 10.0, y }),
            at_top: true,
            on_control: false,
            has_selection: false,
            nested_above: false,
            nested_below: false,
            touches,
        }
    }

    fn armed() -> Gesture {
        let mut gesture = Gesture::default();
        gesture.update(sample(TouchKind::Start, 100.0), false);
        gesture.update(sample(TouchKind::Move, 200.0), false);
        assert_eq!(gesture.phase(), Phase::Armed);
        gesture
    }

    #[test]
    fn requires_threshold_and_release_and_can_disarm() {
        let mut gesture = Gesture::default();
        gesture.update(sample(TouchKind::Start, 100.0), false);
        for (y, phase) in [
            (108.0, Phase::Idle),
            (109.0, Phase::Pulling),
            (179.0, Phase::Pulling),
            (180.0, Phase::Armed),
            (150.0, Phase::Pulling),
        ] {
            assert!(!gesture.update(sample(TouchKind::Move, y), false));
            assert_eq!(gesture.phase(), phase);
        }
        assert!(!gesture.update(sample(TouchKind::End, 150.0), false));
        gesture.update(sample(TouchKind::Start, 100.0), false);
        gesture.update(sample(TouchKind::Move, 200.0), false);
        assert!(gesture.update(sample(TouchKind::End, 200.0), false));
        assert!(!gesture.update(sample(TouchKind::End, 200.0), false));
    }

    #[test]
    fn release_with_another_finger_still_down_does_not_refresh() {
        let mut gesture = armed();
        assert!(
            !gesture.update(TouchSample { touches: 1, ..sample(TouchKind::End, 200.0) }, false)
        );
        assert_eq!(gesture.phase(), Phase::Idle);
        assert!(!gesture.update(sample(TouchKind::End, 200.0), false));
    }

    #[test]
    fn release_uses_final_position_instead_of_previous_move() {
        for point in [Point { x: 10.0, y: 179.0 }, Point { x: 150.0, y: 200.0 }] {
            let mut gesture = armed();
            assert!(!gesture.update(
                TouchSample { point: Some(point), ..sample(TouchKind::End, 200.0) },
                false,
            ));
            assert_eq!(gesture.phase(), Phase::Idle);
        }
    }

    #[test]
    fn release_at_threshold_refreshes_once_and_cancel_never_refreshes() {
        let mut gesture = Gesture::default();
        gesture.update(sample(TouchKind::Start, 100.0), false);
        gesture.update(sample(TouchKind::Move, 179.0), false);
        assert_eq!(gesture.phase(), Phase::Pulling);
        assert!(gesture.update(sample(TouchKind::End, 180.0), false));
        assert!(!gesture.update(sample(TouchKind::End, 180.0), false));

        let mut gesture = armed();
        assert!(!gesture.update(sample(TouchKind::Cancel, 200.0), false));
        assert_eq!(gesture.phase(), Phase::Idle);
        assert!(!gesture.update(sample(TouchKind::End, 200.0), false));
    }

    #[test]
    fn each_exclusion_cancels_until_a_new_start() {
        let normal = sample(TouchKind::Move, 200.0);
        for (sample, refreshing) in [
            (TouchSample { at_top: false, ..normal }, false),
            (TouchSample { on_control: true, ..normal }, false),
            (TouchSample { has_selection: true, ..normal }, false),
            (TouchSample { touches: 2, ..normal }, false),
            (TouchSample { point: Some(Point { x: 220.0, y: 200.0 }), ..normal }, false),
            (normal, true),
        ] {
            let mut gesture = armed();
            assert!(!gesture.update(sample, refreshing));
            assert_eq!(gesture.phase(), Phase::Idle, "{sample:?}, refreshing={refreshing}");
            assert!(!gesture.update(normal, false));
            assert_eq!(gesture.phase(), Phase::Idle);
        }
    }

    #[test]
    fn start_has_no_direction_and_resets_previous_history() {
        let mut gesture = armed();
        gesture.update(
            TouchSample {
                nested_above: true,
                nested_below: true,
                ..sample(TouchKind::Start, 500.0)
            },
            false,
        );
        assert_eq!(gesture.phase(), Phase::Idle);
        // A sub-pixel first move must compare with the new start, not 200.
        gesture
            .update(TouchSample { nested_above: true, ..sample(TouchKind::Move, 500.25) }, false);
        assert!(gesture.update(sample(TouchKind::End, 600.0), false));
    }

    #[test]
    fn nested_capacity_blocks_only_the_direction_of_this_movement() {
        for (above, below, expected) in
            [(true, false, Phase::Idle), (false, true, Phase::Armed), (true, true, Phase::Idle)]
        {
            let mut gesture = Gesture::default();
            gesture.update(sample(TouchKind::Start, 100.0), false);
            gesture.update(
                TouchSample {
                    nested_above: above,
                    nested_below: below,
                    ..sample(TouchKind::Move, 200.0)
                },
                false,
            );
            assert_eq!(gesture.phase(), expected);
        }
    }

    #[test]
    fn nested_reversal_cancels_instead_of_using_total_downward_distance() {
        for (below, expected) in [(false, Phase::Pulling), (true, Phase::Idle)] {
            let mut gesture = armed();
            gesture.update(
                TouchSample { nested_below: below, ..sample(TouchKind::Move, 170.0) },
                false,
            );
            assert_eq!(gesture.phase(), expected);
            if below {
                gesture.update(sample(TouchKind::Move, 220.0), false);
                assert_eq!(gesture.phase(), Phase::Idle);
                assert!(!gesture.update(sample(TouchKind::End, 220.0), false));
            }
        }
    }

    #[test]
    fn tiny_movement_skips_nested_consumption_but_half_pixel_does_not() {
        for delta in [0.0, 0.49, -0.49, 0.5, -0.5] {
            let mut gesture = armed();
            gesture.update(
                TouchSample {
                    nested_above: true,
                    nested_below: true,
                    ..sample(TouchKind::Move, 200.0 + delta)
                },
                false,
            );
            assert_eq!(gesture.phase(), if delta.abs() < 0.5 { Phase::Armed } else { Phase::Idle });
        }
    }

    #[test]
    fn release_rechecks_nested_movement_since_the_last_sample() {
        for below in [false, true] {
            let mut gesture = armed();
            assert_eq!(
                gesture.update(
                    TouchSample { nested_below: below, ..sample(TouchKind::End, 199.0) },
                    false,
                ),
                !below,
            );
            assert_eq!(gesture.phase(), Phase::Idle);
        }
    }

    #[test]
    fn missing_point_always_cancels_and_never_refreshes() {
        for kind in [TouchKind::Start, TouchKind::Move, TouchKind::End, TouchKind::Cancel] {
            let mut gesture = armed();
            assert!(!gesture.update(TouchSample { point: None, ..sample(kind, 200.0) }, false));
            assert_eq!(gesture.phase(), Phase::Idle);
            assert!(!gesture.update(sample(TouchKind::End, 200.0), false));
        }
    }

    #[test]
    fn non_finite_coordinates_or_distance_cancel_tracking() {
        for point in [
            Point { x: f64::NAN, y: 200.0 },
            Point { x: 10.0, y: f64::INFINITY },
            Point { x: f64::NEG_INFINITY, y: 200.0 },
        ] {
            for kind in [TouchKind::Start, TouchKind::Move, TouchKind::End] {
                let mut gesture = armed();
                assert!(
                    !gesture
                        .update(TouchSample { point: Some(point), ..sample(kind, 200.0) }, false)
                );
                assert_eq!(gesture.phase(), Phase::Idle);
                assert!(!gesture.update(sample(TouchKind::End, 300.0), false));
            }
        }
        let mut gesture = Gesture::default();
        gesture.update(sample(TouchKind::Start, -f64::MAX), false);
        assert!(!gesture.update(sample(TouchKind::End, f64::MAX), false));
    }

    #[test]
    fn invalid_start_never_creates_a_gesture() {
        for invalid in [
            TouchSample { on_control: true, ..sample(TouchKind::Start, 100.0) },
            TouchSample { has_selection: true, ..sample(TouchKind::Start, 100.0) },
            TouchSample { at_top: false, ..sample(TouchKind::Start, 100.0) },
            TouchSample { touches: 2, ..sample(TouchKind::Start, 100.0) },
        ] {
            let mut gesture = Gesture::default();
            gesture.update(invalid, false);
            gesture.update(sample(TouchKind::Move, 200.0), false);
            assert_eq!(gesture.phase(), Phase::Idle);
            assert!(!gesture.update(sample(TouchKind::End, 200.0), false));
        }
    }

    #[test]
    fn wire_facts_decode_points_and_contactless_cancellation() {
        for kind in ["start", "move", "end", "cancel"] {
            for point in [serde_json::json!({"x": 10.0, "y": 200.0}), serde_json::Value::Null] {
                let facts: TouchSample = serde_json::from_value(serde_json::json!({
                    "kind": kind, "point": point, "at_top": true,
                    "on_control": false, "has_selection": false,
                    "nested_above": false, "nested_below": true,
                    "touches": if kind == "start" || kind == "move" { 1 } else { 0 },
                }))
                .unwrap();
                assert_eq!(facts.point.is_some(), !point.is_null());
                if point.is_null() {
                    let mut gesture = armed();
                    assert!(!gesture.update(facts, false));
                    assert_eq!(gesture.phase(), Phase::Idle);
                }
            }
        }
    }
}
