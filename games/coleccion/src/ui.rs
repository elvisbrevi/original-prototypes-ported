// The museum is painted in virtual 960 × 540 coordinates. The cover and playing
// field share an atlas address but have different artwork.
use crate::{
    Partida,
    comun::{ALTO, ANCHO, Ficha, Lienzo},
    juegos::LISTA,
    sonido::Sonido,
};
use macroquad::prelude::*;
pub mod feedback;
mod lighting;
use feedback::{Button, Feedback};
pub mod portrait;
pub mod scenery;

pub(crate) const INK: Color = Color::new(0.033, 0.098, 0.192, 1.);
pub(crate) const CREAM: Color = Color::new(1., 0.946, 0.808, 1.);
pub(crate) const AMBER: Color = Color::new(1., 0.77, 0.09, 1.);
const TEAL: Color = Color::new(0.0, 0.67, 0.67, 1.);
const SHADE: Color = Color::new(0.015, 0.026, 0.06, 0.6);
pub const SETTINGS: Rect = Rect::new(888., 0., 72., 70.);
pub const PLAY: Rect = Rect::new(340., 375., 278., 74.);
pub const PREV: Rect = Rect::new(0., 118., 209., 234.);
pub const NEXT: Rect = Rect::new(748., 118., 212., 234.);
pub const BACK: Rect = Rect::new(320., 397., 320., 57.);
pub const PAUSE: Rect = Rect::new(892., 0., 68., 66.);
pub const MUTE: Rect = Rect::new(0., 0., 72., 70.);

pub fn tile(i: usize) -> Rect {
    Rect::new(56. + 78. * i as f32, 462., 68., 65.)
}
pub fn option(i: usize) -> Rect {
    Rect::new(305., 215. + i as f32 * 71., 350., 56.)
}
pub fn slider(i: usize) -> Rect {
    Rect::new(284., 165. + i as f32 * 73., 392., 60.)
}
pub fn tick(x: f32) -> i32 {
    ((x - 304.) / 3.52).round().clamp(0., 100.) as i32
}

pub(crate) fn rounded(r: Rect, radius: f32, c: Color) {
    let a = radius.min(r.h * 0.5).min(r.w * 0.5);
    draw_rectangle(r.x + a, r.y, r.w - 2. * a, r.h, c);
    draw_rectangle(r.x, r.y + a, a, r.h - 2. * a, c);
    draw_rectangle(r.right() - a, r.y + a, a, r.h - 2. * a, c);
    for x in [r.x + a, r.right() - a] {
        for y in [r.y + a, r.bottom() - a] {
            draw_circle(x, y, a, c);
        }
    }
}
pub(crate) fn grow(r: Rect, amount: f32) -> Rect {
    Rect::new(
        r.x - amount,
        r.y - amount,
        r.w + amount * 2.,
        r.h + amount * 2.,
    )
}
fn offset(r: Rect, y: f32) -> Rect {
    Rect::new(r.x, r.y + y, r.w, r.h)
}
pub fn badge(x: f32, w: f32) {
    badge_at(vec2(x + w * 0.5, 30.), w);
}

pub fn badge_at(center: Vec2, w: f32) {
    let r = Rect::new(center.x - w * 0.5, center.y - 19., w, 38.);
    rounded(offset(grow(r, 2.), 2.), 21., SHADE);
    rounded(grow(r, 1.6), 21., CREAM);
    rounded(r, 19., INK);
}

#[derive(Clone)]
pub struct Panel {
    image: Texture2D,
    crop: Rect,
}

impl Panel {
    fn quadrant(image: &Texture2D, cell: usize) -> Self {
        let (w, h) = (image.width() * 0.5, image.height() * 0.5);
        let crop = grow(
            Rect::new((cell % 2) as f32 * w, (cell / 2) as f32 * h, w, h),
            -4.,
        );
        Self {
            image: image.clone(),
            crop,
        }
    }

    pub(crate) fn paint(&self, r: Rect, tint: Color) {
        draw_texture_ex(
            &self.image,
            r.x,
            r.y,
            tint,
            DrawTextureParams {
                dest_size: Some(r.size()),
                source: Some(self.crop),
                ..Default::default()
            },
        );
    }
}

// Cover the original painted lettering with a curved, typeset marquee.
fn marquee(font: &Font, vertical_scale: Option<f32>) {
    let portrait = vertical_scale.is_some();
    let sy = vertical_scale.unwrap_or(1.);
    let (cx, baseline, width, edge_y) = if portrait {
        (270., 75., 366., 82.)
    } else {
        (480., 46., 438., 50.)
    };
    let stretch = width / 438.;
    let curve = |dx: f32| (dx / (226. * stretch)).powi(2);
    for col in -230..230 {
        let x = col as f32 * stretch;
        let t = curve(x);
        let edge = edge_y + 12. * t;
        draw_rectangle(
            cx + x,
            0.,
            stretch + 0.5,
            edge * sy,
            Color::new(0.005 + t * 0.008, 0.055 + t * 0.027, 0.147 + t * 0.061, 1.),
        );
    }
    let title = "BREVI MUSEUM";
    let advance = |ch: char| {
        if ch == ' ' {
            16.
        } else {
            measure_text(&ch.to_string(), Some(font), 108, 0.5).width + 1.6
        }
    };
    let fit = width / title.chars().map(advance).sum::<f32>();
    let mut pen = -width * 0.5;
    for ch in title.chars() {
        let dx = pen + advance(ch) * 0.5 * fit;
        let x = cx + pen;
        let y = (baseline + 10. * curve(dx)) * sy;
        if ch != ' ' {
            for (off, color) in [
                (2.0, Color::from_hex(0x000716)),
                (1.0, Color::from_hex(0xca8337)),
                (0., Color::from_hex(0xffebc8)),
            ] {
                draw_text_ex(
                    &ch.to_string(),
                    x,
                    y + off,
                    TextParams {
                        font: Some(font),
                        font_size: 108,
                        font_scale: 0.5 * stretch * sy,
                        font_scale_aspect: fit / (stretch * sy),
                        rotation: dx * 22. / (226. * 226.),
                        color,
                        ..Default::default()
                    },
                );
            }
        }
        pen += advance(ch) * fit;
    }
}

pub struct Gallery {
    brand: Font,
    lights: lighting::Lighting,
    frame: Texture2D,
    portrait: Texture2D,
    winter: Texture2D,
    upright: Texture2D,
    covers: Vec<Panel>,
    pub canvases: Vec<Lienzo>,
}

// The illustrated frames have a magenta matte in the exhibition windows.
fn frame_image(bytes: &[u8]) -> Texture2D {
    let mut image = Image::from_file_with_format(bytes, Some(ImageFormat::Jpeg)).unwrap();
    for pixel in image.bytes.as_chunks_mut::<4>().0 {
        if pixel[0].min(pixel[2]).saturating_sub(pixel[1]) > 62 {
            pixel.fill(0);
        }
    }
    Texture2D::from_image(&image)
}

impl Gallery {
    pub fn load() -> Self {
        let frame = frame_image(include_bytes!("../assets/gallery/museum.jpg"));
        let portrait = frame_image(include_bytes!("../assets/gallery/portrait.jpg"));
        let jpg = |bytes: &[u8]| Texture2D::from_file_with_format(bytes, Some(ImageFormat::Jpeg));
        let backgrounds = [
            jpg(include_bytes!("../assets/gallery/valleys.jpg")),
            jpg(include_bytes!("../assets/gallery/fields.jpg")),
            jpg(include_bytes!("../assets/gallery/night.jpg")),
        ];
        let exhibits = [
            jpg(include_bytes!("../assets/gallery/adventures.jpg")),
            jpg(include_bytes!("../assets/gallery/sports.jpg")),
            jpg(include_bytes!("../assets/gallery/fantasy.jpg")),
        ];
        let strips = Texture2D::from_file_with_format(
            include_bytes!("../assets/gallery/parallax.png"),
            Some(ImageFormat::Png),
        );
        let factory = Panel::quadrant(&backgrounds[2], 3);
        let font = load_ttf_font_from_bytes(include_bytes!(
            "../../super-happy-jump/fuentes/Nunito-Black.ttf"
        ))
        .expect("embedded font");
        // Preload both sizes before submitting any draws. Growing a font atlas
        // mid-frame invalidates pending WebGL texture references.
        for size in [28, 52] {
            font.populate_font_cache(&Font::ascii_character_list(), size);
        }
        font.populate_font_cache(&['B', 'R', 'E', 'V', 'I', 'M', 'U', 'S'], 108);
        let terrain = jpg(include_bytes!("../assets/gallery/terrain.jpg"));
        let materials = jpg(include_bytes!("../assets/gallery/materials.jpg"));
        let ledges = jpg(include_bytes!("../assets/gallery/ledges.jpg"));
        let mut covers = Vec::new();
        let mut canvases = Vec::new();
        for f in LISTA {
            let (sheet, cell) = f.artwork;
            covers.push(Panel::quadrant(&exhibits[sheet], cell));
            canvases.push(Lienzo::nuevo(
                f,
                font.clone(),
                scenery::Scenery {
                    sky: Panel::quadrant(&backgrounds[sheet], cell),
                    factory: factory.clone(),
                    strips: strips.clone(),
                },
                terrain.clone(),
                materials.clone(),
                ledges.clone(),
            ));
        }
        Self {
            brand: font,
            lights: lighting::Lighting::new(),
            frame,
            portrait,
            upright: jpg(include_bytes!("../assets/gallery/upright.jpg")),
            winter: jpg(include_bytes!("../assets/gallery/christmas.jpg")),
            covers,
            canvases,
        }
    }

    pub fn menu(
        &self,
        index: usize,
        best: u32,
        touch: bool,
        fx: &Feedback,
        hover: Option<Vec2>,
        sound: bool,
    ) {
        let f = &LISTA[index];
        let l = &self.canvases[index];
        let count = LISTA.len();
        let slide = fx.slide;
        self.lights.begin(fx.switched, 0.);
        let side = Color::new(0.79, 0.82, 0.88, 1.);
        self.covers[(index + count - 1) % count].paint(Rect::new(-142., 107., 375., 240.), side);
        self.covers[(index + 1) % count].paint(Rect::new(719., 107., 375., 240.), side);
        self.covers[index].paint(Rect::new(203. + slide * 15., 61., 543., 269.), WHITE);
        draw_texture_ex(
            &self.frame,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(ANCHO, ALTO)),
                ..Default::default()
            },
        );
        self.lights.finish(fx.switched, 0.);
        marquee(&self.brand, None);
        for (button, x, sign, region) in [
            (Button::Prev, 182., -1., PREV),
            (Button::Next, 771., 1., NEXT),
        ] {
            let color = if hover.is_some_and(|p| region.contains(p)) {
                Color::from_hex(0xffdc5b)
            } else {
                AMBER
            };
            let p = disc(vec2(x, 244.), 32., color, fx.depth(button));
            chevron(p, vec2(sign, 0.), INK);
        }
        tools(vec2(31., 29.), vec2(930., 29.), 23., fx, sound);
        play(
            l,
            Rect::new(341., 376., 274., 58.),
            fx.depth(Button::Play),
            hover.is_some_and(|p| PLAY.contains(p)),
        );
        l.fit(
            f.titulo,
            vec2(474., 321.),
            27,
            269.,
            Color::from_hex(0x341c0b),
        );
        let label = if best == 0 {
            format!("{}", f.anio)
        } else {
            format!("{}    ·    BEST  {}", f.anio, score(f, best))
        };
        l.fit(
            &label,
            vec2(474., 347.),
            17,
            266.,
            Color::from_hex(0x6a3710),
        );
        let hint = if touch { f.touch_hint } else { f.hint };
        let w = (hint.chars().count() as f32 * 8.4 + 26.).min(460.);
        rounded(
            Rect::new(474. - w * 0.5, 265., w, 28.),
            13.,
            Color::new(0.018, 0.055, 0.11, 0.87),
        );
        l.fit(hint, vec2(474., 279.), 17, w - 18., CREAM);
        for (i, entry) in LISTA.iter().enumerate() {
            let mut r = tile(i);
            let selected = i == index;
            if selected || hover.is_some_and(|p| r.contains(p)) {
                r.y -= 5.;
            }
            let depth = fx.depth(Button::Exhibit(i));
            rounded(offset(grow(r, 3.), 5.), 13., INK);
            r = inset_face(r, depth, 5.);
            if selected {
                rounded(grow(r, 5.), 13., AMBER);
            }
            rounded(
                grow(r, 2.),
                11.,
                if selected {
                    CREAM
                } else {
                    Color::from_hex(0x7fa3be)
                },
            );
            enamel(r, 9., entry.color, depth);
            let pop = if selected { slide.abs() * 6. } else { 0. };
            self.canvases[i].icon(r.center(), 57. + pop);
        }
    }
}

// The base stays fixed while the cap, highlight and label travel together.
fn inset_face(r: Rect, depth: f32, stroke: f32) -> Rect {
    offset(grow(r, -1.7 * depth), stroke * depth)
}

fn enamel(r: Rect, radius: f32, color: Color, depth: f32) {
    let shade = 1. - depth * 0.13;
    let body = Color::new(color.r * shade, color.g * shade, color.b * shade, color.a);
    rounded(r, radius, body);
    let light = Color {
        a: 0.24 * (1. - depth).max(0.),
        ..CREAM
    };
    rounded(
        Rect::new(r.x + radius, r.y + 2., r.w - radius * 2., 2.5),
        1.,
        light,
    );
}

fn disc(p: Vec2, radius: f32, color: Color, depth: f32) -> Vec2 {
    let base = if color == AMBER {
        Color::from_hex(0xa6490b)
    } else {
        INK
    };
    draw_circle(p.x, p.y + 5., radius + 5., INK);
    draw_circle(p.x, p.y + 5., radius + 3., base);
    let center = p + vec2(0., depth * 5.);
    let r = radius - depth * 1.65;
    draw_circle(center.x, center.y, r + 2., CREAM);
    let shade = 1. - depth * 0.13;
    draw_circle(
        center.x,
        center.y,
        r,
        Color::new(color.r * shade, color.g * shade, color.b * shade, 1.),
    );
    let mut a = center + Vec2::from_angle(-2.47) * (r - 3.);
    for i in 1..=9 {
        let b = center + Vec2::from_angle(-2.47 + i as f32 * 0.15) * (r - 3.);
        draw_line(
            a.x,
            a.y,
            b.x,
            b.y,
            2.,
            Color {
                a: (1. - depth).max(0.) * 0.4,
                ..CREAM
            },
        );
        a = b;
    }
    center
}

fn chevron(p: Vec2, d: Vec2, c: Color) {
    let edge = p + d * 7.;
    for sign in [-1., 1.] {
        let a = p - d * 6. + d.perp() * 12. * sign;
        draw_line(a.x, a.y, edge.x, edge.y, 7., c);
        draw_circle(a.x, a.y, 3.5, c);
    }
    draw_circle(edge.x, edge.y, 3.5, c);
}

fn play(l: &Lienzo, r: Rect, depth: f32, hover: bool) {
    rounded(offset(grow(r, 4.), 7.), 30., INK);
    rounded(offset(grow(r, 3.), 6.), 29., Color::from_hex(0xa6490b));
    let r = inset_face(r, depth, 6.);
    rounded(grow(r, 3.), 29., CREAM);
    enamel(
        r,
        26.,
        if hover {
            Color::from_hex(0xffda50)
        } else {
            AMBER
        },
        depth,
    );
    let p = vec2(r.x + 50., r.center().y);
    draw_triangle(
        p + vec2(-8., -14.),
        p + vec2(-8., 14.),
        p + vec2(13., 0.),
        INK,
    );
    l.texto("PLAY", r.center(), 38. - 2. * depth, INK);
}

fn tools(left: Vec2, right: Vec2, radius: f32, fx: &Feedback, sound: bool) {
    let blue = Color::from_hex(0x103e61);
    speaker(disc(left, radius, blue, fx.depth(Button::Mute)), sound);
    let p = disc(right, radius, blue, fx.depth(Button::Settings));
    for (dy, dx) in [(-9., 5.), (0., -6.), (9., 6.)] {
        draw_line(p.x - 14., p.y + dy, p.x + 14., p.y + dy, 3., CREAM);
        draw_circle(p.x + dx, p.y + dy, 4., CREAM);
    }
}

fn speaker(p: Vec2, on: bool) {
    let (x, y) = (p.x, p.y);
    draw_rectangle(x - 14., y - 5., 8., 10., CREAM);
    draw_triangle(
        p + vec2(-11., 0.),
        p + vec2(0., -11.),
        p + vec2(0., 11.),
        CREAM,
    );
    if on {
        for radius in [9., 14.] {
            let mut last = vec2(x + 0.7 * radius, y - 0.7 * radius);
            for i in 1..=10 {
                let a = std::f32::consts::FRAC_PI_4 * (i as f32 / 5. - 1.);
                let q = p + vec2(a.cos(), a.sin()) * radius;
                draw_line(last.x, last.y, q.x, q.y, 2.5, CREAM);
                last = q;
            }
        }
    } else {
        for sign in [-1., 1.] {
            draw_line(x + 5., y + sign * 5., x + 15., y - sign * 5., 3., AMBER);
        }
    }
}

fn star(p: Vec2, r: f32) {
    let tip = |i: i32| {
        p + Vec2::from_angle((i as f32 * 0.2 - 0.5) * std::f32::consts::PI)
            * if i % 2 == 0 { r } else { r * 0.5 }
    };
    for i in 0..10 {
        draw_triangle(p, tip(i), tip(i + 1), AMBER);
    }
}

pub fn hud(l: &Lienzo, f: &Ficha, points: u32, fx: &Feedback) {
    // On the first ledge in Project Nutria the player starts under this badge.
    let x = if f.slug == "proyecto-nutria" {
        459.
    } else {
        12.
    };
    badge(x, 101.);
    if f.unit == "s" {
        draw_circle_lines(x + 19., 30., 10., 2.5, AMBER);
        draw_line(x + 19., 30., x + 19., 24., 2., AMBER);
        draw_line(x + 19., 30., x + 24., 32., 2., AMBER);
    } else if f.slug == "super-happy-jump" {
        l.sprite(4, vec2(x + 23., 30.), 26.);
    } else {
        star(vec2(x + 23., 30.), 13.);
    }
    let value = hud_value(f, points);
    l.display(&value, vec2(x + 64., 30.), 21., 61., CREAM);
    let p = disc(vec2(926., 29.), 19., INK, fx.depth(Button::Pause));
    for x in [p.x - 7., p.x + 2.] {
        rounded(Rect::new(x, p.y - 8., 5., 16.), 2., CREAM);
    }
}

fn hud_value(f: &Ficha, points: u32) -> String {
    if f.unit == "s" {
        format!("{:02}:{:02}", points / 60, points % 60)
    } else {
        points.to_string()
    }
}

fn score(f: &Ficha, n: u32) -> String {
    if f.unit == "s" {
        return format!("{}:{:02}", n / 60, n % 60);
    }
    let unit = if n == 1 {
        f.unit.trim_end_matches('s')
    } else {
        f.unit
    };
    format!("{n} {unit}")
}

pub fn dim(layout: Option<portrait::Layout>) {
    if let Some(layout) = layout {
        layout.modal();
        layout.shade();
    } else {
        draw_rectangle(0., 0., ANCHO, ALTO, SHADE);
    }
}

fn card(l: &Lienzo, heading: &str) {
    let r = Rect::new(228., 57., 504., 425.);
    rounded(offset(grow(r, 6.), 8.), 31., SHADE);
    rounded(grow(r, 6.), 31., INK);
    rounded(grow(r, 3.), 28., AMBER);
    rounded(r, 25., CREAM);
    rounded(grow(r, -10.), 19., Color::from_hex(0xdcad6e));
    rounded(grow(r, -12.), 17., CREAM);
    for x in [269., 691.] {
        star(vec2(x, 112.), 12.);
    }
    l.display(heading, vec2(480., 111.), 39., 370., INK);
}
fn button(l: &Lienzo, r: Rect, text: &str, active: bool, depth: f32) {
    rounded(offset(grow(r, 2.), 4.), 18., INK);
    let r = inset_face(r, depth, 4.);
    rounded(grow(r, 2.), 18., INK);
    enamel(
        r,
        16.,
        if active {
            AMBER
        } else {
            Color::from_hex(0xffdfad)
        },
        depth,
    );
    if active {
        let p = vec2(r.x + 28., r.center().y);
        draw_triangle(p + vec2(-5., -8.), p + vec2(-5., 8.), p + vec2(7., 0.), INK);
    }
    l.texto(text, r.center(), 26., INK);
}
pub fn pause_menu(l: &Lienzo, f: &Ficha, focus: usize, touch: bool, fx: &Feedback) {
    card(l, "PAUSED");
    l.fit(f.titulo, vec2(480., 155.), 24, 440., INK);
    l.fit(
        if touch { f.touch_hint } else { f.ayuda },
        vec2(480., 184.),
        17,
        454.,
        INK,
    );
    for (i, label) in ["Resume", "Audio settings", "Back to museum"]
        .iter()
        .enumerate()
    {
        button(l, option(i), label, i == focus, fx.depth(Button::Option(i)));
    }
}
pub fn audio(l: &Lienzo, sound: &Sonido, focus: usize, fx: &Feedback) {
    card(l, "AUDIO");
    for (i, label) in ["Music", "Sound effects"].iter().enumerate() {
        let level = sound.level(i);
        let y = slider(i).y;
        l.texto(label, vec2(376., y + 4.), 21., INK);
        l.texto(&format!("{level}%"), vec2(627., y + 4.), 20., INK);
        let w = 3.52 * level as f32;
        rounded(Rect::new(299., y + 27., 362., 13.), 6., INK);
        rounded(Rect::new(299., y + 27., w + 10., 13.), 6., TEAL);
        let depth = fx.depth(Button::Audio(i));
        let y = y + 3. * depth;
        draw_circle(304. + w, y + 33., 13. + 3. * depth, INK);
        draw_circle(
            304. + w,
            y + 33.,
            10. + depth * 2.,
            if focus == i { AMBER } else { CREAM },
        );
    }
    button(
        l,
        slider(2),
        if sound.activo() {
            "Mute all   (M)"
        } else {
            "Unmute   (M)"
        },
        focus == 2,
        fx.depth(Button::Audio(2)),
    );
    button(l, BACK, "Back", focus == 3, fx.depth(Button::Back));
}
pub fn results(l: &Lienzo, f: &Ficha, p: &Partida, focus: usize, fx: &Feedback) {
    card(
        l,
        if p.nuevo_record {
            "NEW RECORD!"
        } else {
            "GAME OVER"
        },
    );
    l.icon(vec2(359., 205.), 105.);
    l.display(
        &score(f, p.juego.puntos()),
        vec2(543., 194.),
        35.,
        238.,
        INK,
    );
    let best = if p.nuevo_record {
        "Previous best"
    } else {
        "Best"
    };
    l.fit(
        &format!("{best}   {}", score(f, p.record)),
        vec2(543., 237.),
        20,
        246.,
        INK,
    );
    for (i, label) in ["Play again", "Back to museum"].iter().enumerate() {
        button(
            l,
            option(i + 1),
            label,
            i == focus,
            fx.depth(Button::Option(i + 1)),
        );
    }
}
