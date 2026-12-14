// Lo que comparten los minijuegos: la pantalla virtual, la entrada de cada paso, el lienzo con el
// atlas de sprites, la ficha con la que cada juego se presenta en el menú y los efectos de sonido
// que piden.

use std::cell::RefCell;

use macroquad::prelude::*;
use museo::ConfigTactil;

pub const ANCHO: f32 = 960.0;
pub const ALTO: f32 = 540.0;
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
    /// Los controles, en una línea.
    pub ayuda: &'static str,
    /// Color de fondo de su tarjeta en el menú.
    pub color: Color,
    /// Controles en pantalla; `start` vuelve al menú, así que conviene `Some("MENÚ")`.
    pub tactil: ConfigTactil,
    /// Los 4x4 sprites que genera tools/arte.py (games/coleccion/assets/<slug>.png).
    pub atlas: &'static [u8],
    pub nuevo: fn() -> Box<dyn Minijuego>,
}

/// Donde dibujan los minijuegos: el atlas de su juego y la fuente de la colección.
pub struct Lienzo {
    atlas: Texture2D,
    fuente: Font,
}

impl Lienzo {
    /// Lado de una celda del atlas, en píxeles.
    const CELDA: f32 = 128.0;

    pub fn nuevo(atlas: &[u8], fuente: Font) -> Self {
        let atlas = Texture2D::from_file_with_format(atlas, Some(ImageFormat::Png));
        atlas.set_filter(FilterMode::Linear);
        Self { atlas, fuente }
    }

    /// La celda `i` del atlas en un cuadrado de `lado` píxeles centrado en `centro` (el sprite
    /// ocupa la celda sin deformarse, centrado).
    pub fn sprite(&self, i: usize, centro: Vec2, lado: f32) {
        self.sprite_ex(i, centro, lado, 0.0, false, WHITE);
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
        let c = Self::CELDA;
        draw_texture_ex(
            &self.atlas,
            centro.x - lado / 2.0,
            centro.y - lado / 2.0,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(lado, lado)),
                source: Some(Rect::new((i % 4) as f32 * c, (i / 4) as f32 * c, c, c)),
                rotation: giro,
                flip_x: espejo,
                ..Default::default()
            },
        );
    }

    /// Texto centrado en `centro`.
    pub fn texto(&self, s: &str, centro: Vec2, tam: f32, color: Color) {
        let tam = tam as u16;
        let m = measure_text(s, Some(&self.fuente), tam, 1.0);
        draw_text_ex(
            s,
            centro.x - m.width / 2.0,
            centro.y + m.offset_y / 2.0,
            TextParams {
                font: Some(&self.fuente),
                font_size: tam,
                color,
                ..Default::default()
            },
        );
    }
}
