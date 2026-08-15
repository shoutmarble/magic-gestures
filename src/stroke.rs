//! Gesture stroke model: normalized points with per-point timing.

use serde::{Deserialize, Serialize};

pub const TAP_MAX_DURATION_MS: u32 = 150;
pub const TAP_MAX_DISPLACEMENT: f32 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,    // 0..1 of canvas width
    pub y: f32,    // 0..1 of canvas height
    pub t_ms: u32, // ms since recording session start
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<Point>,
}

pub fn point(px_x: f32, px_y: f32, w_px: f32, h_px: f32, t_ms: u32) -> Point {
    Point {
        x: (px_x / w_px).clamp(0.0, 1.0),
        y: (px_y / h_px).clamp(0.0, 1.0),
        t_ms,
    }
}

impl Stroke {
    pub fn is_tap(&self) -> bool {
        if self.points.is_empty() {
            return false;
        }
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
        for p in &self.points {
            min_x = min_x.min(p.x); max_x = max_x.max(p.x);
            min_y = min_y.min(p.y); max_y = max_y.max(p.y);
        }
        let dt = self.points.last().unwrap().t_ms.saturating_sub(self.points[0].t_ms);
        let diag = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
        dt <= TAP_MAX_DURATION_MS && diag <= TAP_MAX_DISPLACEMENT
    }

    pub fn duration_ms(&self) -> u32 {
        match (self.points.first(), self.points.last()) {
            (Some(a), Some(b)) => b.t_ms.saturating_sub(a.t_ms),
            _ => 0,
        }
    }
}

pub fn total_duration_ms(strokes: &[Stroke]) -> u32 {
    strokes.iter().filter_map(|s| s.points.last()).map(|p| p.t_ms).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_normalizes_and_clamps() {
        let p = point(50.0, 200.0, 100.0, 400.0, 7);
        assert_eq!(p, Point { x: 0.5, y: 0.5, t_ms: 7 });
        let p = point(150.0, -5.0, 100.0, 400.0, 0);
        assert_eq!((p.x, p.y), (1.0, 0.0));
    }

    #[test]
    fn tap_classification() {
        let tap = Stroke { points: vec![
            Point { x: 0.5, y: 0.5, t_ms: 0 },
            Point { x: 0.505, y: 0.498, t_ms: 80 },
        ]};
        assert!(tap.is_tap());
        let long = Stroke { points: vec![
            Point { x: 0.5, y: 0.5, t_ms: 0 },
            Point { x: 0.5, y: 0.5, t_ms: 300 },
        ]};
        assert!(!long.is_tap());
        let drag = Stroke { points: vec![
            Point { x: 0.1, y: 0.1, t_ms: 0 },
            Point { x: 0.5, y: 0.5, t_ms: 90 },
        ]};
        assert!(!drag.is_tap());
        assert!(Stroke::default().is_tap() == false);
    }

    #[test]
    fn tap_out_of_order_timestamps_no_panic() {
        // Hand-edited entries.json with last.t_ms < first.t_ms: saturating_sub
        // must not underflow (debug panic), and the stroke is not a tap.
        let s = Stroke { points: vec![
            Point { x: 0.1, y: 0.1, t_ms: 300 },
            Point { x: 0.6, y: 0.6, t_ms: 100 },
        ]};
        assert!(!s.is_tap());
    }

    #[test]
    fn durations() {
        let s = Stroke { points: vec![
            Point { x: 0.0, y: 0.0, t_ms: 100 },
            Point { x: 0.1, y: 0.0, t_ms: 260 },
        ]};
        assert_eq!(s.duration_ms(), 160);
        assert_eq!(total_duration_ms(&[s]), 260);
        assert_eq!(total_duration_ms(&[]), 0);
    }
}
