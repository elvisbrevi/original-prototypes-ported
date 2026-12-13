// IMAN (2009): plataformas de XNA en las que un niño usa el imán de su mochila para atraer cajas y
// para subirse a plataformas móviles; tenía dos niveles y un final. Ahora es un camino sin fin que
// avanza solo y cada vez más rápido: los pozos se saltan, los muros altos se suben atrayendo la
// caja de arriba para usarla de escalón (el imán sale de la mochila, hacia atrás) y los fosos
// anchos se cruzan colgado de una viga con el imán hacia arriba. Un punto cada 64 px recorridos;
// caer o quedarse atrás del borde izquierdo termina la partida.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "iman",
    titulo: "IMAN",
    anio: 2009,
    ayuda: "flechas: caminar · B: saltar · A: imán por la espalda (con arriba: hacia arriba)",
    color: Color::new(0.27, 0.52, 0.78, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "SALTO",
            },
            Boton {
                letra: "A",
                etiqueta: "IMAN",
            },
        ],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/iman.png"),
    nuevo: || Box::new(Iman::nuevo()),
};

// Celdas del atlas (arte/iman.json). Los sprites del niño miran a la izquierda.
const CAMINA: [usize; 4] = [0, 1, 2, 3];
const QUIETO: usize = 4;
const SALTA: usize = 5;
const ATRAE: usize = 6;
const CAJA: usize = 7;
const ARBOL: usize = 8;

const SUELO: f32 = 450.0;
const INICIO: f32 = 200.0;
const NINO: Vec2 = vec2(40.0, 72.0);
const CAMINAR: f32 = 230.0;
const SALTO: f32 = 640.0;
/// Soltar B mientras sube corta el salto a esta velocidad.
const CORTE: f32 = 260.0;
const GRAVEDAD: f32 = 1900.0;
/// Hasta dónde llega el imán, y con qué rapidez arrastra una caja y levanta al niño.
const ALCANCE: f32 = 260.0;
const TIRON: f32 = 240.0;
const LEVANTA: f32 = 340.0;
const LADO_CAJA: f32 = 60.0;
/// Tamaño de una viga y altura de su borde de abajo.
const VIGA: Vec2 = vec2(140.0, 20.0);
const VIGA_Y: f32 = SUELO - 215.0;

struct Caja {
    r: Rect,
    v: Vec2,
}

/// Una viga colgada de un riel que va y viene sobre un foso.
struct Viga {
    x: f32,
    desde: f32,
    hasta: f32,
    vx: f32,
}

pub struct Iman {
    /// Borde izquierdo de la cámara: avanza solo a `velocidad`.
    cam: f32,
    velocidad: f32,
    r: Rect,
    v: Vec2,
    en_suelo: bool,
    /// -1 mira a la izquierda y 1 a la derecha; el imán sale hacia el otro lado.
    mira: f32,
    /// El campo del imán en este paso y si apunta hacia arriba.
    haz: Option<(Rect, bool)>,
    /// Suelo y muros.
    bloques: Vec<Rect>,
    cajas: Vec<Caja>,
    vigas: Vec<Viga>,
    proximo: f32,
    lejos: f32,
    tiempo: f32,
    /// Segundos desde que cayó.
    muerto: Option<f32>,
}

/// Se solapan de verdad (tocarse por un borde no cuenta).
fn choca(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() - 0.01
        && b.x < a.right() - 0.01
        && a.y < b.bottom() - 0.01
        && b.y < a.bottom() - 0.01
}

/// Mueve `r` primero en x y luego en y, frenando contra los sólidos en los que entra (los que ya
/// pisaba no cuentan). Dice si quedó apoyado sobre alguno.
fn mover(r: &mut Rect, v: &mut Vec2, solidos: &[Rect]) -> bool {
    let antes = *r;
    r.x += v.x * DT;
    for s in solidos {
        if choca(r, s) && !choca(&antes, s) {
            r.x = if v.x > 0.0 { s.x - r.w } else { s.right() };
        }
    }
    let antes = *r;
    r.y += v.y * DT;
    let mut apoyado = false;
    for s in solidos {
        if choca(r, s) && !choca(&antes, s) {
            apoyado |= v.y > 0.0;
            r.y = if v.y > 0.0 { s.y - r.h } else { s.bottom() };
            v.y = 0.0;
        }
    }
    apoyado
}

impl Iman {
    fn nuevo() -> Self {
        Self {
            cam: 0.0,
            velocidad: 60.0,
            r: Rect::new(INICIO, SUELO - NINO.y, NINO.x, NINO.y),
            v: Vec2::ZERO,
            en_suelo: true,
            mira: 1.0,
            haz: None,
            bloques: vec![Rect::new(-100.0, SUELO, 1000.0, 120.0)],
            cajas: Vec::new(),
            vigas: Vec::new(),
            proximo: 900.0,
            lejos: INICIO,
            tiempo: 0.0,
            muerto: None,
        }
    }

    /// Agrega un obstáculo, más difícil cuanto más lejos, y el llano que lo sigue.
    fn tramo(&mut self) {
        let dif = (self.proximo / 12000.0).min(1.0);
        let x = self.proximo;
        match rand::gen_range(0, 3) {
            // Un pozo que se salta.
            0 => self.proximo += rand::gen_range(70.0, 80.0 + 70.0 * dif),
            // Un muro demasiado alto con una caja arriba: hay que bajarla con el imán y subirse.
            1 => {
                let pie = rand::gen_range(120.0, 220.0);
                let ancho = rand::gen_range(140.0, 240.0);
                let alto = rand::gen_range(125.0, 130.0 + 15.0 * dif);
                let muro = x + pie;
                self.bloques.push(Rect::new(x, SUELO, pie + ancho, 120.0));
                self.bloques
                    .push(Rect::new(muro, SUELO - alto, ancho, alto));
                let caja = Rect::new(muro + 6.0, SUELO - alto - LADO_CAJA, LADO_CAJA, LADO_CAJA);
                self.cajas.push(Caja {
                    r: caja,
                    v: Vec2::ZERO,
                });
                self.proximo = muro + ancho;
            }
            // Un foso ancho con una viga que pasa por encima de los dos bordes.
            _ => {
                let ancho = rand::gen_range(260.0, 280.0 + 160.0 * dif);
                let (desde, hasta) = (x - 70.0, x + ancho + 70.0 - VIGA.x);
                let vx = (0.9 * self.velocidad + 90.0)
                    * if rand::gen_range(0, 2) == 0 {
                        1.0
                    } else {
                        -1.0
                    };
                self.vigas.push(Viga {
                    x: rand::gen_range(desde, hasta),
                    desde,
                    hasta,
                    vx,
                });
                self.proximo += ancho;
            }
        }
        let llano = rand::gen_range(180.0, 320.0);
        self.bloques
            .push(Rect::new(self.proximo, SUELO, llano, 120.0));
        self.proximo += llano;
    }
}

impl Minijuego for Iman {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.v.y += GRAVEDAD * DT;
            self.r.y += self.v.y * DT;
            return;
        }
        self.velocidad = 60.0 + 110.0 * (self.cam / 12000.0).min(1.0);
        for g in &mut self.vigas {
            if !(g.desde..=g.hasta).contains(&(g.x + g.vx * DT)) {
                g.vx = -g.vx;
            }
            g.x += g.vx * DT;
        }

        // Con el imán encendido planta los pies: las flechas solo lo dan vuelta.
        let eje = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
        if eje != 0.0 {
            self.mira = eje;
        }
        self.v.x = if e.a { 0.0 } else { eje * CAMINAR };
        if e.b_pulsado && self.en_suelo {
            self.v.y = -SALTO;
        }
        if !e.b && self.v.y < -CORTE {
            self.v.y = -CORTE;
        }
        self.v.y += GRAVEDAD * DT;

        let r = self.r;
        self.haz = None;
        if e.a && e.arriba {
            // Hacia arriba levanta al niño hasta la viga que tenga encima y lo lleva colgado.
            self.haz = Some((Rect::new(r.x, r.y - ALCANCE, r.w, ALCANCE), true));
            let cx = r.center().x;
            let encima = |g: &&Viga| {
                (g.x..g.x + VIGA.x).contains(&cx) && (r.y - ALCANCE..=r.y + 1.0).contains(&VIGA_Y)
            };
            if let Some(g) = self.vigas.iter().find(encima) {
                self.v = vec2(g.vx, -((r.y - VIGA_Y) / DT).clamp(0.0, LEVANTA));
            }
        } else if e.a {
            // Hacia atrás arrastra las cajas apoyadas hasta los pies del niño (en el aire caen derecho).
            let x = if self.mira < 0.0 {
                r.right()
            } else {
                r.x - ALCANCE
            };
            let haz = Rect::new(x, r.y - 160.0, ALCANCE, r.h + 160.0);
            for c in self
                .cajas
                .iter_mut()
                .filter(|c| c.v.y == 0.0 && choca(&c.r, &haz))
            {
                let dx = r.center().x - c.r.center().x;
                // Se detiene junto al niño, salvo si pasa por encima de su cabeza (cae del muro).
                if dx.abs() > (r.w + c.r.w) / 2.0 + 2.0 || c.r.bottom() < r.y {
                    c.v.x = self.mira * TIRON;
                }
            }
            self.haz = Some((haz, false));
        }

        for i in 0..self.cajas.len() {
            let otros: Vec<Rect> = (self.bloques.iter().copied())
                .chain(
                    self.cajas
                        .iter()
                        .enumerate()
                        .filter(|&(j, _)| j != i)
                        .map(|(_, c)| c.r),
                )
                .collect();
            let c = &mut self.cajas[i];
            c.v.y += GRAVEDAD * DT;
            mover(&mut c.r, &mut c.v, &otros);
            c.v.x = 0.0;
        }
        let solidos: Vec<Rect> = self
            .bloques
            .iter()
            .copied()
            .chain(self.cajas.iter().map(|c| c.r))
            .collect();
        self.en_suelo = mover(&mut self.r, &mut self.v, &solidos);

        // La cámara avanza sola y alcanza al niño si se adelanta.
        self.cam = (self.cam + self.velocidad * DT).max(self.r.center().x - 560.0);
        self.lejos = self.lejos.max(self.r.x);
        while self.proximo < self.cam + ANCHO + 300.0 {
            self.tramo();
        }
        let cam = self.cam;
        self.bloques.retain(|b| b.right() > cam - 100.0);
        self.cajas
            .retain(|c| c.r.right() > cam - 100.0 && c.r.y < ALTO + 100.0);
        self.vigas.retain(|g| g.hasta + VIGA.x > cam - 100.0);

        if self.r.y > ALTO + 20.0 || self.r.center().x < cam + 8.0 {
            self.muerto = Some(0.0);
            self.v.y = -520.0;
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        let cam = self.cam;
        clear_background(Color::from_hex(0x8fd3f4));
        // Nubes, lomas, andamios con su cañería y árboles: capas de paralaje.
        for k in 0..5 {
            let x = (k as f32 * 260.0 - cam * 0.1).rem_euclid(1300.0) - 170.0;
            let y = 70.0 + (k % 3) as f32 * 45.0;
            for (dx, radio) in [(0.0, 34.0), (38.0, 26.0), (-36.0, 22.0)] {
                draw_circle(x + dx, y, radio, WHITE);
            }
        }
        for k in 0..6 {
            let x = (k as f32 * 240.0 - cam * 0.2).rem_euclid(1440.0) - 240.0;
            draw_circle(
                x,
                SUELO + 90.0,
                170.0 + (k % 3) as f32 * 30.0,
                Color::from_hex(0xa9dc8c),
            );
        }
        for k in 0..7 {
            let n = (cam * 0.35 / 180.0) as i32 + k;
            let x = n as f32 * 180.0 - cam * 0.35;
            if n % 3 == 1 {
                continue;
            }
            let alto = 170.0 + (n % 4) as f32 * 45.0;
            let verde = Color::from_hex(0x5f8f3e);
            draw_line(x, SUELO, x, SUELO - alto, 4.0, verde);
            draw_line(x + 40.0, SUELO, x + 40.0, SUELO - alto, 4.0, verde);
            for p in 1..(alto / 32.0) as i32 {
                let y = SUELO - p as f32 * 32.0;
                draw_line(x, y, x + 40.0, y, 3.0, verde);
            }
            draw_rectangle(x + 24.0, SUELO - alto, 8.0, alto, Color::from_hex(0xe0743a));
        }
        for k in 0..6 {
            let n = (cam * 0.6 / 260.0) as i32 + k;
            if n % 2 == 0 {
                l.sprite(
                    ARBOL,
                    vec2(n as f32 * 260.0 - cam * 0.6, SUELO - 60.0),
                    150.0,
                );
            }
        }

        // El fondo de los pozos, y encima el suelo y los muros.
        draw_rectangle(0.0, SUELO, ANCHO, ALTO - SUELO, Color::from_hex(0x2f4858));
        for b in &self.bloques {
            let x = b.x - cam;
            if b.y >= SUELO {
                draw_rectangle(x, b.y, b.w, b.h, Color::from_hex(0x9a6a3a));
                draw_rectangle(x, b.y, b.w, 12.0, Color::from_hex(0x6dbb3c));
            } else {
                draw_rectangle(x, b.y, b.w, b.h, Color::from_hex(0xa7afb2));
                for f in 1..(b.h / 30.0) as i32 {
                    let y = b.y + f as f32 * 30.0;
                    draw_line(x, y, x + b.w, y, 2.0, Color::from_hex(0x7d868a));
                }
                draw_rectangle_lines(x, b.y, b.w, b.h, 4.0, Color::from_hex(0x4d5559));
            }
        }
        for g in &self.vigas {
            let (x, riel) = (g.x - cam, VIGA_Y - 150.0);
            draw_line(
                g.desde - cam,
                riel,
                g.hasta + VIGA.x - cam,
                riel,
                6.0,
                Color::from_hex(0x4d5559),
            );
            for dx in [20.0, VIGA.x - 20.0] {
                draw_line(
                    x + dx,
                    riel,
                    x + dx,
                    VIGA_Y - VIGA.y,
                    2.0,
                    Color::from_hex(0x4d5559),
                );
            }
            draw_rectangle(
                x,
                VIGA_Y - VIGA.y,
                VIGA.x,
                VIGA.y,
                Color::from_hex(0xd8432a),
            );
            draw_rectangle_lines(
                x,
                VIGA_Y - VIGA.y,
                VIGA.x,
                VIGA.y,
                3.0,
                Color::from_hex(0x5a1a10),
            );
            for k in 0..5 {
                draw_circle(
                    x + 18.0 + k as f32 * 26.0,
                    VIGA_Y - VIGA.y / 2.0,
                    3.0,
                    Color::from_hex(0x5a1a10),
                );
            }
        }
        for c in &self.cajas {
            l.sprite(CAJA, c.r.center() - vec2(cam, 0.0), LADO_CAJA + 2.0);
        }

        // El campo del imán: franjas rojas y azules que viajan hacia la mochila.
        if let Some((h, arriba)) = self.haz {
            let h = Rect::new(h.x - cam, h.y, h.w, h.h);
            draw_rectangle(h.x, h.y, h.w, h.h, Color::new(0.4, 0.7, 1.0, 0.12));
            for k in 0..6 {
                let f = (k as f32 / 6.0 + self.tiempo * 1.5).fract();
                let c = if k % 2 == 0 {
                    Color::new(0.9, 0.2, 0.2, 0.7)
                } else {
                    Color::new(0.2, 0.4, 0.95, 0.7)
                };
                if arriba {
                    let y = h.y + h.h * f;
                    draw_line(h.x - 6.0, y, h.right() + 6.0, y, 3.0, c);
                } else {
                    let x = if self.mira < 0.0 {
                        h.right() - h.w * f
                    } else {
                        h.x + h.w * f
                    };
                    draw_line(x, h.y, x, h.bottom(), 3.0, c);
                }
            }
        }

        let centro = self.r.center() - vec2(cam, 4.0);
        let espejo = self.mira > 0.0;
        let celda = match self.haz {
            Some((_, true)) => SALTA,
            Some(_) => ATRAE,
            None if !self.en_suelo => SALTA,
            None if self.v.x != 0.0 => CAMINA[(self.tiempo * 10.0) as usize % 4],
            None => QUIETO,
        };
        match self.muerto {
            Some(t) => l.sprite_ex(SALTA, centro, 84.0, t * 8.0, espejo, WHITE),
            None => l.sprite_ex(celda, centro, 84.0, 0.0, espejo, WHITE),
        }

        // El borde que empuja desde la izquierda.
        let peligro = Color::new(0.9, 0.2, 0.1, 0.6);
        draw_rectangle(0.0, 0.0, 6.0, ALTO, peligro);
        for k in 0..18 {
            let y = k as f32 * 30.0;
            draw_triangle(
                vec2(0.0, y),
                vec2(16.0, y + 15.0),
                vec2(0.0, y + 30.0),
                peligro,
            );
        }
    }

    fn puntos(&self) -> u32 {
        ((self.lejos - INICIO) / 64.0) as u32
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn jugar(j: &mut Iman, e: Entrada, pasos: usize) {
        for _ in 0..pasos {
            j.paso(&e);
        }
    }

    #[test]
    fn el_iman_baja_la_caja_del_muro_y_sirve_de_escalon() {
        let mut j = Iman::nuevo();
        j.proximo = 1e9; // sin tramos al azar
        // Pegado al muro: la caja le cae encima y se sube saltando desde ella.
        let muro = Rect::new(INICIO + NINO.x, SUELO - 140.0, 200.0, 140.0);
        j.bloques.push(muro);
        j.cajas.push(Caja {
            r: Rect::new(406.0, muro.y - LADO_CAJA, LADO_CAJA, LADO_CAJA),
            v: Vec2::ZERO,
        });
        // Mirando a la izquierda, el imán sale por la espalda hacia el muro.
        let atrae = Entrada {
            izquierda: true,
            a: true,
            ..Default::default()
        };
        for _ in 0..120 {
            if j.cajas[0].r.bottom() < SUELO - 0.5 {
                j.paso(&atrae);
            }
        }
        let caja = j.cajas[0].r;
        assert!(
            (caja.bottom() - SUELO).abs() < 0.5,
            "la caja cae al suelo: {caja:?}"
        );
        assert!(
            caja.right() <= muro.x && caja.right() > muro.x - 8.0,
            "y queda al pie del muro: {caja:?}"
        );
        // Un salto a la caja y otro desde ella al muro.
        for _ in 0..2 {
            jugar(
                &mut j,
                Entrada {
                    derecha: true,
                    b: true,
                    b_pulsado: true,
                    ..Default::default()
                },
                1,
            );
            jugar(
                &mut j,
                Entrada {
                    derecha: true,
                    b: true,
                    ..Default::default()
                },
                60,
            );
        }
        assert!(
            (j.r.bottom() - muro.y).abs() < 0.5 && j.muerto.is_none(),
            "arriba del muro: {:?}",
            j.r
        );
    }

    #[test]
    fn el_iman_hacia_arriba_cuelga_de_la_viga_y_quedarse_quieto_pierde() {
        let mut j = Iman::nuevo();
        j.proximo = 1e9;
        j.vigas.push(Viga {
            x: INICIO - 50.0,
            desde: 0.0,
            hasta: 2000.0,
            vx: 100.0,
        });
        jugar(
            &mut j,
            Entrada {
                arriba: true,
                a: true,
                ..Default::default()
            },
            60,
        );
        assert!(
            (j.r.y - VIGA_Y).abs() < 0.5,
            "colgado bajo la viga: {:?}",
            j.r
        );
        assert!(j.r.x > INICIO + 50.0, "y la viga lo lleva");
        jugar(&mut j, Entrada::default(), 60 * 30);
        assert!(j.muerto.is_some(), "el borde de la cámara lo alcanza");
    }
}
