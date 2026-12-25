use resvg::{tiny_skia, usvg};
use std::fmt::Write;
use ttf_parser::{Face, OutlineBuilder};
use unicode_width::UnicodeWidthChar;

const XTERM_COLORS: [u32; 16] = [
    0x000000, 0xcd0000, 0x00cd00, 0xcdcd00, 0x0000ee, 0xcd00cd, 0x00cdcd, 0xe5e5e5, 0x7f7f7f,
    0xff0000, 0x00ff00, 0xffff00, 0x5c5cff, 0xff00ff, 0x00ffff, 0xffffff,
];

struct Style {
    fg: u32,
    bg: u32,
    bold: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fg: XTERM_COLORS[7],
            bg: XTERM_COLORS[0],
            bold: false,
        }
    }
}

impl Style {
    fn apply(&mut self, sgr: &str) {
        let mut codes = sgr.split(';').map(|v| v.parse::<u8>().unwrap());
        while let Some(code) = codes.next() {
            match code {
                0 => *self = Self::default(),
                1 => self.bold = true,
                22 => self.bold = false,
                30..=37 => self.fg = XTERM_COLORS[(code - 30) as usize],
                40..=47 => self.bg = XTERM_COLORS[(code - 40) as usize],
                90..=97 => self.fg = XTERM_COLORS[(code - 90 + 8) as usize],
                100..=107 => self.bg = XTERM_COLORS[(code - 100 + 8) as usize],
                39 => self.fg = XTERM_COLORS[7],
                49 => self.bg = XTERM_COLORS[0],
                38 | 48 => {
                    let color = match codes.next() {
                        Some(2) => u32::from_be_bytes([
                            0,
                            codes.next().unwrap(),
                            codes.next().unwrap(),
                            codes.next().unwrap(),
                        ]),
                        Some(5) => match codes.next().unwrap() {
                            n @ 0..=15 => XTERM_COLORS[n as usize],
                            n @ 16..=231 => {
                                let n = n - 16;
                                let level = |i: u8| if i == 0 { 0 } else { 55 + i * 40 };
                                u32::from_be_bytes([
                                    0,
                                    level(n / 36),
                                    level(n / 6 % 6),
                                    level(n % 6),
                                ])
                            }
                            n => u32::from(8 + (n - 232) * 10) * 0x010101,
                        },
                        _ => panic!("unsupported color {sgr}"),
                    };
                    if code == 38 {
                        self.fg = color
                    } else {
                        self.bg = color
                    }
                }
                _ => panic!("unsupported SGR {sgr}"),
            }
        }
    }
}

#[derive(Default)]
struct Outline(String);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        write!(self.0, "M{x} {y}").unwrap();
    }
    fn line_to(&mut self, x: f32, y: f32) {
        write!(self.0, "L{x} {y}").unwrap();
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        write!(self.0, "Q{a} {b} {x} {y}").unwrap();
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        write!(self.0, "C{a} {b} {c} {d} {x} {y}").unwrap();
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

fn glyph(
    font: &Face,
    ch: char,
    x: usize,
    y: usize,
    width: usize,
    bold: bool,
) -> Result<String, String> {
    let mut outline = Outline::default();
    let id = font.glyph_index(ch).ok_or_else(|| {
        format!(
            "font missing {ch} (U+{:04X}), select a Nerd Font Mono with --font",
            ch as u32
        )
    })?;
    font.outline_glyph(id, &mut outline)
        .ok_or_else(|| format!("no outline for {ch}"))?;
    let advance = f32::from(font.glyph_hor_advance(id).unwrap());
    let scale = (16.0 / f32::from(font.units_per_em())).min(width as f32 / advance);
    let x = x as f32 + (width as f32 - advance * scale) / 2.0;
    let y =
        y as f32 + 12.0 + (f32::from(font.ascender()) + f32::from(font.descender())) * scale / 2.0;
    let stroke = if bold { 0.4 / scale } else { 0.0 };
    Ok(format!(
        r#"<path transform="translate({x} {y}) scale({scale} -{scale})" stroke-width="{stroke}" d="{}"/>"#,
        outline.0
    ))
}

pub(super) fn svg(cols: u16, screen: &str, font: Option<&Face>) -> Result<String, String> {
    let width = cols * 10 + 32;
    let height = screen.lines().count() * 24 + 32;
    let mut image = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {width} {height}" font-family="monospace" font-size="16">
<rect width="{width}" height="{height}" fill="#{:06x}"/>
"##,
        width * 2,
        height * 2,
        XTERM_COLORS[0]
    );
    let mut style = Style::default();
    for (row, line) in screen.lines().enumerate() {
        let y = 16 + row * 24;
        let mut x = 16;
        for (i, part) in line.split("\x1b[").enumerate() {
            let text = if i == 0 {
                part
            } else {
                let (sgr, rest) = part.split_once('m').expect("expected SGR");
                style.apply(sgr);
                rest
            };
            for ch in text.chars() {
                let w = ch.width().expect("unexpected control character") * 10;
                let Style { fg, bg, bold } = style;
                if bg != XTERM_COLORS[0] {
                    writeln!(
                        image,
                        r##"<rect x="{x}" y="{y}" width="{w}" height="24" fill="#{bg:06x}"/>"##
                    )
                    .unwrap();
                }
                if ch != ' ' {
                    let shape = match ch {
                        // Powerline triangles must cover the full cell, including line spacing.
                        '\u{e0b0}' => format!(r#"<path d="M{x} {y}l10 12-10 12Z"/>"#),
                        '\u{e0b2}' => format!(r#"<path d="M{x} {}l10-12v24Z"/>"#, y + 12),
                        _ if let Some(face) = font => glyph(face, ch, x, y, w, bold)?,
                        _ => format!(r#"<text x="{x}" y="{}">&#{};</text>"#, y + 18, ch as u32),
                    };
                    writeln!(
                        image,
                        r##"<g fill="#{fg:06x}" stroke="#{fg:06x}" stroke-width="0">{shape}</g>"##
                    )
                    .unwrap();
                }
                x += w;
            }
        }
    }
    Ok(image + "</svg>\n")
}

pub(super) fn rasterize(svg: &str) -> tiny_skia::Pixmap {
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap
}

#[test]
fn theme_colors_reset_independently() {
    let mut style = Style::default();
    style.apply("31;104");
    assert_eq!(style.fg, 0xcd0000);
    assert_eq!(style.bg, 0x5c5cff);
    style.apply("1;38;2;30;30;46;48;2;137;180;250");
    assert!(style.bold);
    assert_eq!(style.fg, 0x1e1e2e);
    assert_eq!(style.bg, 0x89b4fa);
    style.apply("39");
    assert_eq!(style.fg, 0xe5e5e5);
    assert_eq!(style.bg, 0x89b4fa);
    style.apply("38;5;196;48;5;244");
    assert_eq!(style.fg, 0xff0000);
    assert_eq!(style.bg, 0x808080);
    style.apply("0");
    assert!(!style.bold);
    assert_eq!(style.bg, 0x000000);
}
