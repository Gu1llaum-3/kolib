//! A pinned page or a comic page seen up close: enlarged, moved, rotated. Drawn here, as Slint cannot rotate an image.

use std::sync::Arc;

/// Zoom levels of the buttons. Pinching goes in between.
const STEP: [f32; 5] = [1., 1.5, 2., 3., 4.];

/// One byte per pixel: 0 black, 255 white.
pub struct Drawing {
    pub grey: Vec<u8>,
    pub l: usize,
    pub h: usize,
}

impl Drawing {
    /// Without its white borders: around a page of text, they would take the letters' room.
    pub fn crop(self) -> Self {
        let ink = |g: &u8| *g < 200;
        let lines: Vec<usize> = (0..self.h).filter(|y| self.grey[y * self.l..][..self.l].iter().any(ink)).collect();
        let (Some(top), Some(bottom)) = (lines.first(), lines.last()) else { return self };
        let ranks = || self.grey.chunks(self.l);
        let left = ranks().filter_map(|r| r.iter().position(ink)).min().unwrap_or(0);
        let right = ranks().filter_map(|r| r.iter().rposition(ink)).max().unwrap_or(self.l - 1);
        let edge = self.l / 40;
        let (x0, x1) = (left.saturating_sub(edge), (right + edge + 1).min(self.l));
        let (y0, y1) = (top.saturating_sub(edge), (bottom + edge + 1).min(self.h));
        let grey = (y0..y1).flat_map(|y| &self.grey[y * self.l + x0..y * self.l + x1]).copied().collect();
        Drawing { grey, l: x1 - x0, h: y1 - y0 }
    }

    /// Whole within this frame, in the middle.
    pub fn shrink(&self, frame: (u32, u32)) -> Vec<u8> {
        let (l, h) = (self.l as f32, self.h as f32);
        self.give_back(frame, 0, fitted(self, frame), (l / 2., h / 2.))
    }

    /// `quarter_turns`: quarter turns to the right. `scale`: screen pixels per drawing pixel. `middle`: the point of the drawing in the middle of the frame.
    fn give_back(&self, frame: (u32, u32), quarter_turns: u8, scale: f32, middle: (f32, f32)) -> Vec<u8> {
        let (l, h) = (frame.0 as usize, frame.1 as usize);
        let (wide, top) = if quarter_turns % 2 == 1 { (h, l) } else { (l, h) };
        let source = |u: f32, mid_point: f32, size: usize| mid_point + (u - size as f32 / 2.) / scale;
        let mut o = vec![255; l * h];
        // From the upright drawing, column `u` and row `v`, to the screen.
        let place = |u: usize, v: usize| match quarter_turns {
            0 => v * l + u,
            1 => u * l + (l - 1 - v),
            2 => (h - 1 - v) * l + (l - 1 - u),
            _ => (h - 1 - u) * l + v,
        };
        if scale < 1. {
            // Average of everything falling under the pixel: skipping some would make the thin lines of a map vanish.
            let bounds = |n: usize, mid_point: f32, end: usize| -> Vec<(usize, usize)> {
                let bound = |u: usize| source(u as f32, mid_point, n).round().clamp(0., end as f32) as usize;
                (0..n).map(|u| (bound(u), bound(u + 1))).collect()
            };
            let (xs, ys) = (bounds(wide, middle.0, self.l), bounds(top, middle.1, self.h));
            for (v, (y0, y1)) in ys.iter().enumerate() {
                for (u, (x0, x1)) in xs.iter().enumerate() {
                    let n = (y1 - y0) * (x1 - x0);
                    if n > 0 {
                        let ranks = (*y0..*y1).map(|y| &self.grey[y * self.l + x0..y * self.l + x1]);
                        let total_sum: u32 = ranks.flatten().map(|g| *g as u32).sum();
                        o[place(u, v)] = (total_sum / n as u32) as u8;
                    }
                }
            }
            return o;
        }
        // Between four neighbouring pixels, in 256ths.
        let neighbours = |n: usize, mid_point: f32, end: usize| -> Vec<Option<(usize, usize, u32)>> {
            (0..n)
                .map(|u| {
                    let p = source(u as f32 + 0.5, mid_point, n);
                    (p >= 0. && p < end as f32).then(|| {
                        let p = (p - 0.5).max(0.);
                        (p as usize, (p as usize + 1).min(end - 1), (p.fract() * 256.) as u32)
                    })
                })
                .collect()
        };
        let (xs, ys) = (neighbours(wide, middle.0, self.l), neighbours(top, middle.1, self.h));
        for (v, y) in ys.iter().enumerate() {
            let Some((y0, y1, fy)) = *y else { continue };
            let (r0, r1) = (&self.grey[y0 * self.l..], &self.grey[y1 * self.l..]);
            for (u, x) in xs.iter().enumerate() {
                let Some((x0, x1, fx)) = *x else { continue };
                let blend = |r: &[u8]| r[x0] as u32 * (256 - fx) + r[x1] as u32 * fx;
                o[place(u, v)] = ((blend(r0) * (256 - fy) + blend(r1) * fy) >> 16) as u8;
            }
        }
        o
    }
}

/// The scale at which the drawing just fits the frame.
fn fitted(d: &Drawing, frame: (u32, u32)) -> f32 {
    (frame.0 as f32 / d.l as f32).min(frame.1 as f32 / d.h as f32)
}

pub struct Magnifier {
    drawing: Arc<Drawing>,
    /// Quarter turns to the right, from 0 to 3: in a book, a map is often printed sideways.
    pub quarter_turns: u8,
    pub zoom: f32,
    middle: (f32, f32),
}

impl Magnifier {
    pub fn new(drawing: impl Into<Arc<Drawing>>, quarter_turns: u8) -> Self {
        let drawing = drawing.into();
        let middle = (drawing.l as f32 / 2., drawing.h as f32 / 2.);
        Magnifier { drawing, quarter_turns: quarter_turns % 4, zoom: 1., middle }
    }

    pub fn turn_page(&mut self) {
        self.quarter_turns = (self.quarter_turns + 1) % 4;
    }

    /// One step more or less.
    pub fn notch(&mut self, direction: i32) {
        let neighbour = if direction > 0 {
            STEP.iter().find(|p| **p > self.zoom + 0.01)
        } else {
            STEP.iter().rfind(|p| **p < self.zoom - 0.01)
        };
        self.zoom = neighbour.copied().unwrap_or(self.zoom);
    }

    pub fn pinch_by(&mut self, ratio: f32) {
        self.zoom = (self.zoom * ratio).clamp(STEP[0], STEP[STEP.len() - 1]);
    }

    /// The frame, as seen by the drawing.
    fn upright(&self, frame: (u32, u32)) -> (u32, u32) {
        if self.quarter_turns % 2 == 1 { (frame.1, frame.0) } else { frame }
    }

    fn scale(&self, frame: (u32, u32)) -> f32 {
        fitted(&self.drawing, self.upright(frame)) * self.zoom
    }

    /// The finger dragged the drawing by this many screen pixels.
    pub fn swipe_only(&mut self, dx: f32, dy: f32, frame: (u32, u32)) {
        let e = self.scale(frame);
        let (from_the, dv) = match self.quarter_turns {
            0 => (dx, dy),
            1 => (dy, -dx),
            2 => (-dx, -dy),
            _ => (-dy, dx),
        };
        self.middle.0 -= from_the / e;
        self.middle.1 -= dv / e;
    }

    pub fn give_back(&mut self, frame: (u32, u32)) -> Vec<u8> {
        let e = self.scale(frame);
        let (l, h) = self.upright(frame);
        // The drawing fills the frame as long as it can: one never gets lost in the white.
        let clamp_to_bounds = |c: f32, frame: u32, size: usize| {
            let (half, size) = (frame as f32 / 2. / e, size as f32);
            if half * 2. >= size { size / 2. } else { c.clamp(half, size - half) }
        };
        self.middle =
            (clamp_to_bounds(self.middle.0, l, self.drawing.l), clamp_to_bounds(self.middle.1, h, self.drawing.h));
        self.drawing.give_back(frame, self.quarter_turns, e, self.middle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Black at the top left, grey at the top right, white at the bottom.
    fn card() -> Drawing {
        let grey = (0..200 * 100)
            .map(|i| {
                if i / 200 >= 50 {
                    255
                } else if i % 200 < 100 {
                    0
                } else {
                    100
                }
            })
            .collect();
        Drawing { grey, l: 200, h: 100 }
    }

    #[test]
    fn rotates_enlarges_and_never_gets_lost() {
        let mut l = Magnifier::new(card(), 0);
        let frame = (100, 200);
        let at_to = |o: &[u8], x: usize, y: usize| o[y * 100 + x];
        // Upright: 100 by 50 in the middle of the frame, white around it.
        let o = l.give_back(frame);
        assert_eq!([at_to(&o, 10, 20), at_to(&o, 10, 85), at_to(&o, 90, 85), at_to(&o, 10, 115)], [255, 0, 100, 255]);
        // A quarter turn to the right: it fills the frame, its top on the right and its left at the top.
        l.turn_page();
        let o = l.give_back(frame);
        assert_eq!([at_to(&o, 90, 10), at_to(&o, 90, 190), at_to(&o, 10, 10)], [0, 100, 255]);
        // Enlarged, then dragged far too much up and to the left: it stops at the end, the grey corner.
        l.notch(1);
        l.notch(1);
        assert_eq!(l.zoom, 2.);
        l.swipe_only(-1000., -5000., frame);
        let o = l.give_back(frame);
        // Except right next to the other colours, where neighbouring pixels blend.
        assert!(
            (5..95).all(|x| (5..195).all(|y| at_to(&o, x, y) == 100)),
            "{:?}",
            [at_to(&o, 5, 5), at_to(&o, 94, 194)]
        );
        // The edge just reached counts at once in the other direction.
        l.swipe_only(0., 200., frame);
        assert_eq!(at_to(&l.give_back(frame), 50, 100), 0);
        l.pinch_by(10.);
        assert_eq!(l.zoom, 4.);
        l.notch(1);
        assert_eq!(l.zoom, 4.);
    }

    /// All four ways round, the map follows the finger: what is at the top left comes to the middle.
    #[test]
    fn follows_the_finger_in_every_direction() {
        for quarter_turns in 0..4 {
            let grey = (0..400 * 400).map(|i| (i % 400 / 4 + i / 400 / 4) as u8).collect();
            let mut l = Magnifier::new(Drawing { grey, l: 400, h: 400 }, quarter_turns);
            l.pinch_by(4.);
            let before = l.give_back((200, 200));
            l.swipe_only(50., 50., (200, 200));
            let after = l.give_back((200, 200));
            let (a, b) = (before[40 * 200 + 40], after[90 * 200 + 90]);
            assert!(a.abs_diff(b) <= 1, "{quarter_turns} quarter turns: {a} then {b}");
        }
        let mut l = Magnifier::new(card(), 3);
        l.turn_page();
        assert_eq!(l.quarter_turns, 0, "four quarter turns make a full one");
    }

    #[test]
    fn crops_white_borders() {
        let mut grey = vec![255; 400 * 300];
        grey[100 * 400 + 200] = 0;
        let d = Drawing { grey, l: 400, h: 300 }.crop();
        assert_eq!((d.l, d.h, d.grey[10 * 21 + 10]), (21, 21, 0));
        let empty = Drawing { grey: vec![255; 100], l: 10, h: 10 }.crop();
        assert_eq!(empty.grey.len(), 100);
    }
}
