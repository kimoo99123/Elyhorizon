//! Writes the three menus as SVG, to look at without starting the game: `cargo run --example preview`.
use horizon_hooks::screens::{Canvas, Entry, Host, OverlayScreen};
use horizon_king_menus::{MENU, MODS, WARDROBE, data::MODS as MODELS, title};

struct Svg(String, (f32, f32));
impl Canvas for Svg {
    fn size(&self) -> (f32, f32) {
        (427.0, 240.0)
    }
    fn cursor(&self) -> (f32, f32) {
        self.1
    }
    fn quad(&mut self, p: [[f32; 2]; 4], c: u32) {
        let pts: String = p.iter().map(|[x, y]| format!("{x},{y} ")).collect();
        let a = f64::from(c >> 24) / 255.0;
        self.0 += &format!(
            "<polygon points='{pts}' fill='#{:06x}' fill-opacity='{a}'/>",
            c & 0xFF_FFFF
        );
    }
    fn text(&mut self, x: f32, y: f32, t: &str, c: u32, _: bool) {
        let w = self.text_width(t);
        self.0 += &format!(
            "<text x='{x}' y='{}' textLength='{w}' lengthAdjust='spacingAndGlyphs' font-family='monospace' font-size='9' fill='#{:06x}'>{t}</text>",
            y + 7.5,
            c & 0xFF_FFFF
        );
    }
    fn text_key(&mut self, x: f32, y: f32, k: &str, c: u32, s: bool) {
        self.text(x, y, k, c, s);
    }
    fn text_width(&self, t: &str) -> f32 {
        t.len() as f32 * 5.6
    }
    fn key_width(&self, k: &str) -> f32 {
        self.text_width(k)
    }
    fn key_text(&self, k: &str) -> String {
        k.into()
    }
    fn background(&mut self) {}
    fn foreground(&mut self) {}
}
struct Demo;
impl Host for Demo {
    fn close(&mut self) {}
    fn choose(&mut self, _: &str) {}
    fn refresh(&mut self) {}
    fn entries(&mut self) -> Vec<Entry> {
        MODELS
            .iter()
            .map(|m| Entry {
                id: m.id.into(),
                label: if m.on { "on" } else { "off" }.into(),
            })
            .collect()
    }
    fn enabled(&self, _id: &str) -> bool {
        true
    }
    fn account(&self) -> Option<String> {
        Some("Steve (launcher)".into())
    }
}
fn main() -> std::io::Result<()> {
    let screens: [(&str, Option<&dyn OverlayScreen>); 4] = [
        ("start", None),
        ("rshift", Some(&MENU)),
        ("mods", Some(&MODS)),
        ("wardrobe", Some(&WARDROBE)),
    ];
    for (name, screen) in screens {
        let mut svg = Svg(String::new(), (-1.0, -1.0));
        match screen {
            Some(s) => {
                svg.quad(
                    [[0.0, 0.0], [0.0, 240.0], [427.0, 240.0], [427.0, 0.0]],
                    0xFF46_663A,
                );
                s.draw(&mut svg, &mut Demo);
            }
            None => title::draw(&mut svg, "Steve (offline)"),
        }
        std::fs::write(
            format!("{name}.svg"),
            format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='1281' height='720' viewBox='0 0 427 240'>{}</svg>",
                svg.0
            ),
        )?;
    }
    Ok(())
}
