use crate::generated::GridPoint;

/// Crossing-number test. `polygon` is relative to (ox, oy); grid units.
pub fn point_in_polygon(px: f64, py: f64, polygon: &[GridPoint], ox: f64, oy: f64) -> bool {
    let mut inside = false;
    let Some(mut previous) = polygon.last() else { return false };
    for point in polygon {
        let (xi, yi) = (ox + f64::from(point.x), oy + f64::from(point.y));
        let (xj, yj) = (ox + f64::from(previous.x), oy + f64::from(previous.y));
        if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        previous = point;
    }
    inside
}

/// Smallest t in [0, 1] at which segment (x0, y0)→(x1, y1) is inside `polygon`: 0 when it starts
/// inside, else its first edge crossing.
pub fn segment_polygon_first_hit(
    (x0, y0): (f64, f64),
    (x1, y1): (f64, f64),
    polygon: &[GridPoint],
    ox: f64,
    oy: f64,
) -> Option<f64> {
    if point_in_polygon(x0, y0, polygon, ox, oy) {
        return Some(0.0);
    }
    let (dx, dy) = (x1 - x0, y1 - y0);
    let mut best = None;
    let mut previous = polygon.last()?;
    for point in polygon {
        let (ax, ay) = (ox + f64::from(previous.x), oy + f64::from(previous.y));
        let (ex, ey) = (ox + f64::from(point.x) - ax, oy + f64::from(point.y) - ay);
        previous = point;
        let den = dx * ey - dy * ex;
        if den == 0.0 {
            continue;
        }
        let t = ((ax - x0) * ey - (ay - y0) * ex) / den;
        let u = ((ax - x0) * dy - (ay - y0) * dx) / den;
        let crosses = (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u);
        if crosses && t < best.unwrap_or(2.0) {
            best = Some(t);
        }
    }
    best
}

/// How far a placed outline reaches: a cheap way to rule a block out, never one the exact tests
/// would find.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    x: f64,
    y: f64,
    reach_squared: f64,
}

/// Far more than rounding.
const MARGIN: f64 = 1e-3;

impl Bounds {
    pub fn new(polygon: &[GridPoint], x: f64, y: f64) -> Self {
        let squares = polygon.iter().map(|point| {
            let (x, y) = (f64::from(point.x), f64::from(point.y));
            x * x + y * y
        });
        let reach = squares.fold(0.0, f64::max).sqrt() + MARGIN;
        Self { x, y, reach_squared: reach * reach }
    }

    #[inline(always)]
    pub fn may_contain(&self, x: f64, y: f64) -> bool {
        let (dx, dy) = (x - self.x, y - self.y);
        dx * dx + dy * dy <= self.reach_squared
    }

    /// Whether the outline reaches the whole line the segment is on. Past the segment's ends too:
    /// one along the line of an edge can meet that edge there by rounding, and those hits count.
    #[inline(always)]
    pub fn may_meet(&self, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) -> bool {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let cross = (self.x - x0) * dy - (self.y - y0) * dx;
        cross * cross <= self.reach_squared * (dx * dx + dy * dy)
    }
}
