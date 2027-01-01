// TinyMix's cubic silhouette and damped jelly springs, with a little plug cap.
type F = f32;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PF {
    pub x: F,
    pub y: F,
}
pub const fn p(x: F, y: F) -> PF {
    PF { x, y }
}
pub trait Canvas {
    fn line(&self, c: u32, w: F, x: F, y: F, xx: F, yy: F);
    fn ellipse(&self, c: u32, x: F, y: F, rx: F, ry: F);
    fn arc(&self, c: u32, w: F, x: F, y: F, rx: F, ry: F, start: F, sweep: F);
    fn poly(&self, c: u32, points: &[PF]);
    fn body(&self, points: &[PF], top: PF, bot: PF);
}
pub const TOP: u32 = 0xffbcffae;
pub const BOTTOM: u32 = 0xff32cc82;
const C_INK: u32 = 0xff153834;
const C_BLUSH: u32 = 0xbeff938d;
// The blob, in a 100x100 design box. Its feet rest at (50, 91).
const BODY: [[PF; 4]; 4] = [
    [p(16.0, 74.0), p(14.0, 46.0), p(31.0, 32.0), p(50.0, 32.0)],
    [p(50.0, 32.0), p(69.0, 32.0), p(86.0, 46.0), p(84.0, 74.0)],
    [p(84.0, 74.0), p(83.0, 88.0), p(69.0, 91.0), p(50.0, 91.0)],
    [p(50.0, 91.0), p(31.0, 91.0), p(17.0, 88.0), p(16.0, 74.0)],
];
const OUTLINE: usize = 48;
// Only transform the precomputed contour during animation.
const SILHOUETTE: [PF; OUTLINE] = {
    let mut outline = [p(0., 0.); OUTLINE];
    let mut s = 0;
    while s < 4 {
        let seg = BODY[s];
        let mut j = 0;
        while j < OUTLINE / 4 {
            let t = j as F / (OUTLINE / 4) as F;
            let v = 1.0 - t;
            let (b0, b1, b2, b3) = (v * v * v, 3.0 * v * v * t, 3.0 * v * t * t, t * t * t);
            outline[s * OUTLINE / 4 + j] = p(
                b0 * seg[0].x + b1 * seg[1].x + b2 * seg[2].x + b3 * seg[3].x,
                b0 * seg[0].y + b1 * seg[1].y + b2 * seg[2].y + b3 * seg[3].y,
            );
            j += 1;
        }
        s += 1;
    }

    outline
};

fn clampf(v: F, lo: F, hi: F) -> F {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}
fn fabs(v: F) -> F {
    if v < 0.0 {
        -v
    } else {
        v
    }
}
// The stars of one burst fly off in these directions, up and to the sides.
const WAYS: [(F, F); 4] = [(-0.985, -0.174), (-0.53, -0.848), (0.53, -0.848), (0.985, -0.174)];
#[derive(Clone, Copy, Default)]
struct Star {
    left: F, // 1 when it takes off, 0 when it is gone
    life: F, // seconds
    x: F,    // how far it flies
    y: F,
    size: F,
    spin: F,
}
#[derive(Clone, Copy, Default)]
pub struct Anim {
    s: F,
    vs: F,
    w: F,
    vw: F,
    on: bool,
    stars: [Star; 3 * WAYS.len()], // no more than this many at once
} // s: stretch, w: lean

impl Anim {
    pub fn active(&self) -> bool {
        self.on
    }
    pub fn sparkling(&self) -> bool {
        self.stars.iter().any(|q| q.left > 0.)
    }
    pub fn open() -> Self {
        Self {
            s: -0.22,
            on: true,
            ..Self::default()
        }
    }
    /// Stars that fly out from behind him, as long as there is room for more.
    /// `dice` is any random number.
    pub fn burst(&mut self, mut dice: u32) {
        // A random side goes first, or he would throw them all to the left when room is short.
        let ways = WAYS.iter().cycle().skip((dice >> 8) as usize % WAYS.len()).take(WAYS.len());
        let mut roll = |from: F, to: F| {
            dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
            from + (to - from) * (dice >> 16) as F / 65536.
        };
        let free = self.stars.iter_mut().filter(|q| q.left <= 0.);
        for (star, &(x, y)) in free.zip(ways) {
            let far = roll(44., 72.);
            *star = Star {
                left: 1.,
                life: roll(0.8, 1.35),
                x: x * far + roll(-8., 8.),
                y: y * far * 0.85 + roll(-8., 8.),
                size: roll(4., 8.),
                spin: roll(-2., 2.),
            };
        }
        self.on = true;
    }
    pub fn kick(&mut self, ds: F, dw: F) {
        let a = self;
        a.vs = clampf(a.vs + ds, -6.0, 6.0);
        a.vw = clampf(a.vw + dw, -5.0, 5.0);
        a.on = true;
    }
    pub fn step(&mut self, dt: F) {
        let a = self;
        for star in &mut a.stars {
            if star.left > 0. {
                star.left -= dt / star.life;
            }
        }

        let mut left = dt;
        while left > 0.0 {
            let h = if left > 0.008 { 0.008 } else { left };
            left -= h;
            a.vs += (-260.0 * a.s - 9.0 * a.vs) * h;
            a.s = clampf(a.s + a.vs * h, -0.3, 0.3);
            a.vw += (-170.0 * a.w - 6.5 * a.vw) * h;
            a.w = clampf(a.w + a.vw * h, -0.3, 0.3);
        }
        if !a.sparkling() && fabs(a.s) + fabs(a.w) < 0.002 && fabs(a.vs) + fabs(a.vw) < 0.03 {
            *a = Anim::default();
        }
    }
    pub fn paint(
        &self,
        gx: &impl Canvas,
        center: F,
        feet: F,
        k: F,
        eye: (i32, i32),
        happy: bool,
        blink: bool,
    ) {
        let a = self;
        let ox = center - 50.0 * k;
        let oy = feet - 91.0 * k;
        let tf = |x: F, y: F| -> PF {
            let h = (91.0 - y) / 60.;
            p(
                ox + (50. + (x - 50.) * (1. - 0.6 * a.s) + a.w * 40. * h * h) * k,
                oy + (91. - (91. - y) * (1. + a.s)) * k,
            )
        };
        let stroke = |c, w, x, y, xx, yy| {
            let b = tf(x, y);
            let e = tf(xx, yy);
            gx.line(c, w * k, b.x, b.y, e.x, e.y);
        };
        // Fast at first, then they hang in the air, drop a little and shrink away.
        for star in a.stars.iter().filter(|q| q.left > 0.) {
            let t = 1. - star.left;
            let way = 1. - 0.75 * star.left * star.left * star.left;
            let x = ox + (50. + star.x * way) * k;
            let y = oy + (58. + star.y * way + 20. * t * t) * k;
            let r = star.size * clampf(1.8 * star.left, 0., 1.) * k;
            // Turned without sin and cos: h is the tangent of half the angle.
            let h = star.spin * way;
            let c = r * (1. - h * h) / (1. + h * h);
            let s = r * 2. * h / (1. + h * h);
            gx.line(0xffffe18c, 0.5 * r, x - c, y - s, x + c, y + s);
            gx.line(0xffffe18c, 0.5 * r, x + s, y - c, x - s, y + c);
        }
        // Two contacts, ivory cap and mint collar lean with the head.
        for x in [40., 57.] {
            stroke(0xffffe18c, 5.8, x, 12., x + 1.5, 24.);
        }
        let cap = [
            (32., 22.),
            (67., 22.),
            (66., 29.),
            (62., 34.),
            (55., 38.),
            (44., 38.),
            (37., 34.),
            (34., 29.),
        ]
        .map(|(x, y)| tf(x, y));
        gx.poly(0xffe3f4ed, &cap);
        stroke(0xfffcfffb, 6.0, 33., 22., 66., 22.);
        stroke(0xffa6d4bd, 3.0, 39., 31., 60., 31.);
        let body = SILHOUETTE.map(|q| tf(q.x, q.y));
        gx.body(&body, tf(50., 30.), tf(50., 93.));
        let glint = tf(32., 45.);
        gx.ellipse(0x93ffffff, glint.x, glint.y, 4. * k, 2.6 * k);

        for cx in [31.0, 69.0] {
            let c = tf(cx, 70.0);
            gx.ellipse(C_BLUSH, c.x, c.y, 5.0 * k, 2.6 * k);
        }
        let (ex, ey) = (eye.0 as F * 0.25, eye.1 as F * 0.25);
        for cx in [40.0, 60.0] {
            let c = tf(cx + ex, 63.0 + ey);
            if happy {
                gx.arc(
                    C_INK,
                    2.2 * k,
                    c.x,
                    c.y + 2.0 * k,
                    4.0 * k,
                    3.5 * k,
                    200.0,
                    140.0,
                ); // ^ ^
            } else if blink {
                gx.arc(
                    C_INK,
                    2.2 * k,
                    c.x,
                    c.y - 1.0 * k,
                    4.0 * k,
                    3.0 * k,
                    20.0,
                    140.0,
                ); // u u
            } else {
                gx.ellipse(C_INK, c.x, c.y, 3.6 * k, 3.6 * k * (1.0 + a.s));
            }
        }
        let c = tf(50.0 + ex * 0.5, 67.0 + ey * 0.5);
        gx.arc(C_INK, 2.4 * k, c.x, c.y, 5.0 * k, 4.0 * k, 25.0, 130.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_stops_at_rest() {
        let mut a = Anim::open();
        a.kick(3.2, -2.2);
        for _ in 0..240 {
            a.step(0.015);
        }
        assert!(!a.active());
        assert_eq!((a.s, a.w), (0., 0.));
    }
    #[test]
    fn stars_fly_away_and_are_gone() {
        let mut a = Anim::default();
        a.kick(3.2, 2.2);
        a.burst(12345);
        assert!(a.sparkling() && a.active());
        for _ in 0..100 {
            a.step(0.015);
        }
        assert!(!a.sparkling());
        for n in 0..500 {
            a.burst(n);
            a.step(0.015);
            assert!(a.stars.iter().all(|q| q.x.abs() <= 79. && q.y.abs() <= 68. && q.size <= 8.));
        }
        for _ in 0..240 {
            a.step(0.015);
        }
        assert!(!a.active());
    }
    #[test]
    fn fast_pokes_leave_flying_stars_alone() {
        let mut a = Anim::default();
        for n in 0..3 {
            a.burst(n);
        }
        let before = a.stars.map(|q| (q.x, q.y, q.left));
        assert!(before.iter().all(|q| q.2 == 1.));
        a.burst(99);
        assert_eq!(before, a.stars.map(|q| (q.x, q.y, q.left)));
    }
    #[test]
    fn repeated_pokes_are_bounded() {
        let mut a = Anim::open();
        for n in 0..500 {
            a.kick(3.2, if n % 3 == 0 { -2.2 } else { 2.2 });
            a.step(0.05);
            assert!(a.s.abs() <= 0.3 && a.w.abs() <= 0.3);
        }
    }
}
