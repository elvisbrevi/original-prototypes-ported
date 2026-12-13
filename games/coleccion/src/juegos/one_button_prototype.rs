// One Button Prototype (2015): el robot corre solo, se da vuelta al chocar con una pared y el único
// control es saltar. Los pinchos matan, los dragones caminan de pared a pared y solo se vencen
// cayéndoles encima, y la estrella cerraba cada nivel. Sin fin: una sola sala de paredes, donde
// cada estrella da un punto y aparece en otro sitio, cada una suma o mueve pinchos (en el suelo y
// en las plataformas), cada tres llega un dragón más (aplastarlo también es un punto) y el robot
// corre cada vez más rápido.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "one-button-prototype",
    titulo: "One Button Prototype",
    anio: 2015,
    ayuda: "toca o Espacio: saltar (el robot corre solo y se da vuelta en las paredes)",
    color: Color::new(0.45, 0.33, 0.5, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/one-button-prototype.png"),
    nuevo: || Box::new(OneButton::nuevo()),
};

// Celdas del atlas (arte/one-button-prototype.json).
const CORRE_A: usize = 0;
const CORRE_B: usize = 1;
const SALTA: usize = 2;
const CAE: usize = 3;
const DRAGON_A: usize = 4;
const DRAGON_B: usize = 5;
const ESTRELLA: usize = 6;
const PINCHOS: usize = 7;
const HIERBA: usize = 8;
const FLOR: usize = 9;
const HOJAS: usize = 10;

const SUELO: f32 = 480.0;
/// Caras interiores de las paredes de la sala.
const IZQ: f32 = 40.0;
const DER: f32 = ANCHO - 40.0;
/// Plataformas de un solo sentido: se atraviesan saltando y se pisan desde arriba.
const PLATAFORMAS: [Rect; 3] = [
    Rect::new(150.0, 350.0, 220.0, 22.0),
    Rect::new(590.0, 350.0, 220.0, 22.0),
    Rect::new(370.0, 225.0, 220.0, 22.0),
];
/// Medio ancho y medio alto de la caja del robot.
const CAJA: Vec2 = vec2(16.0, 30.0);
const GRAVEDAD: f32 = 2200.0;
const SALTO: f32 = 820.0;
/// Un toque poco antes de aterrizar también salta.
const MEMORIA_SALTO: f32 = 0.12;
/// Los pinchos tardan esto en salir del suelo; mientras, no hacen daño.
const AVISO: f32 = 1.0;

struct Pincho {
    x: f32,
    /// Altura de la superficie donde está clavado.
    base: f32,
    t: f32,
}

struct Dragon {
    x: f32,
    dir: f32,
    velocidad: f32,
    /// Segundos desde que lo aplastaron.
    aplastado: Option<f32>,
}

pub struct OneButton {
    x: f32,
    y: f32,
    vy: f32,
    dir: f32,
    en_suelo: bool,
    salto_pendiente: f32,
    velocidad: f32,
    estrella: Vec2,
    pinchos: Vec<Pincho>,
    dragones: Vec<Dragon>,
    proximo_dragon: f32,
    /// Dónde y hace cuánto se tomó la última estrella.
    destello: (Vec2, f32),
    puntos: u32,
    estrellas: u32,
    tiempo: f32,
    /// Segundos desde que murió.
    muerto: Option<f32>,
}

/// Una superficie al azar (suelo o plataforma) como (izquierda, derecha, altura); el suelo sale
/// el doble de veces.
fn superficie() -> (f32, f32, f32) {
    match rand::gen_range(0, 5) {
        i @ 0..=2 => {
            let p = PLATAFORMAS[i];
            (p.x, p.right(), p.y)
        }
        _ => (IZQ, DER, SUELO),
    }
}

impl OneButton {
    fn nuevo() -> Self {
        let mut juego = Self {
            x: ANCHO / 2.0,
            y: SUELO - CAJA.y,
            vy: 0.0,
            dir: 1.0,
            en_suelo: true,
            salto_pendiente: 0.0,
            velocidad: 250.0,
            estrella: Vec2::ZERO,
            pinchos: Vec::new(),
            dragones: Vec::new(),
            proximo_dragon: 3.0,
            destello: (Vec2::ZERO, 9.0),
            puntos: 0,
            estrellas: 0,
            tiempo: 0.0,
            muerto: None,
        };
        juego.poner_pincho();
        juego.mover_estrella();
        juego
    }

    /// La estrella va a otra superficie, a una altura que a veces pide saltar, lejos de los pinchos
    /// y del robot (si no encuentra sitio, al rincón más lejano del suelo).
    fn mover_estrella(&mut self) {
        let x = if self.x > ANCHO / 2.0 {
            IZQ + 40.0
        } else {
            DER - 40.0
        };
        self.estrella = vec2(x, SUELO - CAJA.y);
        for _ in 0..20 {
            let (a, b, base) = superficie();
            let p = vec2(
                rand::gen_range(a + 30.0, b - 30.0),
                base - CAJA.y - rand::gen_range(0.0, 110.0),
            );
            let libre = self
                .pinchos
                .iter()
                .all(|k| k.base != base || (k.x - p.x).abs() > 80.0);
            if libre && p.distance(vec2(self.x, self.y)) > 200.0 {
                self.estrella = p;
                return;
            }
        }
    }

    /// Un pincho nuevo lejos del robot. En una misma superficie quedan a más de un salto largo
    /// (320 px a toda velocidad) para que siempre se pueda caer entre dos.
    fn poner_pincho(&mut self) {
        for _ in 0..30 {
            let (a, b, base) = superficie();
            let x = rand::gen_range(a + 50.0, b - 50.0);
            let cerca_robot = vec2(x, base).distance(vec2(self.x, self.y + CAJA.y)) < 200.0;
            let cerca_estrella =
                (self.estrella.y - base).abs() < 150.0 && (self.estrella.x - x).abs() < 80.0;
            let apretado = self
                .pinchos
                .iter()
                .any(|k| k.base == base && (k.x - x).abs() < 420.0);
            if !cerca_robot && !cerca_estrella && !apretado {
                self.pinchos.push(Pincho { x, base, t: 0.0 });
                return;
            }
        }
    }

    fn caja_pincho(p: &Pincho) -> Rect {
        Rect::new(p.x - 16.0, p.base - 36.0, 32.0, 36.0)
    }

    fn caja_dragon(d: &Dragon) -> Rect {
        Rect::new(d.x - 30.0, SUELO - 40.0, 60.0, 40.0)
    }
}

impl Minijuego for OneButton {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        self.destello.1 += DT;
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.vy += GRAVEDAD * DT;
            self.y += self.vy * DT;
            return;
        }

        self.salto_pendiente = if e.accion() {
            MEMORIA_SALTO
        } else {
            (self.salto_pendiente - DT).max(0.0)
        };
        if self.salto_pendiente > 0.0 && self.en_suelo {
            self.vy = -SALTO;
            self.en_suelo = false;
            self.salto_pendiente = 0.0;
        }

        // Corre solo y se da vuelta al tocar una pared.
        self.x += self.dir * self.velocidad * DT;
        if self.x - CAJA.x < IZQ {
            self.x = IZQ + CAJA.x;
            self.dir = 1.0;
        } else if self.x + CAJA.x > DER {
            self.x = DER - CAJA.x;
            self.dir = -1.0;
        }

        let pies_antes = self.y + CAJA.y;
        self.vy += GRAVEDAD * DT;
        self.y += self.vy * DT;
        self.en_suelo = false;
        if self.vy >= 0.0 {
            let pies = self.y + CAJA.y;
            let pisa = PLATAFORMAS
                .iter()
                .find(|p| (p.x..p.right()).contains(&self.x) && pies_antes <= p.y && pies >= p.y)
                .map_or(SUELO, |p| p.y);
            if pies >= pisa {
                self.y = pisa - CAJA.y;
                self.vy = 0.0;
                self.en_suelo = true;
            }
        }

        if vec2(self.x, self.y).distance(self.estrella) < 40.0 {
            self.destello = (self.estrella, 0.0);
            self.puntos += 1;
            self.estrellas += 1;
            self.velocidad = (self.velocidad + 8.0).min(430.0);
            // Hasta cinco pinchos (lo que cabe); después, cada estrella cambia uno de sitio.
            if self.pinchos.len() >= (1 + self.estrellas as usize / 2).min(5) {
                self.pinchos.remove(0);
            }
            self.poner_pincho();
            self.mover_estrella();
        }

        // Un dragón desde el principio y uno más cada tres estrellas (hasta cuatro), entrando por la
        // pared más lejana.
        self.proximo_dragon -= DT;
        let vivos = self
            .dragones
            .iter()
            .filter(|d| d.aplastado.is_none())
            .count();
        if vivos < (1 + self.estrellas as usize / 3).min(4) && self.proximo_dragon <= 0.0 {
            let dir = if self.x > ANCHO / 2.0 { 1.0 } else { -1.0 };
            let x = if dir > 0.0 { IZQ + 30.0 } else { DER - 30.0 };
            let velocidad = 90.0 + rand::gen_range(0.0, 40.0) + 3.0 * self.estrellas as f32;
            self.dragones.push(Dragon {
                x,
                dir,
                velocidad: velocidad.min(260.0),
                aplastado: None,
            });
            self.proximo_dragon = 3.0;
        }
        self.dragones
            .retain(|d| d.aplastado.is_none_or(|t| t < 0.6));

        let robot = Rect::new(self.x - CAJA.x, self.y - CAJA.y, CAJA.x * 2.0, CAJA.y * 2.0);
        let mut choca = false;
        for d in &mut self.dragones {
            if let Some(t) = &mut d.aplastado {
                *t += DT;
                continue;
            }
            d.x += d.dir * d.velocidad * DT;
            if d.x - 30.0 < IZQ || d.x + 30.0 > DER {
                d.dir = -d.dir;
                d.x = d.x.clamp(IZQ + 30.0, DER - 30.0);
            }
            let caja = Self::caja_dragon(d);
            if caja.overlaps(&robot) {
                // Cayendo y con los pies aún sobre el lomo: lo aplasta y rebota.
                if self.vy > 0.0 && pies_antes <= caja.y + 12.0 {
                    d.aplastado = Some(0.0);
                    self.vy = -SALTO * 0.7;
                    self.puntos += 1;
                } else {
                    choca = true;
                }
            }
        }
        for p in &mut self.pinchos {
            p.t += DT;
            choca |= p.t >= AVISO && Self::caja_pincho(p).overlaps(&robot);
        }
        if choca {
            self.muerto = Some(0.0);
            self.vy = -600.0;
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        // El cielo pasa del atardecer morado del nivel 1 a la noche verde azulada del nivel 3.
        let k = (self.estrellas as f32 / 30.0).min(1.0);
        let cielo = Color::from_vec(
            Color::from_hex(0x8a6f8e)
                .to_vec()
                .lerp(Color::from_hex(0x2f6f7a).to_vec(), k),
        );
        clear_background(cielo);
        draw_circle(760.0, 120.0, 50.0, Color::new(1.0, 0.92, 0.7, 0.35));
        l.sprite(HOJAS, vec2(IZQ + 50.0, 40.0), 120.0);
        l.sprite_ex(HOJAS, vec2(DER - 50.0, 40.0), 120.0, 0.0, true, WHITE);

        let tierra = Color::from_hex(0x6b4426);
        let borde = Color::from_hex(0x3b2414);
        for p in &PLATAFORMAS {
            draw_rectangle(p.x, p.y, p.w, p.h, tierra);
            draw_circle(p.x, p.y + p.h / 2.0, p.h / 2.0, tierra);
            draw_circle(p.right(), p.y + p.h / 2.0, p.h / 2.0, tierra);
            draw_rectangle(p.x, p.y, p.w, 5.0, borde);
        }
        draw_rectangle(0.0, SUELO, ANCHO, ALTO - SUELO, tierra);
        draw_rectangle(0.0, SUELO, ANCHO, 8.0, borde);
        draw_rectangle(0.0, 0.0, IZQ, ALTO, borde);
        draw_rectangle(DER, 0.0, ANCHO - DER, ALTO, borde);
        draw_rectangle(IZQ - 6.0, 0.0, 6.0, ALTO, tierra);
        draw_rectangle(DER, 0.0, 6.0, ALTO, tierra);
        for (i, x) in [90.0, 300.0, 520.0, 700.0, 880.0].into_iter().enumerate() {
            l.sprite_ex(HIERBA, vec2(x, SUELO + 22.0), 44.0, 0.0, i % 2 == 0, WHITE);
        }
        l.sprite(FLOR, vec2(IZQ + 22.0, SUELO - 30.0), 64.0);
        l.sprite_ex(FLOR, vec2(DER - 22.0, SUELO - 30.0), 64.0, 0.0, true, WHITE);
        for p in &self.pinchos {
            // Mientras son inofensivos parpadean, transparentes.
            let aviso = p.t < AVISO && (p.t * 10.0) as i32 % 2 == 0;
            let color = if p.t < AVISO {
                Color::new(1.0, 0.6, 0.6, if aviso { 0.25 } else { 0.6 })
            } else {
                WHITE
            };
            l.sprite_ex(PINCHOS, vec2(p.x, p.base - 26.0), 52.0, 0.0, false, color);
        }

        for d in &self.dragones {
            let centro = vec2(d.x, SUELO - 22.0);
            match d.aplastado {
                Some(t) => l.sprite_ex(
                    DRAGON_A,
                    centro + vec2(0.0, t * 40.0),
                    72.0,
                    std::f32::consts::PI,
                    d.dir > 0.0,
                    Color::new(1.0, 1.0, 1.0, 1.0 - t / 0.6),
                ),
                None => {
                    let paso = if (self.tiempo * 7.0) as i32 % 2 == 0 {
                        DRAGON_A
                    } else {
                        DRAGON_B
                    };
                    l.sprite_ex(paso, centro, 72.0, 0.0, d.dir < 0.0, WHITE);
                }
            }
        }

        let brillo = (self.tiempo * 3.0).sin();
        l.sprite_ex(
            ESTRELLA,
            self.estrella + vec2(0.0, brillo * 4.0),
            48.0,
            brillo * 0.2,
            false,
            WHITE,
        );
        let (donde, t) = self.destello;
        if t < 0.4 {
            draw_circle_lines(
                donde.x,
                donde.y,
                20.0 + t * 120.0,
                4.0,
                Color::new(1.0, 0.9, 0.3, 1.0 - t / 0.4),
            );
        }

        let centro = vec2(self.x, self.y - 12.0);
        let espejo = self.dir < 0.0;
        match self.muerto {
            Some(t) => l.sprite_ex(CAE, centro, 84.0, t * 8.0, espejo, WHITE),
            None if !self.en_suelo => l.sprite_ex(SALTA, centro, 84.0, 0.0, espejo, WHITE),
            None => {
                let paso = if (self.tiempo * 9.0) as i32 % 2 == 0 {
                    CORRE_A
                } else {
                    CORRE_B
                };
                l.sprite_ex(paso, centro, 84.0, 0.0, espejo, WHITE);
            }
        }
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}
