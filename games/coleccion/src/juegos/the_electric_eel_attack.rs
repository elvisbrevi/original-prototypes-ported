// The Electric Eel Attack (2011): Yerko camina, salta y dispara con la energía de las pilas mientras
// lo atacan anguilas eléctricas: los hunters patrullan y cada tanto se electrifican, y los kamikazes
// saltan desde abajo, electrificados al subir. Se las pisa o se les dispara; en cada nivel había que
// juntar tres mapas para que se abriera el vórtice de salida. Aquí es una sola pantalla sin fin (se
// sale por un lado y se entra por el otro, como en la caverna): cada oleada trae plataformas nuevas y
// tres mapas, y el vórtice lleva a la siguiente, con más anguilas, más rápidas y más seguidas.
// Tocar una anguila electrificada, o cualquiera de lado, termina la partida.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "the-electric-eel-attack",
    titulo: "The Electric Eel Attack",
    anio: 2011,
    ayuda: "← →: caminar · X o Espacio: saltar (pisa anguilas) · Z: disparar · 3 mapas abren el vórtice",
    color: Color::new(0.2, 0.45, 0.75, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "SALTO",
            },
            Boton {
                letra: "A",
                etiqueta: "DISPARO",
            },
        ],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/the-electric-eel-attack.png"),
    nuevo: || Box::new(ElectricEel::nuevo()),
};

// Celdas del atlas (arte/the-electric-eel-attack.json).
const CORRE_A: usize = 0;
const CORRE_B: usize = 1;
const QUIETO: usize = 2;
const SALTA: usize = 3;
const ELECTROCUTADO: usize = 4;
const HUNTER_A: usize = 5;
const HUNTER_B: usize = 6;
const HUNTER_ELECTRICO: usize = 7;
const KAMIKAZE: usize = 8;
const KAMIKAZE_ELECTRICO: usize = 9;
const PILA: usize = 10;
const MAPA: usize = 11;
const VORTICE: usize = 12;
const ARBUSTO: usize = 13;
const NUBE: usize = 14;
const PAJARO: usize = 15;

const SUELO: f32 = 480.0;
/// Altura de los tres pisos de plataformas; cada uno se alcanza de un salto desde el anterior.
const PISOS: [f32; 3] = [390.0, 300.0, 210.0];
/// Medio ancho y medio alto de Yerko, de un hunter y de un kamikaze.
const CAJA: Vec2 = vec2(14.0, 26.0);
const CAJA_HUNTER: Vec2 = vec2(28.0, 16.0);
const CAJA_KAMIKAZE: Vec2 = vec2(12.0, 30.0);
const GRAVEDAD: f32 = 2000.0;
const GRAVEDAD_KAMIKAZE: f32 = 1400.0;
const SALTO: f32 = 800.0;
const PASO: f32 = 300.0;
const BALA: f32 = 720.0;
/// Segundos que una anguila recién llegada parpadea sin hacer daño (el kamikaze, bajo el suelo).
const APARECE: f32 = 0.8;

struct Anguila {
    pos: Vec2,
    vel: Vec2,
    kamikaze: bool,
    /// Lo que patrulla un hunter: x mínima y máxima.
    tramo: (f32, f32),
    t: f32,
    muerta: bool,
}

/// Los hunters se electrifican al final de cada ciclo; los kamikazes, mientras suben.
fn electrica(a: &Anguila, ciclo: f32) -> bool {
    if a.kamikaze {
        a.vel.y < 0.0
    } else {
        (a.t - APARECE).rem_euclid(ciclo) > ciclo - 0.9
    }
}

pub struct ElectricEel {
    /// Centro de Yerko.
    heroe: Vec2,
    vy: f32,
    en_suelo: bool,
    camina: bool,
    izquierda: bool,
    plataformas: Vec<Rect>,
    anguilas: Vec<Anguila>,
    balas: Vec<(Vec2, f32)>,
    mapas: Vec<Vec2>,
    vortice: Option<Vec2>,
    pila: Option<Vec2>,
    reloj_pila: f32,
    reloj_anguila: f32,
    energia: u32,
    oleada: u32,
    /// Segundos desde que empezó la oleada (el destello del vórtice).
    destello: f32,
    puntos: u32,
    tiempo: f32,
    /// Segundos desde que se electrocutó.
    muerto: Option<f32>,
}

impl ElectricEel {
    fn nuevo() -> Self {
        let mut juego = Self {
            heroe: vec2(120.0, SUELO - CAJA.y),
            vy: 0.0,
            en_suelo: true,
            camina: false,
            izquierda: false,
            plataformas: Vec::new(),
            anguilas: Vec::new(),
            balas: Vec::new(),
            mapas: Vec::new(),
            vortice: None,
            pila: None,
            reloj_pila: 4.0,
            reloj_anguila: 0.0,
            energia: 30,
            oleada: 0,
            destello: 0.0,
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
        };
        juego.preparar();
        juego.destello = 1.0;
        juego
    }

    /// Una oleada nueva: otras plataformas, tres mapas y las anguilas de la anterior caen muertas.
    fn preparar(&mut self) {
        self.oleada += 1;
        self.plataformas.clear();
        for y in PISOS {
            for base in [240.0, 720.0] {
                let ancho = rand::gen_range(150.0, 230.0);
                let x = base + rand::gen_range(-90.0, 90.0) - ancho / 2.0;
                self.plataformas.push(Rect::new(x, y, ancho, 20.0));
            }
        }
        for a in &mut self.anguilas {
            a.muerta = true;
            a.vel = vec2(0.0, -300.0);
        }
        self.mapas = (0..3).map(|_| self.lugar().0 - vec2(0.0, 40.0)).collect();
        self.vortice = None;
        self.reloj_anguila = 1.5;
        self.destello = 0.0;
    }

    /// Un punto al azar sobre una plataforma o el suelo (que sale más), lejos de Yerko si se puede,
    /// y el tramo de esa superficie.
    fn lugar(&self) -> (Vec2, (f32, f32)) {
        let mut lugar = (Vec2::ZERO, (0.0, 0.0));
        for _ in 0..12 {
            let i = rand::gen_range(0, self.plataformas.len() + 3);
            let r = self
                .plataformas
                .get(i)
                .copied()
                .unwrap_or(Rect::new(0.0, SUELO, ANCHO, 60.0));
            let tramo = (r.x + 30.0, r.right() - 30.0);
            lugar = (vec2(rand::gen_range(tramo.0, tramo.1), r.y), tramo);
            if lugar.0.distance(self.heroe) > 260.0 {
                break;
            }
        }
        lugar
    }

    /// Sube con cada oleada y, más despacio, con el tiempo (por si no se buscan los mapas).
    fn dificultad(&self) -> f32 {
        self.oleada as f32 + self.tiempo / 30.0
    }

    /// Cada cuántos segundos se electrifica un hunter.
    fn ciclo(&self) -> f32 {
        (4.2 - 0.25 * self.dificultad()).max(2.0)
    }

    fn soltar_anguila(&mut self) {
        let o = self.dificultad();
        let hunters = self
            .anguilas
            .iter()
            .filter(|a| !a.kamikaze && !a.muerta)
            .count();
        let kamikaze = hunters >= (2 + o as usize).min(8)
            || rand::gen_range(0.0, 1.0) < (0.2 + 0.05 * o).min(0.5);
        let anguila = if kamikaze {
            // Salta cerca de Yerko y llega más o menos a su altura.
            let x = (self.heroe.x + rand::gen_range(-110.0, 110.0)).clamp(40.0, ANCHO - 40.0);
            let cima = rand::gen_range(PISOS[2] - 40.0, SUELO - 60.0);
            let v = (2.0 * GRAVEDAD_KAMIKAZE * (ALTO + 40.0 - cima)).sqrt();
            Anguila {
                pos: vec2(x, ALTO + 40.0),
                vel: vec2(0.0, -v),
                kamikaze,
                tramo: (x, x),
                t: 0.0,
                muerta: false,
            }
        } else {
            let (p, tramo) = self.lugar();
            let v = (70.0 + 14.0 * o).min(220.0)
                * if rand::gen_range(0, 2) == 0 {
                    -1.0
                } else {
                    1.0
                };
            Anguila {
                pos: p - vec2(0.0, CAJA_HUNTER.y),
                vel: vec2(v, 0.0),
                kamikaze,
                tramo,
                t: 0.0,
                muerta: false,
            }
        };
        self.anguilas.push(anguila);
        self.reloj_anguila = (2.4 - 0.2 * o).max(0.7) + rand::gen_range(0.0, 0.6);
    }
}

impl Minijuego for ElectricEel {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        self.destello += DT;
        for a in self.anguilas.iter_mut().filter(|a| a.muerta) {
            a.vel.y += GRAVEDAD * DT;
            a.pos += a.vel * DT;
        }
        self.anguilas
            .retain(|a| a.pos.y < ALTO + 80.0 || a.vel.y < 0.0);
        if let Some(t) = &mut self.muerto {
            *t += DT;
            // Primero queda electrocutado en el aire y después cae fuera de la pantalla.
            if *t > 0.5 {
                self.vy += GRAVEDAD * DT;
                self.heroe.y += self.vy * DT;
            }
            return;
        }

        let dir = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
        self.camina = dir != 0.0;
        if self.camina {
            self.izquierda = dir < 0.0;
        }
        self.heroe.x = (self.heroe.x + dir * PASO * DT).rem_euclid(ANCHO);
        if e.b_pulsado && self.en_suelo {
            self.vy = -SALTO;
        }
        let pies = self.heroe.y + CAJA.y;
        self.vy += GRAVEDAD * DT;
        self.heroe.y += self.vy * DT;
        self.en_suelo = false;
        if self.vy >= 0.0 {
            // Las plataformas solo frenan desde arriba.
            let (x, nuevos) = (self.heroe.x, self.heroe.y + CAJA.y);
            let piso = self
                .plataformas
                .iter()
                .filter(|r| {
                    x + CAJA.x > r.x && x - CAJA.x < r.right() && pies <= r.y + 0.5 && nuevos >= r.y
                })
                .fold(SUELO, |piso, r| piso.min(r.y));
            if nuevos >= piso {
                self.heroe.y = piso - CAJA.y;
                self.vy = 0.0;
                self.en_suelo = true;
            }
        }

        if e.a_pulsado && self.energia >= 10 {
            self.energia -= 10;
            let d = if self.izquierda { -1.0 } else { 1.0 };
            self.balas.push((self.heroe + vec2(d * 26.0, -2.0), d));
        }
        for (p, d) in &mut self.balas {
            p.x += *d * BALA * DT;
        }
        self.balas
            .retain(|(p, _)| p.x > -20.0 && p.x < ANCHO + 20.0);

        let heroe = self.heroe;
        self.reloj_pila -= DT;
        if self.pila.is_none() && self.reloj_pila <= 0.0 {
            self.pila = Some(self.lugar().0 - vec2(0.0, 30.0));
        }
        if self.pila.is_some_and(|p| p.distance(heroe) < 40.0) {
            self.pila = None;
            // Como en el original, una pila da 10 disparos.
            self.energia = 100;
            self.reloj_pila = 8.0;
        }
        let antes = self.mapas.len();
        self.mapas.retain(|m| m.distance(heroe) >= 40.0);
        self.puntos += (antes - self.mapas.len()) as u32;
        if antes > 0 && self.mapas.is_empty() {
            self.vortice = Some(self.lugar().0 - vec2(0.0, 50.0));
        }
        if self.vortice.is_some_and(|v| v.distance(heroe) < 50.0) {
            self.puntos += 5;
            self.preparar();
        }

        self.reloj_anguila -= DT;
        if self.reloj_anguila <= 0.0 {
            self.soltar_anguila();
        }
        let ciclo = self.ciclo();
        let caja = Rect::new(
            heroe.x - CAJA.x,
            heroe.y - CAJA.y,
            CAJA.x * 2.0,
            CAJA.y * 2.0,
        );
        let mut muere = false;
        for a in self.anguilas.iter_mut().filter(|a| !a.muerta) {
            a.t += DT;
            if a.t < APARECE {
                continue;
            }
            if a.kamikaze {
                a.vel.y += GRAVEDAD_KAMIKAZE * DT;
            } else if (a.pos.x < a.tramo.0 && a.vel.x < 0.0)
                || (a.pos.x > a.tramo.1 && a.vel.x > 0.0)
            {
                a.vel.x = -a.vel.x;
            }
            a.pos += a.vel * DT;

            let c = if a.kamikaze {
                CAJA_KAMIKAZE
            } else {
                CAJA_HUNTER
            };
            let r = Rect::new(a.pos.x - c.x, a.pos.y - c.y, c.x * 2.0, c.y * 2.0);
            let bala = self.balas.iter().position(|(p, _)| r.contains(*p));
            let pisada =
                r.overlaps(&caja) && !electrica(a, ciclo) && self.vy > 0.0 && heroe.y < r.y;
            if let Some(i) = bala {
                self.balas.swap_remove(i);
            } else if pisada {
                self.vy = -SALTO * 0.75;
            } else {
                muere |= r.overlaps(&caja);
                continue;
            }
            a.muerta = true;
            a.vel = vec2(0.0, -350.0);
            self.puntos += 1;
        }
        if muere {
            self.muerto = Some(0.0);
            self.vy = -500.0;
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x8fd3f0));
        for k in 0..6 {
            let x = k as f32 * 190.0 - 20.0;
            let h = 140.0 + ((k * 3) % 5) as f32 * 28.0;
            let cima = vec2(x, SUELO - h);
            draw_triangle(
                vec2(x - 140.0, SUELO),
                vec2(x + 140.0, SUELO),
                cima,
                Color::from_hex(0x9c6b3c),
            );
            draw_triangle(
                vec2(x - 35.0, SUELO - h * 0.75),
                vec2(x + 35.0, SUELO - h * 0.75),
                cima,
                WHITE,
            );
        }
        for k in 0..3 {
            let x = (k as f32 * 380.0 + self.tiempo * 14.0) % (ANCHO + 300.0) - 150.0;
            l.sprite(NUBE, vec2(x, 95.0 + k as f32 * 38.0), 150.0);
        }
        for k in 0..2 {
            let x = (k as f32 * 560.0 + self.tiempo * 70.0) % (ANCHO + 200.0) - 100.0;
            let y = 160.0 + k as f32 * 60.0 + (self.tiempo * 3.0 + k as f32).sin() * 10.0;
            l.sprite(PAJARO, vec2(x, y), 36.0);
        }
        for x in [70.0, 330.0, 560.0, 850.0] {
            l.sprite(ARBUSTO, vec2(x, SUELO - 24.0), 72.0);
        }
        // Suelo y plataformas de ladrillo amarillo con borde gris, como en el campo del original.
        let ladrillo = |r: Rect| {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(0xe6bf45));
            let mut x = r.x + 20.0;
            while x < r.right() {
                draw_line(x, r.y, x, r.bottom(), 2.0, Color::from_hex(0xc99a2c));
                x += 24.0;
            }
            draw_rectangle(r.x, r.y, r.w, 6.0, Color::from_hex(0xa9a9b3));
        };
        ladrillo(Rect::new(0.0, SUELO, ANCHO, ALTO - SUELO));
        for r in &self.plataformas {
            ladrillo(*r);
        }

        let vaiven = (self.tiempo * 4.0).sin() * 4.0;
        for m in &self.mapas {
            l.sprite(MAPA, *m + vec2(0.0, vaiven), 40.0);
        }
        if let Some(p) = self.pila {
            l.sprite(PILA, p + vec2(0.0, vaiven), 44.0);
        }
        if let Some(v) = self.vortice {
            draw_circle(
                v.x,
                v.y,
                46.0 + vaiven * 2.0,
                Color::new(1.0, 1.0, 1.0, 0.25),
            );
            l.sprite_ex(VORTICE, v, 84.0, self.tiempo * 3.0, false, WHITE);
        }

        let ciclo = self.ciclo();
        let chispa = (self.tiempo * 20.0) as i32 % 2 == 0;
        for a in &self.anguilas {
            if a.t < APARECE && !a.muerta {
                if a.kamikaze && chispa {
                    // Aviso: chispas en el suelo por donde va a salir.
                    for k in -1..=1 {
                        let x = a.pos.x + k as f32 * 14.0;
                        draw_line(x, SUELO - 4.0, x + 6.0, SUELO - 16.0, 3.0, YELLOW);
                    }
                }
                if a.kamikaze || (a.t * 12.0) as i32 % 2 == 0 {
                    continue;
                }
            }
            let brilla = !a.muerta && electrica(a, ciclo);
            if brilla && chispa {
                draw_circle(a.pos.x, a.pos.y, 36.0, Color::new(1.0, 1.0, 0.3, 0.3));
            }
            let tinte = if a.muerta { GRAY } else { WHITE };
            if a.kamikaze {
                let celda = if brilla { KAMIKAZE_ELECTRICO } else { KAMIKAZE };
                let giro = if a.vel.y > 0.0 || a.muerta {
                    std::f32::consts::PI
                } else {
                    0.0
                };
                l.sprite_ex(celda, a.pos, 72.0, giro, false, tinte);
            } else {
                let celda = match brilla {
                    true => HUNTER_ELECTRICO,
                    false if (a.t * 6.0) as i32 % 2 == 0 => HUNTER_A,
                    false => HUNTER_B,
                };
                let giro = if a.muerta { std::f32::consts::PI } else { 0.0 };
                l.sprite_ex(
                    celda,
                    a.pos - vec2(0.0, 4.0),
                    68.0,
                    giro,
                    a.vel.x > 0.0,
                    tinte,
                );
            }
        }
        for (p, d) in &self.balas {
            draw_rectangle(p.x - 8.0, p.y - 2.0, 16.0, 4.0, Color::from_hex(0xffe14a));
            draw_rectangle(
                p.x + 4.0 * d - 2.0,
                p.y - 2.0,
                4.0,
                4.0,
                Color::from_hex(0xff4a2a),
            );
        }

        let (celda, color, temblor) = match self.muerto {
            Some(t) => (
                ELECTROCUTADO,
                if chispa { YELLOW } else { WHITE },
                if t < 0.5 {
                    (self.tiempo * 90.0).sin() * 3.0
                } else {
                    0.0
                },
            ),
            None if !self.en_suelo => (SALTA, WHITE, 0.0),
            None if self.camina => (
                if (self.tiempo * 10.0) as i32 % 2 == 0 {
                    CORRE_A
                } else {
                    CORRE_B
                },
                WHITE,
                0.0,
            ),
            None => (QUIETO, WHITE, 0.0),
        };
        // Cerca de un borde se ve también del otro lado.
        for dx in [-ANCHO, 0.0, ANCHO] {
            let centro = self.heroe + vec2(dx + temblor, -6.0);
            l.sprite_ex(celda, centro, 64.0, 0.0, self.izquierda, color);
        }

        if self.destello < 0.5 {
            draw_rectangle(
                0.0,
                0.0,
                ANCHO,
                ALTO,
                Color::new(1.0, 1.0, 1.0, 1.0 - self.destello * 2.0),
            );
        }
        if self.muerto.is_some() {
            draw_rectangle(0.0, 0.0, ANCHO, ALTO, Color::new(0.15, 0.0, 0.35, 0.35));
        }
        // Marcador: mapas de la oleada a la izquierda, energía a la derecha.
        draw_rectangle(0.0, 0.0, ANCHO, 50.0, Color::new(0.16, 0.2, 0.26, 0.85));
        let juntados = 3 - self.mapas.len();
        for i in 0..3 {
            let color = if i < juntados {
                WHITE
            } else {
                Color::new(0.0, 0.0, 0.0, 0.4)
            };
            l.sprite_ex(
                MAPA,
                vec2(34.0 + i as f32 * 42.0, 25.0),
                36.0,
                0.0,
                false,
                color,
            );
        }
        l.texto(
            &format!("oleada {}", self.oleada),
            vec2(250.0, 25.0),
            22.0,
            Color::from_hex(0xff8a5c),
        );
        l.sprite(PILA, vec2(ANCHO - 262.0, 25.0), 34.0);
        for i in 0..10 {
            let x = ANCHO - 240.0 + i as f32 * 22.0;
            let lleno = self.energia / 10 > i;
            let color = if lleno {
                Color::from_hex(0x4ce06a)
            } else {
                Color::new(1.0, 1.0, 1.0, 0.15)
            };
            draw_rectangle(x, 14.0, 18.0, 22.0, color);
        }
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.5)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pisar_un_hunter_lo_mata_y_rebota() {
        let mut j = ElectricEel::nuevo();
        j.reloj_anguila = 99.0;
        let pos = vec2(j.heroe.x, SUELO - CAJA_HUNTER.y);
        j.anguilas.push(Anguila {
            pos,
            vel: Vec2::ZERO,
            kamikaze: false,
            tramo: (0.0, ANCHO),
            t: APARECE,
            muerta: false,
        });
        j.heroe.y = pos.y - CAJA_HUNTER.y - CAJA.y - 2.0;
        j.vy = 300.0;
        j.paso(&Entrada::default());
        assert!(j.anguilas[0].muerta && j.vy < 0.0 && j.muerto.is_none());
        assert_eq!(j.puntos(), 1);
    }

    #[test]
    fn tres_mapas_abren_el_vortice_y_traen_otra_oleada() {
        let mut j = ElectricEel::nuevo();
        j.reloj_anguila = 99.0;
        j.mapas = vec![j.heroe; 3];
        j.paso(&Entrada::default());
        j.heroe = j.vortice.expect("no apareció el vórtice");
        j.paso(&Entrada::default());
        assert_eq!((j.oleada, j.puntos(), j.mapas.len()), (2, 8, 3));
    }

    #[test]
    fn quedarse_quieto_termina_electrocutado() {
        let mut j = ElectricEel::nuevo();
        for _ in 0..(120.0 / DT) as u32 {
            j.paso(&Entrada::default());
            if j.terminado() {
                return;
            }
        }
        panic!("ninguna anguila tocó a Yerko en 2 minutos");
    }
}
