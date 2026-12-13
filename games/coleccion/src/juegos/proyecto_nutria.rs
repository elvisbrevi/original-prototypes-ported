// Proyecto Nutria (2009): un coipo y un pollo cruzaban un nivel de rocas, recogían cajas con
// pistolas láser y se disparaban; al que recibía un disparo lo lanzaba hacia arriba, girando y en
// rojo. Sin fin: el coipo contra pollos que caen sin parar sobre las mismas rocas. Corre con
// inercia y resbala, salta más alto mientras se mantiene el botón y dispara con las balas de las
// cajas (10 por caja). Cada pollo derribado es un punto; caen más seguido, más rápido y cada vez
// más vienen armados. Tres toques de pollo o de su láser terminan la partida.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "proyecto-nutria",
    titulo: "Proyecto Nutria",
    anio: 2009,
    ayuda: "←/→: correr · ↑ o X: saltar (mantén: más alto) · ↓: bajar de la roca · Z: disparar",
    color: Color::new(0.29, 0.47, 0.78, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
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
    atlas: include_bytes!("../../assets/proyecto-nutria.png"),
    nuevo: || Box::new(ProyectoNutria::nuevo()),
};

// Celdas del atlas (arte/proyecto-nutria.json).
const PARADO: usize = 0;
const CORRE_A: usize = 1;
const CORRE_B: usize = 2;
const SALTA: usize = 3;
const BOLA: usize = 4;
const POLLO_A: usize = 5;
const POLLO_B: usize = 6;
const PISTOLA: usize = 7;
const LASER: usize = 8;
const CAJA_ARMAS: usize = 9;
const HOJA: usize = 10;

const SUELO: f32 = 500.0;
/// Rocas de un solo sentido: se atraviesan saltando y se pisan desde arriba.
const ROCAS: [Rect; 6] = [
    Rect::new(70.0, 400.0, 260.0, 26.0),
    Rect::new(630.0, 400.0, 260.0, 26.0),
    Rect::new(330.0, 300.0, 300.0, 26.0),
    Rect::new(60.0, 200.0, 240.0, 26.0),
    Rect::new(660.0, 200.0, 240.0, 26.0),
    Rect::new(350.0, 105.0, 260.0, 26.0),
];
/// Medio ancho y medio alto de la caja de un personaje (coipo o pollo).
const CAJA: Vec2 = vec2(16.0, 26.0);
const GRAVEDAD: f32 = 2100.0;
/// Mientras se mantiene el salto y sube, la gravedad pesa la mitad.
const GRAVEDAD_SUBIENDO: f32 = 1000.0;
const SALTO: f32 = 620.0;
const ACELERACION: f32 = 900.0;
const FRENO: f32 = 1100.0;
const VELOCIDAD_MAXIMA: f32 = 340.0;
const VIDAS: u32 = 3;
/// Los pollos son el mismo roedor con pico: un tinte rojizo los distingue del coipo.
const TINTE_POLLO: Color = Color::new(1.0, 0.78, 0.62, 1.0);
const INVULNERABLE: f32 = 1.5;

struct Pollo {
    pos: Vec2,
    vx: f32,
    vy: f32,
    armado: bool,
    recarga: f32,
    /// Segundos desde que le dio un láser: sale despedido girando, en rojo.
    golpe: Option<f32>,
}

struct Laser {
    pos: Vec2,
    vx: f32,
    del_pollo: bool,
}

pub struct ProyectoNutria {
    pos: Vec2,
    vx: f32,
    vy: f32,
    /// 1 si mira a la derecha, -1 a la izquierda.
    mira: f32,
    en_suelo: bool,
    vidas: u32,
    invulnerable: f32,
    balas: u32,
    pollos: Vec<Pollo>,
    lasers: Vec<Laser>,
    caja: Option<Vec2>,
    proxima_caja: f32,
    proximo_pollo: f32,
    puntos: u32,
    tiempo: f32,
    /// Segundos desde que perdió la última vida.
    muerto: Option<f32>,
}

fn caja(pos: Vec2) -> Rect {
    Rect::new(pos.x - CAJA.x, pos.y - CAJA.y, CAJA.x * 2.0, CAJA.y * 2.0)
}

/// Cae con gravedad `g` y se posa en el suelo o en una roca al cruzarla desde arriba; dice si pisa.
fn caer(pos: &mut Vec2, vy: &mut f32, g: f32) -> bool {
    let pies_antes = pos.y + CAJA.y;
    *vy += g * DT;
    pos.y += *vy * DT;
    if *vy < 0.0 {
        return false;
    }
    let pies = pos.y + CAJA.y;
    let pisa = ROCAS
        .iter()
        .find(|r| (r.x..r.right()).contains(&pos.x) && pies_antes <= r.y && pies >= r.y)
        .map_or(SUELO, |r| r.y);
    if pies < pisa {
        return false;
    }
    pos.y = pisa - CAJA.y;
    *vy = 0.0;
    true
}

impl ProyectoNutria {
    fn nuevo() -> Self {
        Self {
            pos: vec2(ANCHO / 2.0, SUELO - CAJA.y),
            vx: 0.0,
            vy: 0.0,
            mira: 1.0,
            en_suelo: true,
            vidas: VIDAS,
            invulnerable: 0.0,
            balas: 10,
            pollos: Vec::new(),
            lasers: Vec::new(),
            caja: None,
            proxima_caja: 1.0,
            proximo_pollo: 1.0,
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
        }
    }

    /// Una caja sobre el suelo o una roca al azar, lejos del coipo.
    fn poner_caja(&mut self) {
        for _ in 0..20 {
            let r = match rand::gen_range(0, ROCAS.len() + 1) {
                i if i < ROCAS.len() => ROCAS[i],
                _ => Rect::new(40.0, SUELO, ANCHO - 80.0, 0.0),
            };
            let c = vec2(rand::gen_range(r.x + 24.0, r.right() - 24.0), r.y - 20.0);
            if c.distance(self.pos) > 200.0 {
                self.caja = Some(c);
                return;
            }
        }
    }

    fn herir(&mut self) {
        self.vidas -= 1;
        self.invulnerable = INVULNERABLE;
        self.vy = -450.0;
        if self.vidas == 0 {
            self.muerto = Some(0.0);
            self.vy = -650.0;
        }
    }
}

impl Minijuego for ProyectoNutria {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.vy += GRAVEDAD * DT;
            self.pos.y += self.vy * DT;
            return;
        }
        self.invulnerable = (self.invulnerable - DT).max(0.0);

        // Acelera hasta el tope y resbala al soltar, como el original.
        let quiere = e.derecha as i32 - e.izquierda as i32;
        if quiere != 0 {
            self.mira = quiere as f32;
            self.vx =
                (self.vx + self.mira * ACELERACION * DT).clamp(-VELOCIDAD_MAXIMA, VELOCIDAD_MAXIMA);
        } else {
            self.vx -= self.vx.signum() * (FRENO * DT).min(self.vx.abs());
        }
        self.pos.x += self.vx * DT;
        if self.pos.x < CAJA.x || self.pos.x > ANCHO - CAJA.x {
            self.pos.x = self.pos.x.clamp(CAJA.x, ANCHO - CAJA.x);
            self.vx = 0.0;
        }
        if (e.b_pulsado || e.arriba) && self.en_suelo {
            self.vy = -SALTO;
        } else if e.abajo && self.en_suelo && self.pos.y + CAJA.y < SUELO {
            // Hundido unos píxeles en la roca ya no la pisa: cae a la de abajo.
            self.pos.y += 4.0;
        }
        let g = if (e.b || e.arriba) && self.vy < 0.0 {
            GRAVEDAD_SUBIENDO
        } else {
            GRAVEDAD
        };
        self.en_suelo = caer(&mut self.pos, &mut self.vy, g);

        if e.a_pulsado && self.balas > 0 {
            self.balas -= 1;
            self.lasers.push(Laser {
                pos: self.pos + vec2(self.mira * 40.0, 4.0),
                vx: self.mira * 850.0,
                del_pollo: false,
            });
        }

        match self.caja {
            Some(c) if c.distance(self.pos) < 44.0 => {
                self.balas = (self.balas + 10).min(30);
                self.caja = None;
                self.proxima_caja = 2.0;
            }
            None => {
                self.proxima_caja -= DT;
                if self.proxima_caja <= 0.0 {
                    self.poner_caja();
                }
            }
            _ => {}
        }

        // Los pollos caen por la mitad de la pantalla donde no está el coipo; cada punto los
        // hace caer más seguido, más rápido y más a menudo armados.
        let n = self.puntos as f32;
        self.proximo_pollo -= DT;
        let vivos = self.pollos.iter().filter(|p| p.golpe.is_none()).count();
        if self.proximo_pollo <= 0.0 && vivos < (3 + self.puntos as usize / 4).min(9) {
            let x = if self.pos.x < ANCHO / 2.0 {
                rand::gen_range(ANCHO / 2.0, ANCHO - 60.0)
            } else {
                rand::gen_range(60.0, ANCHO / 2.0)
            };
            let velocidad = (70.0 + 4.0 * n).min(230.0) * rand::gen_range(0.8, 1.2);
            self.pollos.push(Pollo {
                pos: vec2(x, -40.0),
                vx: if rand::gen_range(0, 2) == 0 {
                    velocidad
                } else {
                    -velocidad
                },
                vy: 0.0,
                armado: rand::gen_range(0.0, 1.0) < ((n - 5.0) * 0.04).clamp(0.0, 0.5),
                recarga: 1.5,
                golpe: None,
            });
            self.proximo_pollo = (2.4 - 0.05 * n).max(0.8);
        }

        let coipo = caja(self.pos);
        let vulnerable = self.invulnerable <= 0.0;
        let mut herido = false;
        for p in &mut self.pollos {
            if let Some(t) = &mut p.golpe {
                *t += DT;
                p.vy += GRAVEDAD * DT;
                p.pos += vec2(p.vx, p.vy) * DT;
                continue;
            }
            p.pos.x += p.vx * DT;
            if p.pos.x < CAJA.x || p.pos.x > ANCHO - CAJA.x {
                p.vx = -p.vx;
                p.pos.x = p.pos.x.clamp(CAJA.x, ANCHO - CAJA.x);
            }
            // De vez en cuando saltan (siempre el salto largo) para volver a subir a las rocas.
            let g = if p.vy < 0.0 {
                GRAVEDAD_SUBIENDO
            } else {
                GRAVEDAD
            };
            if caer(&mut p.pos, &mut p.vy, g) && rand::gen_range(0.0, 1.0) < 0.6 * DT {
                p.vy = -SALTO;
            }
            // Un pollo armado se da vuelta y dispara cuando el coipo está a su altura.
            p.recarga -= DT;
            if p.armado && p.recarga <= 0.0 && (p.pos.y - self.pos.y).abs() < 30.0 {
                let dir = (self.pos.x - p.pos.x).signum();
                p.vx = p.vx.abs() * dir;
                self.lasers.push(Laser {
                    pos: p.pos + vec2(dir * 40.0, 4.0),
                    vx: dir * 420.0,
                    del_pollo: true,
                });
                p.recarga = 2.5;
            }
            herido |= vulnerable && caja(p.pos).overlaps(&coipo);
        }

        let pollos = &mut self.pollos;
        let puntos = &mut self.puntos;
        self.lasers.retain_mut(|l| {
            l.pos.x += l.vx * DT;
            let rayo = Rect::new(l.pos.x - 15.0, l.pos.y - 3.0, 30.0, 6.0);
            if l.del_pollo {
                if vulnerable && rayo.overlaps(&coipo) {
                    herido = true;
                    return false;
                }
            } else if let Some(p) = pollos
                .iter_mut()
                .find(|p| p.golpe.is_none() && caja(p.pos).overlaps(&rayo))
            {
                p.golpe = Some(0.0);
                p.vy = -520.0;
                p.vx = l.vx.signum() * 150.0;
                *puntos += 1;
                return false;
            }
            (-60.0..ANCHO + 60.0).contains(&l.pos.x)
        });
        self.pollos.retain(|p| p.pos.y < ALTO + 80.0);
        if herido {
            self.herir();
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x4a86d8));
        for k in 0..4 {
            let x = (k as f32 * 290.0 + self.tiempo * 12.0) % 1240.0 - 140.0;
            let y = 70.0 + (k % 2) as f32 * 60.0;
            for (dx, r) in [(0.0, 34.0), (40.0, 46.0), (84.0, 30.0)] {
                draw_circle(x + dx, y, r, Color::new(1.0, 1.0, 1.0, 0.85));
            }
        }
        draw_triangle(
            vec2(-80.0, 460.0),
            vec2(220.0, 230.0),
            vec2(520.0, 460.0),
            Color::from_hex(0x2c4fa0),
        );
        draw_triangle(
            vec2(400.0, 460.0),
            vec2(720.0, 270.0),
            vec2(1040.0, 460.0),
            Color::from_hex(0x3a62b8),
        );
        draw_rectangle(0.0, 430.0, ANCHO, ALTO - 430.0, Color::from_hex(0xc9d84a));
        for k in 0..6 {
            let t = self.tiempo + k as f32 * 3.7;
            let p = vec2(
                (k as f32 * 173.0 + t * 45.0) % 1000.0 - 20.0,
                (k as f32 * 97.0 + t * 28.0) % 600.0 - 30.0,
            );
            l.sprite_ex(HOJA, p, 22.0, t * 2.0, k % 2 == 0, WHITE);
        }

        // Rocas planas: gris pardo con piedras más claras y musgo encima.
        for r in ROCAS
            .iter()
            .chain([&Rect::new(0.0, SUELO, ANCHO, ALTO - SUELO)])
        {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(0x4f483d));
            for i in 0..(r.w / 30.0) as i32 {
                let x = r.x + 15.0 + i as f32 * 30.0;
                draw_circle(
                    x,
                    r.y + 15.0 + (i % 2) as f32 * 4.0,
                    9.0,
                    Color::from_hex(0x857b68),
                );
            }
            draw_rectangle(r.x, r.y, r.w, 5.0, Color::from_hex(0x6c9a2e));
        }

        if let Some(c) = self.caja {
            l.sprite(
                CAJA_ARMAS,
                c + vec2(0.0, (self.tiempo * 4.0).sin() * 2.0),
                40.0,
            );
        }
        for p in &self.pollos {
            let espejo = p.vx < 0.0;
            if let Some(t) = p.golpe {
                l.sprite_ex(
                    POLLO_A,
                    p.pos,
                    72.0,
                    t * 12.0,
                    espejo,
                    Color::new(1.0, 0.3, 0.3, 1.0),
                );
                continue;
            }
            let paso = if (self.tiempo * 8.0 + p.pos.x * 0.01) as i32 % 2 == 0 {
                POLLO_A
            } else {
                POLLO_B
            };
            l.sprite_ex(paso, p.pos - vec2(0.0, 4.0), 72.0, 0.0, espejo, TINTE_POLLO);
            if p.armado {
                let dir = if espejo { -1.0 } else { 1.0 };
                l.sprite_ex(
                    PISTOLA,
                    p.pos + vec2(dir * 26.0, 8.0),
                    34.0,
                    0.0,
                    espejo,
                    WHITE,
                );
            }
        }
        for laser in &self.lasers {
            let color = if laser.del_pollo {
                Color::new(1.0, 1.0, 0.4, 1.0)
            } else {
                WHITE
            };
            l.sprite_ex(LASER, laser.pos, 44.0, 0.0, laser.vx < 0.0, color);
        }

        let centro = self.pos - vec2(0.0, 4.0);
        let espejo = self.mira < 0.0;
        let parpadea = self.invulnerable > 0.0 && (self.tiempo * 14.0) as i32 % 2 == 0;
        match self.muerto {
            Some(t) => l.sprite_ex(
                BOLA,
                centro,
                72.0,
                t * 10.0,
                espejo,
                Color::new(1.0, 0.3, 0.3, 1.0),
            ),
            // Recién golpeado sale despedido hecho una bola, girando y en rojo.
            None if self.invulnerable > INVULNERABLE - 0.5 => {
                l.sprite_ex(
                    BOLA,
                    centro,
                    72.0,
                    self.tiempo * 12.0 * self.mira,
                    espejo,
                    Color::new(1.0, 0.3, 0.3, 1.0),
                );
            }
            None if parpadea => {}
            None => {
                let cuadro = if !self.en_suelo {
                    SALTA
                } else if self.vx.abs() > 30.0 {
                    if (self.tiempo * 10.0) as i32 % 2 == 0 {
                        CORRE_A
                    } else {
                        CORRE_B
                    }
                } else {
                    PARADO
                };
                l.sprite_ex(cuadro, centro, 72.0, 0.0, espejo, WHITE);
                if self.balas > 0 {
                    l.sprite_ex(
                        PISTOLA,
                        self.pos + vec2(self.mira * 26.0, 8.0),
                        34.0,
                        0.0,
                        espejo,
                        WHITE,
                    );
                }
            }
        }

        // Vidas en la barra roja del original y balas con la pistola, arriba en las esquinas.
        draw_rectangle(20.0, 18.0, 156.0, 22.0, Color::new(0.0, 0.0, 0.0, 0.4));
        for i in 0..self.vidas {
            draw_rectangle(
                24.0 + i as f32 * 50.0,
                22.0,
                48.0,
                14.0,
                Color::from_hex(0xe02020),
            );
        }
        l.sprite(PISTOLA, vec2(ANCHO - 90.0, 30.0), 40.0);
        let color = if self.balas == 0 && (self.tiempo * 4.0) as i32 % 2 == 0 {
            RED
        } else {
            WHITE
        };
        l.texto(
            &self.balas.to_string(),
            vec2(ANCHO - 46.0, 30.0),
            28.0,
            color,
        );
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.2)
    }
}
