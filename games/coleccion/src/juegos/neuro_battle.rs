// Neuro Battle (2015, GameJam Santo Tomás Concepción): una neurona verde nada en un tejido rojo y
// se une a las neuronas que toca con sus patas, que giran con ella; los virus que entran por los
// bordes la persiguen y si la tocan termina la partida, pero si chocan con una neurona unida mueren
// los dos, y las neuronas de ataque disparan. Ya era de aguantar: ahora los virus llegan cada vez
// más seguido y más rápido, siguen apareciendo neuronas sueltas (la roja aguanta dos golpes y la
// amarilla tres) y se suma un punto por segundo y cinco por virus muerto.

use std::f32::consts::{FRAC_PI_2, TAU};

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "neuro-battle",
    titulo: "Neuro Battle",
    anio: 2015,
    ayuda: "flechas: nadar · B: girar · A: disparar · toca otras neuronas para unirlas",
    color: Color::new(0.72, 0.27, 0.15, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "GIRAR",
            },
            Boton {
                letra: "A",
                etiqueta: "DISPARAR",
            },
        ],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/neuro-battle.png"),
    nuevo: || Box::new(NeuroBattle::nuevo()),
};

// Celdas del atlas (arte/neuro-battle.json).
const NUCLEO: usize = 0;
const BASICA: usize = 1;
const LARGA: usize = 2;
const DEFENSA: usize = 3;
const ATAQUE: usize = 4;
const VIRUS: [usize; 2] = [5, 6];
const BALA: usize = 7;

/// Grosor de las paredes del vaso que rodea la pantalla.
const BORDE: f32 = 26.0;
const RADIO_NUCLEO: f32 = 22.0;
const RADIO: f32 = 20.0;
const RADIO_VIRUS: f32 = 18.0;
/// Largo de las patas: hasta dónde alcanza para unirse.
const PATA: f32 = 10.0;
const NADO: f32 = 260.0;
const GIRO: f32 = 2.6;
const VEL_BALA: f32 = 560.0;
const RECARGA: f32 = 0.35;

struct Neurona {
    /// Celda del atlas: BASICA, LARGA, DEFENSA o ATAQUE.
    celda: usize,
    /// Suelta: dónde está. Unida: dónde está respecto del núcleo sin girar.
    p: Vec2,
    v: Vec2,
    vida: u8,
    recarga: f32,
}

struct Virus {
    p: Vec2,
    vida: u8,
    fase: f32,
}

pub struct NeuroBattle {
    p: Vec2,
    v: Vec2,
    giro: f32,
    unidas: Vec<Neurona>,
    sueltas: Vec<Neurona>,
    virus: Vec<Virus>,
    /// Posición y velocidad.
    balas: Vec<(Vec2, Vec2)>,
    /// Dónde, hace cuánto y de qué color.
    estallidos: Vec<(Vec2, f32, Color)>,
    tiempo: f32,
    proximo_virus: f32,
    proxima_neurona: f32,
    muertos: u32,
    /// Segundos desde que un virus tocó el núcleo.
    muerto: Option<f32>,
}

fn neurona(celda: usize, p: Vec2) -> Neurona {
    let vida = match celda {
        LARGA => 2,
        DEFENSA => 3,
        _ => 1,
    };
    Neurona {
        celda,
        p,
        v: Vec2::from_angle(rand::gen_range(0.0, TAU)) * 25.0,
        vida,
        recarga: 0.0,
    }
}

/// Una neurona con sus cuatro patas azules en cruz.
fn dibujar_neurona(l: &Lienzo, celda: usize, p: Vec2, radio: f32, giro: f32, color: Color) {
    let azul = Color::new(0.18, 0.43, 0.88, color.a);
    for k in 0..4 {
        let d = Vec2::from_angle(giro + k as f32 * FRAC_PI_2);
        let (punta, horquilla) = (p + d * (radio + PATA + 4.0), p + d * (radio + PATA - 3.0));
        draw_line(p.x, p.y, punta.x, punta.y, 3.0, azul);
        for lado in [-1.0, 1.0] {
            let rama = punta + d.perp() * 6.0 * lado;
            draw_line(horquilla.x, horquilla.y, rama.x, rama.y, 2.0, azul);
        }
    }
    l.sprite_ex(celda, p, radio * 2.1, giro, false, color);
}

impl NeuroBattle {
    fn nuevo() -> Self {
        // Empieza con una neurona de ataque arriba, para que A sirva desde el principio.
        let mut ataque = neurona(ATAQUE, vec2(0.0, -(RADIO_NUCLEO + RADIO + 6.0)));
        ataque.v = Vec2::ZERO;
        Self {
            p: vec2(ANCHO, ALTO) / 2.0,
            v: Vec2::ZERO,
            giro: 0.0,
            unidas: vec![ataque],
            sueltas: Vec::new(),
            virus: Vec::new(),
            balas: Vec::new(),
            estallidos: Vec::new(),
            tiempo: 0.0,
            proximo_virus: 2.0,
            proxima_neurona: 1.0,
            muertos: 0,
            muerto: None,
        }
    }
}

impl Minijuego for NeuroBattle {
    fn paso(&mut self, e: &Entrada) {
        self.estallidos.retain_mut(|(_, t, _)| {
            *t += DT;
            *t < 0.4
        });
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.giro += 6.0 * DT;
            for n in &mut self.unidas {
                n.p *= 1.0 + 2.0 * DT;
            }
            return;
        }
        self.tiempo += DT;
        let dif = (self.tiempo / 150.0).min(1.0);

        // El núcleo acelera hacia donde apuntan las flechas y se frena solo, como los ejes de Unity.
        let eje = vec2(
            e.derecha as i32 as f32 - e.izquierda as i32 as f32,
            e.abajo as i32 as f32 - e.arriba as i32 as f32,
        );
        self.v += (eje.normalize_or_zero() * NADO - self.v) * (5.0 * DT);
        let margen = BORDE + RADIO_NUCLEO;
        self.p = (self.p + self.v * DT).clamp(Vec2::splat(margen), vec2(ANCHO, ALTO) - margen);
        if e.b {
            self.giro += GIRO * DT;
        }
        let rot = Vec2::from_angle(self.giro);

        for n in &mut self.unidas {
            n.recarga -= DT;
            if e.a && n.celda == ATAQUE && n.recarga <= 0.0 {
                n.recarga = RECARGA;
                let dir = rot.rotate(n.p).normalize_or_zero();
                self.balas
                    .push((self.p + rot.rotate(n.p) + dir * RADIO, dir * VEL_BALA));
            }
        }

        // Neuronas sueltas que flotan hasta que el jugador las toca con sus patas.
        self.proxima_neurona -= DT;
        if self.proxima_neurona <= 0.0 && self.sueltas.len() < 3 {
            self.proxima_neurona = 3.5;
            let mut p = self.p;
            while p.distance(self.p) < 180.0 {
                p = vec2(
                    rand::gen_range(80.0, ANCHO - 80.0),
                    rand::gen_range(80.0, ALTO - 80.0),
                );
            }
            let celda = [BASICA, BASICA, LARGA, DEFENSA, ATAQUE][rand::gen_range(0, 5)];
            self.sueltas.push(neurona(celda, p));
        }
        let mut i = 0;
        while i < self.sueltas.len() {
            let s = &mut self.sueltas[i];
            s.p += s.v * DT;
            if !(60.0..ANCHO - 60.0).contains(&s.p.x) {
                s.v.x = (ANCHO / 2.0 - s.p.x).signum() * s.v.x.abs();
            }
            if !(60.0..ALTO - 60.0).contains(&s.p.y) {
                s.v.y = (ALTO / 2.0 - s.p.y).signum() * s.v.y.abs();
            }
            // Se tocan las patas de las dos.
            let toca = s.p.distance(self.p) < RADIO_NUCLEO + RADIO + 2.0 * PATA
                || self
                    .unidas
                    .iter()
                    .any(|u| s.p.distance(self.p + rot.rotate(u.p)) < 2.0 * (RADIO + PATA));
            if toca {
                let mut n = self.sueltas.swap_remove(i);
                n.p = Vec2::from_angle(-self.giro).rotate(n.p - self.p);
                self.unidas.push(n);
            } else {
                i += 1;
            }
        }

        // Virus que entran por cualquier borde y persiguen al núcleo culebreando.
        self.proximo_virus -= DT;
        if self.proximo_virus <= 0.0 {
            self.proximo_virus = 1.8 - 1.3 * dif;
            let t = rand::gen_range(0.0, 1.0);
            let p = match rand::gen_range(0, 4) {
                0 => vec2(t * ANCHO, -RADIO_VIRUS),
                1 => vec2(t * ANCHO, ALTO + RADIO_VIRUS),
                2 => vec2(-RADIO_VIRUS, t * ALTO),
                _ => vec2(ANCHO + RADIO_VIRUS, t * ALTO),
            };
            self.virus.push(Virus {
                p,
                vida: 2,
                fase: rand::gen_range(0.0, TAU),
            });
        }
        let rapidez = 70.0 + 90.0 * dif;
        for z in &mut self.virus {
            let hacia = (self.p - z.p).normalize_or_zero();
            let culebreo = hacia.perp() * (self.tiempo * 3.0 + z.fase).sin() * 0.6;
            z.p += (hacia + culebreo).normalize_or_zero() * rapidez * DT;
        }

        let virus = &mut self.virus;
        self.balas.retain_mut(|(p, v)| {
            *p += *v * DT;
            if let Some(z) = virus
                .iter_mut()
                .find(|z| z.vida > 0 && z.p.distance(*p) < RADIO_VIRUS + 6.0)
            {
                z.vida -= 1;
                return false;
            }
            (-20.0..ANCHO + 20.0).contains(&p.x) && (-20.0..ALTO + 20.0).contains(&p.y)
        });
        // Un virus que choca con una neurona unida le quita un golpe y muere.
        for z in self.virus.iter_mut().filter(|z| z.vida > 0) {
            let golpe = RADIO + RADIO_VIRUS - 4.0;
            if let Some(n) = self
                .unidas
                .iter_mut()
                .find(|n| n.vida > 0 && (self.p + rot.rotate(n.p)).distance(z.p) < golpe)
            {
                n.vida -= 1;
                z.vida = 0;
            }
        }
        let (p, est) = (self.p, &mut self.estallidos);
        self.unidas.retain(|n| {
            if n.vida == 0 {
                est.push((p + rot.rotate(n.p), 0.0, SKYBLUE));
            }
            n.vida > 0
        });
        let antes = self.virus.len();
        self.virus.retain(|z| {
            if z.vida == 0 {
                est.push((z.p, 0.0, MAROON));
            }
            z.vida > 0
        });
        self.muertos += (antes - self.virus.len()) as u32;

        if self
            .virus
            .iter()
            .any(|z| z.p.distance(self.p) < RADIO_NUCLEO + RADIO_VIRUS - 8.0)
        {
            self.muerto = Some(0.0);
            self.estallidos.push((self.p, 0.0, LIME));
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0xc9542a));
        // Manchas del tejido, siempre en el mismo sitio.
        for k in 0..40 {
            let p = vec2((k * 151 % 960) as f32, (k * 97 % 540) as f32);
            draw_circle(
                p.x,
                p.y,
                18.0 + (k % 5) as f32 * 10.0,
                Color::from_hex(0xb9491f),
            );
        }
        // Las paredes del vaso, con sus franjas de luz.
        let pared = Color::from_hex(0x7a1010);
        draw_rectangle(0.0, 0.0, ANCHO, BORDE, pared);
        draw_rectangle(0.0, ALTO - BORDE, ANCHO, BORDE, pared);
        draw_rectangle(0.0, 0.0, BORDE, ALTO, pared);
        draw_rectangle(ANCHO - BORDE, 0.0, BORDE, ALTO, pared);
        let luz = Color::from_hex(0xffa23a);
        for k in 0..4 {
            let x = 120.0 + k as f32 * 240.0;
            draw_rectangle(x, 0.0, 10.0, BORDE, luz);
            draw_rectangle(x + 120.0, ALTO - BORDE, 10.0, BORDE, luz);
        }
        for y in [150.0, 390.0] {
            draw_rectangle(0.0, y, BORDE, 10.0, luz);
            draw_rectangle(ANCHO - BORDE, y, BORDE, 10.0, luz);
        }

        for s in &self.sueltas {
            let latido = 1.0 + (self.tiempo * 4.0).sin() * 0.05;
            dibujar_neurona(l, s.celda, s.p, RADIO * latido, self.tiempo * 0.5, WHITE);
        }
        let rot = Vec2::from_angle(self.giro);
        let opaco = Color::new(1.0, 1.0, 1.0, 1.0 - self.muerto.unwrap_or(0.0).min(1.0));
        for n in &self.unidas {
            let p = self.p + rot.rotate(n.p);
            // La de ataque apunta el cañón hacia afuera; las golpeadas se ven más pálidas.
            let giro = if n.celda == ATAQUE {
                n.p.y.atan2(n.p.x) + self.giro + FRAC_PI_2
            } else {
                self.giro
            };
            let herida = n.vida == 1 && matches!(n.celda, LARGA | DEFENSA);
            let color = if herida {
                Color { a: opaco.a, ..PINK }
            } else {
                opaco
            };
            dibujar_neurona(l, n.celda, p, RADIO, giro, color);
        }
        dibujar_neurona(l, NUCLEO, self.p, RADIO_NUCLEO, self.giro, opaco);

        for z in &self.virus {
            let celda = VIRUS[(self.tiempo * 6.0 + z.fase) as usize % 2];
            let color = if z.vida < 2 {
                Color::new(1.0, 0.6, 0.6, 1.0)
            } else {
                WHITE
            };
            l.sprite_ex(celda, z.p, RADIO_VIRUS * 2.5, z.fase, false, color);
        }
        for (p, v) in &self.balas {
            l.sprite_ex(BALA, *p, 30.0, v.y.atan2(v.x) + FRAC_PI_2, false, WHITE);
        }
        for (p, t, c) in &self.estallidos {
            draw_circle_lines(
                p.x,
                p.y,
                10.0 + t * 90.0,
                4.0,
                Color {
                    a: 1.0 - t / 0.4,
                    ..*c
                },
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.tiempo as u32 + 5 * self.muertos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn une_neuronas_dispara_y_un_virus_en_el_nucleo_termina() {
        let mut j = NeuroBattle::nuevo();
        (j.proximo_virus, j.proxima_neurona) = (1e9, 1e9);
        j.sueltas.push(neurona(DEFENSA, j.p + vec2(60.0, 0.0)));
        j.paso(&Entrada::default());
        assert_eq!(
            (j.unidas.len(), j.sueltas.len()),
            (2, 0),
            "la pata la toca y se une"
        );
        // La neurona de ataque de arriba mata en dos balas al virus que baja.
        j.virus.push(Virus {
            p: j.p - vec2(0.0, 220.0),
            vida: 2,
            fase: 0.0,
        });
        for _ in 0..60 {
            j.paso(&Entrada {
                a: true,
                ..Default::default()
            });
        }
        assert_eq!((j.muertos, j.virus.len(), j.unidas.len()), (1, 0, 2));
        // Sin neuronas que lo protejan, un virus llega al núcleo.
        j.unidas.clear();
        j.virus.push(Virus {
            p: j.p + vec2(150.0, 0.0),
            vida: 2,
            fase: 0.0,
        });
        for _ in 0..60 * 4 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado());
    }
}
