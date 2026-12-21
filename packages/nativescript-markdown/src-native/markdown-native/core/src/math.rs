//! TeX laid out by RaTeX and flattened to filled and stroked paths, so platforms draw math with
//! their path APIs and need no fonts.
//!
//! Output, little endian: a `math` record, then per item a `math_item` record, its verbs padded to
//! 4 bytes, then its points as f32 x, y pairs. Units are em with y down from the top; the
//! baseline is `HEIGHT` down.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_types::color::Color;
use ratex_types::display_item::DisplayItem;
use ratex_types::math_style::MathStyle;
use ratex_types::path_command::PathCommand;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::schema::layout::{math as head, math_item as item};
use crate::schema::{math_paint, math_verb};

/// Stroke width for outlined paths, matching TeX's default rule thickness.
const STROKE: f32 = 0.04;

static FONTS: &[&str] = &[
    "AMS-Regular",
    "Caligraphic-Bold",
    "Caligraphic-Regular",
    "Fraktur-Bold",
    "Fraktur-Regular",
    "Main-Bold",
    "Main-BoldItalic",
    "Main-Italic",
    "Main-Regular",
    "Math-BoldItalic",
    "Math-Italic",
    "SansSerif-Bold",
    "SansSerif-Italic",
    "SansSerif-Regular",
    "Script-Regular",
    "Size1-Regular",
    "Size2-Regular",
    "Size3-Regular",
    "Size4-Regular",
    "Typewriter-Regular",
];

/// A glyph outline in em, origin on the baseline, y down.
#[derive(Default)]
struct Outline {
    verbs: Vec<u8>,
    points: Vec<[f32; 2]>,
}

struct Builder<'a> {
    out: &'a mut Outline,
    scale: f32,
}

impl OutlineBuilder for Builder<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.out.verbs.push(math_verb::MOVE);
        self.out.points.push([x * self.scale, -y * self.scale]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.out.verbs.push(math_verb::LINE);
        self.out.points.push([x * self.scale, -y * self.scale]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.out.verbs.push(math_verb::QUAD);
        self.out.points.push([x1 * self.scale, -y1 * self.scale]);
        self.out.points.push([x * self.scale, -y * self.scale]);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.out.verbs.push(math_verb::CUBIC);
        self.out.points.push([x1 * self.scale, -y1 * self.scale]);
        self.out.points.push([x2 * self.scale, -y2 * self.scale]);
        self.out.points.push([x * self.scale, -y * self.scale]);
    }
    fn close(&mut self) {
        self.out.verbs.push(math_verb::CLOSE);
    }
}

type Outlines = HashMap<(u8, u32), Option<&'static Outline>>;

fn outlines() -> &'static Mutex<Outlines> {
    static CACHE: OnceLock<Mutex<Outlines>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn faces() -> &'static [Option<Face<'static>>] {
    static FACES: OnceLock<Vec<Option<Face<'static>>>> = OnceLock::new();
    FACES.get_or_init(|| {
        FONTS
            .iter()
            .map(|name| match ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{name}.ttf"))? {
                Cow::Borrowed(data) => Face::parse(data, 0).ok(),
                Cow::Owned(_) => None,
            })
            .collect()
    })
}

/// Glyph outlines live for the process; there are a few thousand KaTeX glyphs at most.
fn outline(font: &str, ch: u32) -> Option<&'static Outline> {
    let fi = FONTS.iter().position(|n| *n == font)? as u8;
    let mut cache = outlines().lock().unwrap_or_else(|e| e.into_inner());
    *cache.entry((fi, ch)).or_insert_with(|| {
        let face = faces()[fi as usize].as_ref()?;
        let gid: GlyphId = face.glyph_index(char::from_u32(ch)?)?;
        let mut out = Outline::default();
        let scale = 1.0 / face.units_per_em() as f32;
        face.outline_glyph(gid, &mut Builder { out: &mut out, scale })?;
        Some(&*Box::leak(Box::new(out)))
    })
}

/// 0 means the text color.
fn argb(c: &Color) -> u32 {
    if *c == INHERIT {
        return 0;
    }
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(c.a) << 24) | (b(c.r) << 16) | (b(c.g) << 8) | b(c.b)
}

/// Stands in for the text color through layout; explicit `\color` replaces it.
const INHERIT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

struct Item {
    paint: u8,
    color: u32,
    path: Outline,
}

struct Out {
    items: Vec<Item>,
}

impl Out {
    /// The item to append to: the last one when paint and color match.
    fn item(&mut self, paint: u8, color: u32) -> &mut Outline {
        if !self.items.last().is_some_and(|i| i.paint == paint && i.color == color) {
            self.items.push(Item { paint, color, path: Outline::default() });
        }
        &mut self.items.last_mut().unwrap().path
    }

    fn rect(&mut self, color: u32, x: f32, y: f32, w: f32, h: f32) {
        let p = self.item(math_paint::FILL, color);
        p.verbs.extend_from_slice(&[math_verb::MOVE, math_verb::LINE, math_verb::LINE, math_verb::LINE, math_verb::CLOSE]);
        p.points.extend_from_slice(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
    }
}

/// Lays out `tex`; `None` when it doesn't parse or is too large to draw.
pub fn render(tex: &str, display: bool) -> Option<Vec<u8>> {
    let nodes = ratex_parser::parse(tex).ok()?;
    let style = if display { MathStyle::Display } else { MathStyle::Text };
    let options = LayoutOptions::default().with_style(style).with_color(INHERIT);
    let root = layout(&nodes, &options);
    validate_layout(&root).ok()?;
    let list = to_display_list(&root);
    let mut out = Out { items: Vec::new() };
    for it in &list.items {
        match it {
            DisplayItem::GlyphPath { x, y, scale, font, char_code, color } => {
                let Some(g) = outline(font, *char_code) else { continue };
                let (x, y, s) = (*x as f32, *y as f32, *scale as f32);
                let p = out.item(math_paint::FILL, argb(color));
                p.verbs.extend_from_slice(&g.verbs);
                p.points.extend(g.points.iter().map(|[px, py]| [x + px * s, y + py * s]));
            }
            DisplayItem::Line { x, y, width, thickness, color, dashed } => {
                let (x, y, w, t) = (*x as f32, *y as f32, *width as f32, *thickness as f32);
                let c = argb(color);
                if *dashed {
                    let dash = (t * 4.0).max(0.1);
                    let mut at = 0.0;
                    while at < w {
                        out.rect(c, x + at, y - t / 2.0, dash.min(w - at), t);
                        at += dash * 2.0;
                    }
                } else {
                    out.rect(c, x, y - t / 2.0, w, t);
                }
            }
            DisplayItem::Rect { x, y, width, height, color } => {
                out.rect(argb(color), *x as f32, *y as f32, *width as f32, *height as f32);
            }
            DisplayItem::Path { x, y, commands, fill, color } => {
                let paint = if *fill { math_paint::FILL } else { math_paint::STROKE };
                let (ox, oy) = (*x as f32, *y as f32);
                let p = out.item(paint, argb(color));
                for c in commands {
                    let pt = |x: f64, y: f64| [ox + x as f32, oy + y as f32];
                    match *c {
                        PathCommand::MoveTo { x, y } => {
                            p.verbs.push(math_verb::MOVE);
                            p.points.push(pt(x, y));
                        }
                        PathCommand::LineTo { x, y } => {
                            p.verbs.push(math_verb::LINE);
                            p.points.push(pt(x, y));
                        }
                        PathCommand::QuadTo { x1, y1, x, y } => {
                            p.verbs.push(math_verb::QUAD);
                            p.points.extend([pt(x1, y1), pt(x, y)]);
                        }
                        PathCommand::CubicTo { x1, y1, x2, y2, x, y } => {
                            p.verbs.push(math_verb::CUBIC);
                            p.points.extend([pt(x1, y1), pt(x2, y2), pt(x, y)]);
                        }
                        PathCommand::Close => p.verbs.push(math_verb::CLOSE),
                    }
                }
            }
        }
    }
    Some(encode(&out, list.width as f32, list.height as f32, list.depth as f32))
}

fn encode(out: &Out, width: f32, height: f32, depth: f32) -> Vec<u8> {
    let size: usize = head::SIZE
        + out
            .items
            .iter()
            .map(|i| item::SIZE + i.path.verbs.len().next_multiple_of(4) + i.path.points.len() * 8)
            .sum::<usize>();
    let mut b = Vec::with_capacity(size);
    b.extend_from_slice(&width.to_le_bytes());
    b.extend_from_slice(&height.to_le_bytes());
    b.extend_from_slice(&depth.to_le_bytes());
    b.extend_from_slice(&(out.items.len() as u32).to_le_bytes());
    for i in &out.items {
        b.extend_from_slice(&(i.paint as u32).to_le_bytes());
        b.extend_from_slice(&i.color.to_le_bytes());
        b.extend_from_slice(&(if i.paint == math_paint::STROKE { STROKE } else { 0.0 }).to_le_bytes());
        b.extend_from_slice(&(i.path.verbs.len() as u32).to_le_bytes());
        b.extend_from_slice(&(i.path.points.len() as u32).to_le_bytes());
        b.extend_from_slice(&i.path.verbs);
        b.resize(b.len().next_multiple_of(4), 0);
        for [x, y] in &i.path.points {
            b.extend_from_slice(&x.to_le_bytes());
            b.extend_from_slice(&y.to_le_bytes());
        }
    }
    debug_assert_eq!(b.len(), size);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f32_at(b: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn fraction_has_glyphs_and_a_bar() {
        let b = render(r"\frac{a}{b} + \sqrt{x^2}", true).unwrap();
        let (w, h, d) = (f32_at(&b, head::WIDTH), f32_at(&b, head::HEIGHT), f32_at(&b, head::DEPTH));
        assert!(w > 2.0 && h > 0.5 && d > 0.3, "{w} {h} {d}");
        let n = u32_at(&b, head::ITEMS);
        assert!(n >= 1);
        let first = head::SIZE;
        assert_eq!(u32_at(&b, first + item::KIND), math_paint::FILL as u32);
        assert_eq!(u32_at(&b, first + item::COLOR), 0);
        assert!(u32_at(&b, first + item::VERBS) > 10);
    }

    #[test]
    fn colors_split_items() {
        let b = render(r"a \textcolor{red}{b} c", false).unwrap();
        let mut at = head::SIZE;
        let mut colors = Vec::new();
        for _ in 0..u32_at(&b, head::ITEMS) {
            colors.push(u32_at(&b, at + item::COLOR));
            let verbs = u32_at(&b, at + item::VERBS) as usize;
            let points = u32_at(&b, at + item::POINTS) as usize;
            at += item::SIZE + verbs.next_multiple_of(4) + points * 8;
        }
        assert_eq!(at, b.len());
        assert_eq!(colors, [0, 0xFFFF0000, 0]);
    }

    #[test]
    fn bad_tex_is_none() {
        assert!(render(r"\frac{a}{", false).is_none());
        assert!(render(r"\notacommand", false).is_none());
    }

    #[test]
    fn inline_is_smaller_than_display() {
        let i = render(r"\sum_{i=0}^n i", false).unwrap();
        let d = render(r"\sum_{i=0}^n i", true).unwrap();
        assert!(f32_at(&d, head::HEIGHT) > f32_at(&i, head::HEIGHT));
    }
}
