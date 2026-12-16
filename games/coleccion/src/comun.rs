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
    pub nuevo: fn() -> Box<dyn Minijuego>,
}

/// Cells in gallery/materials.jpg, in reading order.
#[derive(Clone, Copy)]
pub enum Tile {
    Oak,
    Steel,
    Girder,
    Moss,
    Cactus,
    Canyon,
    Tissue,
    Brick,
    Timber,
}

/// Donde dibujan los minijuegos: el atlas de su juego y la fuente de la colección.
pub struct Lienzo {
    atlas: Texture2D,
    fuente: Font,
    background: crate::ui::Panel,
    factory: crate::ui::Panel,
    terrain: Texture2D,
    materials: Texture2D,
}

impl Lienzo {
    /// Lado de una celda del atlas, en píxeles.
    const CELDA: f32 = 128.0;

    pub fn nuevo(
        atlas: &[u8],
        fuente: Font,
        background: crate::ui::Panel,
        factory: crate::ui::Panel,
        terrain: Texture2D,
        materials: Texture2D,
    ) -> Self {
        let atlas = Texture2D::from_file_with_format(atlas, Some(ImageFormat::Png));
        atlas.set_filter(FilterMode::Linear);
        Self {
            atlas,
            fuente,
            background,
            factory,
            terrain,
            materials,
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

    pub fn tile_in(&self, r: Rect, material: Tile, view: Rect) {
        let i = material as usize;
        let cell = self.materials.size() / 3.;
        let src = Rect::new(
            (i % 3) as f32 * cell.x + 5.,
            (i / 3) as f32 * cell.y + 5.,
            cell.x - 10.,
            cell.y - 10.,
        );
        let size = match material {
            Tile::Cactus => vec2(r.w, 105.),
            Tile::Oak | Tile::Girder => vec2(150., 94.),
            Tile::Moss => vec2(86., 64.),
            Tile::Timber => vec2(62., 124.),
            Tile::Canyon => vec2(320., 185.),
            _ => vec2(164., 164.),
        };
        Self::repeat(&self.materials, src, size, r, view);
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

    pub fn landscape(&self, camera: f32) {
        self.background.pan(camera);
    }

    pub fn factory(&self, camera: f32) {
        self.factory.pan(camera);
    }

    pub fn level(&self, number: u32, lives: u32, icon: usize) {
        self.level_at(number, lives, icon, vec2(222., 30.));
    }

    pub fn level_at(&self, number: u32, lives: u32, icon: usize, center: Vec2) {
        crate::ui::badge_at(center, 196.);
        self.texto(&format!("LV {number}"), center - vec2(52., 0.), 21., WHITE);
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
                source: Some(Rect::new((i % 4) as f32 * c, (i / 4) as f32 * c, c, c)),
                rotation: giro,
                flip_x: espejo,
                ..Default::default()
            },
        );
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
