// Offline SVG output from the app's actual character drawing and motion code.
// Run from the project folder. Pass an output folder as the first argument.
#[path = "../src/blob.rs"]
mod blob;
use blob::*;
use std::{cell::RefCell, fs};
#[derive(Default)]
struct Svg(RefCell<String>);
fn rgb(c: u32) -> String {
    format!("#{:06x}", c & 0xffffff)
}
fn pts(a: &[PF]) -> String {
    a.iter()
        .map(|p| format!("{:.3},{:.3} ", p.x, p.y))
        .collect()
}
impl Canvas for Svg {
    fn line(&self, c: u32, w: f32, x: f32, y: f32, xx: f32, yy: f32) {
        self.0.borrow_mut().push_str(&format!(
            "<path d='M{x} {y} L{xx} {yy}' stroke='{}' stroke-width='{w}'/>",
            rgb(c)
        ))
    }
    fn ellipse(&self, c: u32, x: f32, y: f32, rx: f32, ry: f32) {
        self.0.borrow_mut().push_str(&format!(
            "<ellipse cx='{x}' cy='{y}' rx='{rx}' ry='{ry}' fill='{}' opacity='{}'/>",
            rgb(c),
            (c >> 24) as f32 / 255.
        ))
    }
    fn arc(&self, c: u32, w: f32, x: f32, y: f32, rx: f32, ry: f32, start: f32, sweep: f32) {
        let a: Vec<_> = (0..=24)
            .map(|i| {
                let t = (start + sweep * i as f32 / 24.).to_radians();
                p(x + rx * t.cos(), y + ry * t.sin())
            })
            .collect();
        self.0.borrow_mut().push_str(&format!(
            "<polyline points='{}' fill='none' stroke='{}' stroke-width='{w}'/>",
            pts(&a),
            rgb(c)
        ))
    }
    fn poly(&self, c: u32, a: &[PF]) {
        self.0
            .borrow_mut()
            .push_str(&format!("<polygon points='{}' fill='{}'/>", pts(a), rgb(c)))
    }
    fn body(&self, a: &[PF], top: PF, bot: PF) {
        self.0.borrow_mut().push_str(&format!("<defs><linearGradient id='body' gradientUnits='userSpaceOnUse' x1='{}' y1='{}' x2='{}' y2='{}'><stop stop-color='{}'/><stop offset='1' stop-color='{}'/></linearGradient></defs><polygon fill='url(#body)' points='{}'/>",top.x,top.y,bot.x,bot.y,rgb(TOP),rgb(BOTTOM),pts(a)))
    }
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    fs::create_dir_all(&dir).unwrap();
    let mut anim = Anim::open();
    anim.kick(0., 1.2);
    for i in -1..120 {
        let svg = Svg::default();
        let icon = i < 0;
        let (eye, happy, blink) = match i {
            0..=26 => ((0, 0), false, i > 22),
            27..=49 => (((i - 26).min(12), (i - 26).min(6)), false, false),
            50..=64 => ((12 - (i - 50), 6 - (i - 50) / 2), false, false),
            65..=86 => ((0, 0), true, false),
            _ => ((0, 0), false, false),
        };
        if i == 65 {
            anim.kick(3.2, -2.2)
        }
        if !icon && anim.active() {
            anim.step(0.04)
        }
        let (name, content) = if icon {
            Anim::default().paint(&svg, 50., 91., 1., eye, happy, blink);
            ("icon".to_owned(),format!("<svg xmlns='http://www.w3.org/2000/svg' width='256' height='256' viewBox='5 5 90 90' stroke-linecap='round' stroke-linejoin='round'>{}</svg>",svg.0.into_inner()))
        } else {
            anim.paint(&svg, 36., 58., 0.49, eye, happy, blink);
            (
                format!("f{i:03}"),
                include_str!("panel.svg").replace("CHARACTER", &svg.0.into_inner()),
            )
        };
        fs::write(format!("{dir}/{name}.svg"), content).unwrap();
    }
}
