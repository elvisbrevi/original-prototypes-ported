// Que No Caiga (2015): dominadas con tema del Mundial. Cada toque es una patada, que solo alcanza
// a la pelota si está a la altura de los pies; si llega al pasto se acaba. Contaba los segundos,
// sumaba una pelota a los 9 y otra a los 40, y desde los 50 caían bombas: pateadas brillan y
// explotan en el aire, pero si llegan a los pies queman al jugador. Ahora el jugador también se
// mueve a los lados, las patadas desvían la pelota y lo nuevo cae cada vez más lejos de él: llega
// una cuarta pelota, la gravedad sube con el tiempo y las bombas (desde los 20 s) son cada vez
// más seguidas. Sigue contando segundos.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "que-no-caiga",
    titulo: "Que No Caiga",
    anio: 2015,
    ayuda: "toca, Espacio o B: patear (la pelota a los pies) · ← →: moverse",
    color: Color::new(0.82, 0.2, 0.2, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[Boton {
            letra: "B",
            etiqueta: "PATEAR",
        }],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/que-no-caiga.png"),
    nuevo: || Box::new(QueNoCaiga::nuevo()),
};

// Celdas del atlas (arte/que-no-caiga.json).
const PARADO: usize = 0;
const MIRA: usize = 1;
const PATEA: usize = 2;
const QUEMADO: usize = 3;
const PELOTA: usize = 4;
const BOMBA: usize = 5;
const BRILLA: usize = 6;
const EXPLOSION: usize = 7;
const HUMO: usize = 8;

/// La línea de los pies: lo que la toca, cayó.
const SUELO: f32 = 480.0;
const HORIZONTE: f32 = 150.0;
/// Radio de las pelotas y las bombas.
const R: f32 = 22.0;
const VELOCIDAD: f32 = 460.0;
/// La patada alcanza lo que pase por los pies mientras dura (la animación "patear" del
/// original) y no deja moverse; después hay que recoger la pierna antes de patear otra vez.
const PATADA: f32 = 0.15;
const RECOGER: f32 = 0.05;
const ALCANCE: f32 = 58.0;
const ALTURA_PATADA: f32 = 70.0;
/// Hasta dónde quema una bomba que explota en el pasto.
const ONDA: f32 = 120.0;
/// Segundos en que llegan la segunda, la tercera y la cuarta pelota.
const MAS_PELOTAS: [f32; 3] = [9.0, 40.0, 90.0];
/// Segundos que se avisa arriba dónde va a caer algo nuevo.
const AVISO: f32 = 1.0;

/// Una pelota o una bomba.
struct Cosa {
    p: Vec2,
    v: Vec2,
    bomba: bool,
    /// Bomba pateada: explota en el aire en cuanto empieza a caer.
    brilla: bool,
    aviso: f32,
}

pub struct QueNoCaiga {
    x: f32,
    /// Segundos que le quedan a la patada (negativo: desde que terminó).
    patada: f32,
    cosas: Vec<Cosa>,
    pelotas: usize,
    proxima_bomba: f32,
    tiempo: f32,
    /// Segundos desde que perdió, y si fue quemado por una bomba.
    muerto: Option<f32>,
    quemado: bool,
    /// Centro, segundos y tamaño de cada explosión.
    explosiones: Vec<(Vec2, f32, f32)>,
}

impl QueNoCaiga {
    fn nuevo() -> Self {
        Self {
            x: ANCHO / 2.0,
            patada: -1.0,
            // Como el primer toque del original: la pelota sale hacia arriba desde los pies.
            cosas: vec![Cosa {
                p: vec2(ANCHO / 2.0, SUELO - 90.0),
                v: vec2(0.0, -640.0),
                bomba: false,
                brilla: false,
                aviso: 0.0,
            }],
            pelotas: 1,
            proxima_bomba: 20.0,
            tiempo: 0.0,
            muerto: None,
            quemado: false,
            explosiones: Vec::new(),
        }
    }

    fn gravedad(&self) -> f32 {
        (700.0 + 8.0 * self.tiempo).min(1500.0)
    }

    fn soltar(&mut self, bomba: bool) {
        // Cae cerca del jugador, y cada vez más lejos.
        let lejos = rand::gen_range(0.0, (40.0 + 2.0 * self.tiempo).min(300.0));
        let lado = if rand::gen_range(0, 2) == 0 {
            -1.0
        } else {
            1.0
        };
        let x = (self.x + lado * lejos).clamp(80.0, ANCHO - 80.0);
        self.cosas.push(Cosa {
            p: vec2(x, -R),
            v: Vec2::ZERO,
            bomba,
            brilla: false,
            aviso: AVISO,
        });
    }
}

impl Minijuego for QueNoCaiga {
    fn paso(&mut self, e: &Entrada) {
        self.explosiones.retain_mut(|(_, t, _)| {
            *t += DT;
            *t < 0.6
        });
        let g = self.gravedad();
        if let Some(t) = &mut self.muerto {
            *t += DT;
            // Lo que queda en el aire cae y bota en el pasto.
            for c in self.cosas.iter_mut().filter(|c| c.aviso <= 0.0) {
                c.v.y += g * DT;
                c.p += c.v * DT;
                if c.p.y + R > SUELO {
                    c.p.y = SUELO - R;
                    c.v = vec2(c.v.x * 0.7, -c.v.y.abs() * 0.45);
                }
            }
            return;
        }

        self.tiempo += DT;
        if self.patada <= 0.0 {
            let dir = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
            self.x = (self.x + dir * VELOCIDAD * DT).clamp(40.0, ANCHO - 40.0);
        }
        self.patada -= DT;
        if e.accion() && self.patada <= -RECOGER {
            self.patada = PATADA;
        }

        if self.pelotas < 1 + MAS_PELOTAS.iter().filter(|&&s| self.tiempo >= s).count() {
            self.pelotas += 1;
            self.soltar(false);
        }
        if self.tiempo >= self.proxima_bomba {
            self.soltar(true);
            self.proxima_bomba += (7.0 - self.tiempo / 25.0).max(2.5);
        }

        let (x, patea) = (self.x, self.patada > 0.0);
        let desvio = (20.0 + self.tiempo / 2.0).min(80.0);
        // Cuándo llega cada cosa al pasto, para no mandar dos a caer a la vez.
        let llegadas: Vec<f32> = self
            .cosas
            .iter()
            .map(|c| {
                c.aviso.max(0.0)
                    + (-c.v.y + (c.v.y * c.v.y + 2.0 * g * (SUELO - R - c.p.y).max(0.0)).sqrt()) / g
            })
            .collect();
        let mut estallidos = Vec::new();
        let mut cayo = false;
        self.cosas.retain_mut(|c| {
            if c.aviso > 0.0 {
                c.aviso -= DT;
                return true;
            }
            c.v.y += g * DT;
            c.p += c.v * DT;
            if c.p.x < R || c.p.x > ANCHO - R {
                c.v.x = -c.v.x;
                c.p.x = c.p.x.clamp(R, ANCHO - R);
            }
            let a_los_pies = (c.p.x - x).abs() < ALCANCE && c.p.y > SUELO - ALTURA_PATADA;
            if patea && a_los_pies && c.v.y > 0.0 {
                // Sube a una de cuatro alturas al azar, la que caiga más lejos en el tiempo de
                // las demás (una ayuda que no se ve), y se desvía a un lado, cada vez más.
                let vuelo = |h: f32| 2.0 * (2.0 * h / g).sqrt();
                let separada = |h: f32| {
                    llegadas
                        .iter()
                        .map(|t| (vuelo(h) - t).abs())
                        .fold(f32::MAX, f32::min)
                };
                let h = (0..4)
                    .map(|_| rand::gen_range(190.0, 300.0))
                    .max_by(|a: &f32, b: &f32| separada(*a).total_cmp(&separada(*b)))
                    .unwrap_or(240.0);
                c.v.y = -(2.0 * g * h).sqrt();
                c.v.x = rand::gen_range(-desvio, desvio);
                c.brilla |= c.bomba;
            }
            if c.brilla && c.v.y > 0.0 {
                estallidos.push((c.p, false));
                return false;
            }
            if c.p.y + R >= SUELO && c.v.y > 0.0 {
                c.p.y = SUELO - R;
                if c.bomba {
                    estallidos.push((c.p, true));
                    return false;
                }
                cayo = true;
            }
            true
        });
        for (p, en_el_pasto) in estallidos {
            self.explosiones
                .push((p, 0.0, if en_el_pasto { 260.0 } else { 150.0 }));
            if en_el_pasto && (p.x - self.x).abs() < ONDA {
                self.quemado = true;
                self.muerto = Some(0.0);
            }
        }
        if cayo {
            self.muerto = Some(0.0);
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x3cc3f0));
        // El árbol y el arbusto del fondo original, con figuras planas.
        let tronco = Color::from_hex(0x8a2b1c);
        draw_line(110.0, HORIZONTE, 104.0, 30.0, 10.0, tronco);
        draw_line(107.0, 95.0, 150.0, 55.0, 6.0, tronco);
        draw_line(105.0, 70.0, 70.0, 40.0, 6.0, tronco);
        for (cx, cy, r) in [
            (70.0, 38.0, 24.0),
            (112.0, 18.0, 22.0),
            (152.0, 52.0, 26.0),
            (100.0, 62.0, 18.0),
        ] {
            draw_circle(cx, cy, r, Color::from_hex(0x5aa61b));
            draw_circle(cx - 4.0, cy - 4.0, r - 6.0, Color::from_hex(0x9be22d));
        }
        draw_circle(830.0, HORIZONTE, 30.0, Color::from_hex(0x3f8f1a));
        draw_circle(862.0, HORIZONTE - 6.0, 24.0, Color::from_hex(0x5aa61b));
        // La cancha: franjas de pasto y líneas blancas.
        for k in 0..8 {
            let verde = if k % 2 == 0 { 0x6fb246 } else { 0x62a33c };
            draw_rectangle(
                0.0,
                HORIZONTE + k as f32 * 50.0,
                ANCHO,
                50.0,
                Color::from_hex(verde),
            );
        }
        let linea = Color::new(1.0, 1.0, 1.0, 0.6);
        draw_rectangle(0.0, HORIZONTE, ANCHO, 4.0, linea);
        draw_rectangle(0.0, 260.0, ANCHO, 4.0, linea);
        draw_rectangle(0.0, SUELO + 26.0, ANCHO, 6.0, linea);

        // Sombras: dicen dónde va a caer cada cosa.
        let sombra = Color::new(0.0, 0.0, 0.0, 0.22);
        draw_ellipse(self.x, SUELO, 30.0, 7.0, 0.0, sombra);
        for c in &self.cosas {
            let alto = ((SUELO - c.p.y) / 500.0).clamp(0.0, 1.0);
            draw_ellipse(c.p.x, SUELO, R * (1.3 - 0.7 * alto), 5.0, 0.0, sombra);
        }

        let mira_arriba = self
            .cosas
            .iter()
            .filter(|c| c.aviso <= 0.0)
            .min_by(|a, b| (a.p.x - self.x).abs().total_cmp(&(b.p.x - self.x).abs()))
            .is_some_and(|c| c.v.y < 0.0);
        let cuadro = match self.muerto {
            Some(_) if self.quemado => QUEMADO,
            Some(_) => PARADO,
            None if self.patada > 0.0 => PATEA,
            None if mira_arriba => MIRA,
            None => PARADO,
        };
        l.sprite(cuadro, vec2(self.x, SUELO - 56.0), 140.0);

        for c in &self.cosas {
            if c.aviso > 0.0 {
                // El aviso parpadea arriba: blanco para pelotas, rojo para bombas.
                if (c.aviso * 8.0) as i32 % 2 == 0 {
                    let color = if c.bomba {
                        Color::from_hex(0xe53935)
                    } else {
                        WHITE
                    };
                    draw_triangle(
                        vec2(c.p.x - 14.0, 6.0),
                        vec2(c.p.x + 14.0, 6.0),
                        vec2(c.p.x, 30.0),
                        color,
                    );
                }
            } else if c.bomba {
                let brilla = c.brilla && (self.tiempo * 10.0) as i32 % 2 == 0;
                l.sprite(if brilla { BRILLA } else { BOMBA }, c.p, 64.0);
            } else {
                l.sprite_ex(PELOTA, c.p, 56.0, c.p.x / R, false, WHITE);
            }
        }
        for (p, t, lado) in &self.explosiones {
            let (cuadro, alfa) = if *t < 0.3 {
                (EXPLOSION, 1.0)
            } else {
                (HUMO, 1.0 - (t - 0.3) / 0.3)
            };
            l.sprite_ex(
                cuadro,
                *p,
                lado * (0.7 + t),
                0.0,
                false,
                Color::new(1.0, 1.0, 1.0, alfa),
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.tiempo as u32
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}
