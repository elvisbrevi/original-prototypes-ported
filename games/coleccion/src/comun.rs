// Lo que comparten los minijuegos: la pantalla virtual, la entrada de cada paso, el lienzo con el
// atlas de sprites, la ficha con la que cada juego se presenta en el menú y los efectos de sonido
// que piden.

use std::cell::RefCell;

use macroquad::prelude::*;
use museo::ConfigTactil;

pub const ANCHO: f32 = 960.0;
pub const ALTO: f32 = 540.0;
pub const WIDE: Rect = Rect::new(0., 0., ANCHO, ALTO);
/// Los minijuegos avanzan a pasos fijos de 1/60 s.
pub const DT: f32 = 1.0 / 60.0;

thread_local! {
    /// Los efectos pedidos desde el último frame: los sueltos y los continuos. Los toca sonido.rs.
    static PEDIDOS: RefCell<(Vec<&'static str>, Vec<&'static str>)> =
        const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Toca una vez el efecto `nombre` del juego (sus nombres están en games/coleccion/sonido.json).
pub fn sonar(nombre: &'static str) {
    // El tope evita que crezca en los tests, que avanzan sin nadie que toque los efectos.
    PEDIDOS.with_borrow_mut(|(sueltos, _)| {
        if sueltos.len() < 8 && !sueltos.contains(&nombre) {
            sueltos.push(nombre)
        }
    });
}

/// Mantiene sonando en loop el efecto `nombre` mientras se pida en cada paso (un motor, un imán).
pub fn sostener(nombre: &'static str) {
    PEDIDOS.with_borrow_mut(|(_, continuos)| {
        if !continuos.contains(&nombre) {
            continuos.push(nombre)
        }
    });
}

/// Los efectos pedidos (sueltos, continuos) desde la última vez; quedan vacíos.
pub fn pedidos() -> (Vec<&'static str>, Vec<&'static str>) {
    PEDIDOS.with_borrow_mut(std::mem::take)
}

/// Xorshift con semilla para los niveles generados: el mismo número de nivel da el mismo nivel, y
/// las pruebas no dependen del generador global de macroquad.
pub struct Azar(u64);

impl Azar {
    pub fn nuevo(semilla: u64) -> Self {
        Self(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// En [0, 1).
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    /// Un entero en [0, n).
    pub fn hasta(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n - 1)
    }

    pub fn barajar<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.hasta(i + 1));
        }
    }
}

/// La entrada de un paso, igual con teclado, ratón o controles táctiles.
#[derive(Clone, Copy, Default)]
pub struct Entrada {
    pub izquierda: bool,
    pub derecha: bool,
    pub arriba: bool,
    pub abajo: bool,
    /// Botón A (disparar, imán, patear...): Z, J o Shift; el segundo botón táctil.
    pub a: bool,
    /// Botón B (saltar): X, K o Espacio; el primer botón táctil.
    pub b: bool,
    pub a_pulsado: bool,
    pub b_pulsado: bool,
    /// Dónde está apretado el ratón o el dedo (fuera de los controles), en la pantalla virtual.
    pub puntero: Option<Vec2>,
    /// El ratón o el dedo se apretó en este paso.
    pub toque: bool,
}

impl Entrada {
    /// Cualquier forma de apretar (tocar, A o B), para los juegos de un botón.
    pub fn accion(&self) -> bool {
        self.toque || self.a_pulsado || self.b_pulsado
    }
}

/// Un juego de la colección: una partida que no termina hasta que el jugador pierde.
pub trait Minijuego {
    /// Avanza un paso de `DT` segundos.
    fn paso(&mut self, e: &Entrada);
    /// Dibuja en la pantalla virtual de ANCHO x ALTO (los puntos los dibuja la colección).
    fn dibujar(&self, l: &Lienzo);
    /// Atlas column and visible world bounds for games with a portrait camera.
    fn portrait_view(&self, _aspect: f32) -> Option<(usize, Rect)> {
        None
    }
    /// Games with a dedicated touch board can draw directly at the phone's aspect ratio.
    fn dibujar_vertical(&self, l: &Lienzo, _area: Rect) {
        self.dibujar(l);
    }
    fn puntos(&self) -> u32;
    /// El jugador perdió (y terminó su animación): la colección ofrece otra partida.
    fn terminado(&self) -> bool;
}

/// Cómo se presenta un juego en la colección.
pub struct Ficha {
    /// Nombre del juego en games/ y clave de su récord.
    pub slug: &'static str,
    pub titulo: &'static str,
    pub anio: u16,
    /// Sheet and quadrant shared by a diorama and its playable landscape.
    pub artwork: (usize, usize),
    pub unit: &'static str,
    pub hint: &'static str,
    pub touch_hint: &'static str,
    /// Los controles, en una línea.
    pub ayuda: &'static str,
    /// Color de fondo de su tarjeta en el menú.
    pub color: Color,
    /// Per-game controls. Pause is a separate shared hit target.
    pub tactil: ConfigTactil,
    /// Four columns of 128 px sprites, including the museum sticker in slot 15.
    pub atlas: &'static [u8],
    /// Gameplay frames with a light outer stroke around the original ink.
    pub outlined: &'static [usize],
    pub nuevo: fn() -> Box<dyn Minijuego>,
}

/// Choose the top face with the most room under the feet, including at seams.
/// Rendering only: each game retains its own landing and jump tolerances.
pub fn support_at(feet: Vec2, reach: Vec2, surfaces: impl Iterator<Item = Rect>) -> Option<Rect> {
    let margin = |s: &Rect| (feet.x - s.x).min(s.right() - feet.x);
    surfaces
        .filter(|s| (s.y - feet.y).abs() <= reach.y && margin(s) >= -reach.x)
        .max_by(|a, b| margin(a).total_cmp(&margin(b)))
}

/// The first running frame plants the leading foot, the last plants the trailing
/// one. At a lip, finish the stride on the foot that still has support.
pub fn planted_step(x: f32, left: bool, floor: Rect, step: usize) -> usize {
    let (back, front) = if left {
        (floor.right() - x, x - floor.x)
    } else {
        (x - floor.x, floor.right() - x)
    };
    if front.max(back) < 11. {
        // A narrow post only fits the foot beneath the hip.
        1
    } else if front.min(back) >= 14. {
        step
    } else if front < back {
        3
    } else {
        0
    }
}

/// Cells in gallery/materials.jpg, in reading order.
#[derive(Clone, Copy)]
pub enum Tile {
    Oak,
    Moss = 3,   // Magnet now uses its own steel and girder strips.
    Canyon = 5, // Slot 4 is the retired cactus texture.
    Tissue,
    Brick,
    Timber,
}

/// A complete side profile, including its upper lip and lower shadow.
#[derive(Clone, Copy)]
pub enum Ledge {
    Clover,
    Basalt,
    Plank,
    Bank,
    Inlay,
    Conduit,
}

impl Ledge {
    // Crop at matching seams in the six painted strips of gallery/ledges.jpg.
    fn source(self) -> Rect {
        match self {
            Self::Clover => Rect::new(1., 5., 313.5, 99.),
            Self::Basalt => Rect::new(97., 107., 389.5, 100.),
            Self::Plank => Rect::new(54., 210., 280., 103.),
            Self::Bank => Rect::new(1., 315., 313.5, 102.),
            Self::Inlay => Rect::new(122.5, 420., 255., 102.),
            Self::Conduit => Rect::new(1., 524., 241., 101.),
        }
    }
}

/// Donde dibujan los minijuegos: el atlas de su juego y la fuente de la colección.
pub struct Lienzo {
    atlas: Texture2D,
    fuente: Font,
    display: Font,
    pub scenery: crate::ui::scenery::Scenery,
    terrain: Texture2D,
    materials: Texture2D,
    ledges: Texture2D,
}

impl Ficha {
    /// Bake the cream rim once on load. Sample within the cell so that a
    /// neighbouring pose cannot leave a mark on an animation or portrait.
    pub fn sprites(&self) -> Image {
        let mut sheet = Image::from_file_with_format(self.atlas, Some(ImageFormat::Png)).unwrap();
        if self.outlined.is_empty() {
            return sheet;
        }
        let stride = sheet.width as usize;
        let original = sheet.get_image_data().to_vec();
        let output = sheet.get_image_data_mut();
        for &slot in self.outlined {
            let start = (slot / 4 * stride + slot % 4) * 128;
            for y in 0..128usize {
                for x in 0..128usize {
                    let i = start + y * stride + x;
                    if original[i][3] >= 128 {
                        continue;
                    }
                    let edge = [
                        (3, 0),
                        (2, 2),
                        (0, 3),
                        (-2, 2),
                        (-3, 0),
                        (-2, -2),
                        (0, -3),
                        (2, -2),
                    ]
                    .iter()
                    .any(|&(dx, dy)| {
                        let u = x.wrapping_add_signed(dx);
                        let v = y.wrapping_add_signed(dy);
                        u < 128 && v < 128 && original[start + v * stride + u][3] > 180
                    });
                    if edge {
                        output[i] = [255, 245, 208, 244];
                    }
                }
            }
        }
        sheet
    }
}

// Compact, uppercase display lettering. Instructions keep the shared reading font.
fn display_font(slug: &str) -> Font {
    macro_rules! faces {
        ($($game:literal),*) => { match slug {
            $($game => include_bytes!(concat!("../assets/display/", $game, ".ttf")) as &[u8],)*
            _ => panic!("Missing display lettering for {slug}"),
        } }
    }
    let bytes = faces!(
        "da-car",
        "go-ball",
        "iman",
        "neuro-battle",
        "one-button-prototype",
        "proyecto-nutria",
        "que-no-caiga",
        "retro-penal",
        "super-happy-jump",
        "the-electric-eel-attack",
        "the-meaning-of-christmas"
    );
    let font = load_ttf_font_from_bytes(bytes).expect("embedded game display font");
    font.populate_font_cache(
        &"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!:+-./ "
            .chars()
            .collect::<Vec<_>>(),
        64,
    );
    font
}

impl Lienzo {
    /// Lado de una celda del atlas, en píxeles.
    const CELDA: f32 = 128.0;

    pub fn nuevo(
        game: &Ficha,
        fuente: Font,
        scenery: crate::ui::scenery::Scenery,
        terrain: Texture2D,
        materials: Texture2D,
        ledges: Texture2D,
    ) -> Self {
        let atlas = Texture2D::from_image(&game.sprites());
        atlas.set_filter(FilterMode::Linear);
        Self {
            atlas,
            fuente,
            display: display_font(game.slug),
            scenery,
            terrain,
            materials,
            ledges,
        }
    }

    /// Tile a material in world space, clipping at both the platform and viewport.
    pub fn surface(&self, r: Rect, row: u8) {
        self.surface_in(r, row, WIDE);
    }

    pub fn surface_in(&self, r: Rect, row: u8, view: Rect) {
        let strip = self.terrain.height() / 4.;
        let src = Rect::new(
            4.,
            row as f32 * strip + 4.,
            self.terrain.width() - 8.,
            strip - 8.,
        );
        Self::repeat(&self.terrain, src, vec2(480., 120.), r, view);
    }

    pub fn tile(&self, r: Rect, material: Tile) {
        self.tile_in(r, material, WIDE);
    }

    pub fn material(&self, material: Tile) -> (&Texture2D, Rect) {
        let i = material as usize;
        let cell = self.materials.size() / 3.;
        let src = Rect::new(
            (i % 3) as f32 * cell.x + 5.,
            (i / 3) as f32 * cell.y + 5.,
            cell.x - 10.,
            cell.y - 10.,
        );
        (&self.materials, src)
    }

    pub fn tile_in(&self, r: Rect, material: Tile, view: Rect) {
        let (texture, src) = self.material(material);
        let size = match material {
            Tile::Oak => vec2(150., 94.),
            Tile::Moss => vec2(86., 64.),
            Tile::Timber => vec2(62., 124.),
            Tile::Canyon => vec2(320., 185.),
            _ => vec2(164., 164.),
        };
        Self::repeat(texture, src, size, r, view);
    }

    /// Repeat a strip from the game's own sprite sheet.
    pub fn atlas_strip(&self, src: Rect, tile: Vec2, r: Rect) {
        Self::repeat(&self.atlas, src, tile, r, WIDE);
    }

    /// Fit the whole edge even on thin platforms. Keep both end fittings visible.
    pub fn ledge(&self, r: Rect, style: Ledge, view: Rect) {
        let Some(clip) = view.intersect(r) else {
            return;
        };
        if clip.w <= 0. || clip.h <= 0. {
            return;
        }
        let src = style.source();
        let width = match style {
            Ledge::Plank => 68.,
            Ledge::Conduit => 58.,
            Ledge::Basalt => 208.,
            _ => 96.,
        };
        let columns = (r.w / width).round().max(1.);
        let tile_w = r.w / columns;
        if matches!(style, Ledge::Basalt) {
            // Stagger the masonry by half a brick. Its origin stays in world space.
            let mut row = Rect::new(r.x, r.y, r.w, 46.);
            let offset = tile_w / 6.;
            while row.y < clip.bottom() {
                Self::repeat(&self.ledges, src, vec2(tile_w, row.h), row, clip);
                row.y += row.h;
                row.x = if row.x == r.x { r.x - offset } else { r.x };
                row.w = r.right() - row.x;
            }
        } else {
            Self::repeat(&self.ledges, src, vec2(tile_w, r.h), r, clip);
        }
    }

    /// The tower occupies the right side of the ledge sheet.
    pub fn tower(&self, r: Rect, opacity: f32) {
        draw_texture_ex(
            &self.ledges,
            r.x,
            r.y,
            Color {
                a: opacity,
                ..WHITE
            },
            DrawTextureParams {
                source: Some(Rect::new(628., 1., 312., 625.)),
                dest_size: Some(r.size()),
                ..Default::default()
            },
        );
    }

    /// Turn the metal strip upright so narrow walls still have two bolted ends.
    pub fn post(&self, r: Rect) {
        let count = (r.h / (r.w * 3.5)).round().max(1.) as usize;
        let span = r.h / count as f32;
        for i in 0..count {
            let center = vec2(r.center().x, r.y + (i as f32 + 0.5) * span);
            draw_texture_ex(
                &self.ledges,
                center.x - span * 0.5,
                center.y - r.w * 0.5,
                WHITE,
                DrawTextureParams {
                    source: Some(Ledge::Conduit.source()),
                    rotation: std::f32::consts::FRAC_PI_2,
                    dest_size: Some(vec2(span, r.w)),
                    ..Default::default()
                },
            );
        }
    }

    fn repeat(image: &Texture2D, src: Rect, tile: Vec2, r: Rect, view: Rect) {
        let scale = src.size() / tile;
        let start = r.point().max(view.point());
        let end = vec2(r.right().min(view.right()), r.bottom().min(view.bottom()));
        let mut y = start.y;
        while y < end.y {
            let dy = (y - r.y).rem_euclid(tile.y);
            let h = (tile.y - dy).max(0.01).min(end.y - y);
            let mut x = start.x;
            while x < end.x {
                let dx = (x - r.x).rem_euclid(tile.x);
                let w = (tile.x - dx).max(0.01).min(end.x - x);
                let source = Rect::new(
                    src.x + dx * scale.x,
                    src.y + dy * scale.y,
                    w * scale.x,
                    h * scale.y,
                );
                draw_texture_ex(
                    image,
                    x,
                    y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(w, h)),
                        source: Some(source),
                        ..Default::default()
                    },
                );
                x += w;
            }
            y += h;
        }
    }

    pub fn backdrop(&self, bounds: Rect) {
        self.scenery.sky.paint(bounds, WHITE);
    }

    pub fn level(&self, number: u32, lives: u32, icon: usize) {
        self.level_at(number, lives, icon, vec2(222., 30.));
    }

    pub fn level_at(&self, number: u32, lives: u32, icon: usize, center: Vec2) {
        crate::ui::badge_at(center, 196.);
        self.display(
            &format!("LV {number}"),
            center - vec2(52., 0.),
            19.,
            74.,
            WHITE,
        );
        for i in 0..lives {
            self.sprite(icon, center + vec2(2. + 32. * i as f32, 0.), 30.);
        }
    }

    pub fn fit(&self, text: &str, at: Vec2, size: u16, width: f32, color: Color) {
        let measured = measure_text(text, Some(&self.fuente), 28, size as f32 / 28.).width;
        self.texto(
            text,
            at,
            (size as f32 * (width / measured).min(1.)).floor(),
            color,
        );
    }

    /// La celda `i` del atlas en un cuadrado de `lado` píxeles centrado en `centro` (el sprite
    /// ocupa la celda sin deformarse, centrado).
    pub fn sprite(&self, i: usize, centro: Vec2, lado: f32) {
        self.sprite_ex(i, centro, lado, 0.0, false, WHITE);
    }

    /// Every game reserves cell 15 for its close-up museum sticker.
    pub fn icon(&self, center: Vec2, size: f32) {
        self.sprite(15, center, size);
    }

    /// Stretch a prop into its actual in-game bounds.
    pub fn prop(&self, i: usize, r: Rect) {
        self.draw_cell(i, r, 0., false, WHITE);
    }

    /// Como [`Lienzo::sprite`], girado `giro` radianes, en espejo horizontal y teñido de `color`.
    pub fn sprite_ex(
        &self,
        i: usize,
        centro: Vec2,
        lado: f32,
        giro: f32,
        espejo: bool,
        color: Color,
    ) {
        self.draw_cell(
            i,
            Rect::new(centro.x - lado * 0.5, centro.y - lado * 0.5, lado, lado),
            giro,
            espejo,
            color,
        );
    }

    fn draw_cell(&self, i: usize, r: Rect, giro: f32, espejo: bool, color: Color) {
        let c = Self::CELDA;
        draw_texture_ex(
            &self.atlas,
            r.x,
            r.y,
            color,
            DrawTextureParams {
                dest_size: Some(r.size()),
                // Avoid sampling a neighbouring pose along the edges of full-bleed props.
                source: Some(Rect::new(
                    (i % 4) as f32 * c + 0.5,
                    (i / 4) as f32 * c + 0.5,
                    c - 1.,
                    c - 1.,
                )),
                rotation: giro,
                flip_x: espejo,
                ..Default::default()
            },
        );
    }

    pub fn display(&self, text: &str, center: Vec2, size: f32, max_width: f32, color: Color) {
        let title = text.to_ascii_uppercase();
        let metrics = measure_text(&title, Some(&self.display), 64, 1.);
        let scale = (size / 64.).min(max_width / metrics.width.max(1.));
        draw_text_ex(
            &title,
            center.x - metrics.width * scale * 0.5,
            center.y + metrics.offset_y * scale * 0.5,
            TextParams {
                font: Some(&self.display),
                font_size: 64,
                font_scale: scale,
                color,
                ..Default::default()
            },
        );
    }

    pub fn title(&self, text: &str, center: Vec2, size: f32, width: f32, color: Color) {
        // Navy keyline and a low relief shadow stay readable over both sky and rock.
        let ink = Color {
            // Nine overlapping passes must fade together with the glyph.
            a: 1. - (1. - color.a).powf(1. / 9.),
            ..crate::ui::INK
        };
        let radius = (size * 0.062).clamp(1.5, 5.);
        for i in 0..8 {
            let unit = Vec2::from_angle(std::f32::consts::FRAC_PI_4 * i as f32);
            self.display(text, center + unit * radius, size, width, ink);
        }
        self.display(text, center + vec2(0., radius * 1.65), size, width, ink);
        self.display(text, center, size, width, color);
    }

    /// Texto centrado en `centro`.
    pub fn texto(&self, s: &str, centro: Vec2, tam: f32, color: Color) {
        let size = if tam > 32. { 52 } else { 28 };
        let scale = tam / size as f32;
        let m = measure_text(s, Some(&self.fuente), size, scale);
        draw_text_ex(
            s,
            centro.x - m.width / 2.0,
            centro.y + m.offset_y / 2.0,
            TextParams {
                font: Some(&self.fuente),
                font_size: size,
                font_scale: scale,
                color,
                ..Default::default()
            },
        );
    }
}
