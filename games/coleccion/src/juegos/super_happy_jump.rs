// Super Happy Jump (2014): el vaquero corre solo; se salta tocando y se vuelve a saltar en el aire.
// Cada par de cactus deja un hueco con una moneda, que da un punto; tocar un cactus termina la
// carrera. Ya era infinito y aquí juega igual (la misma física, un par cada 2,5 s, el mismo hueco a
// las mismas alturas); lo nuevo es que el vaquero corre un poco más rápido con cada par y que su caja
// es tan ancha como su dibujo (en el original medía 0,38 u, unos 22 px), para que se vea dónde choca.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, WIDE, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "super-happy-jump",
    titulo: "Super Happy Jump",
    artwork: (1, 0),
    unit: "coins",
    hint: "Press Space to jump twice between the cacti",
    touch_hint: "Tap to jump    Tap again for a double jump",
    anio: 2014,
    ayuda: "Press Space to jump, then press again in midair.",
    color: Color::new(0.24, 0.52, 0.55, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: None,
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/super-happy-jump.png"),
    nuevo: || Box::new(SuperHappyJump::nuevo()),
};

// Celdas del atlas (arte/super-happy-jump.json).
const CORRE_A: usize = 0;
const CORRE_B: usize = 1;
const SALTA: usize = 2;
const CAE: usize = 3;
const MONEDA: usize = 4;
const CACTUS: usize = 5;
const CERCA: usize = 6;
const POLVO: usize = 7;
const FLOR: usize = 8;

const SUELO: f32 = 470.0;
const HEROE_X: f32 = 220.0;
/// Medio ancho y medio alto de la caja del vaquero: lo que ocupa su dibujo de LADO_HEROE.
const CAJA: Vec2 = vec2(25.0, 30.0);
/// El vaquero ocupa 102×124 de su celda de 128: a este lado mide justo la caja.
const LADO_HEROE: f32 = 62.0;
/// Píxeles por unidad de Unity: la caja del vaquero mide 1,03 unidades en el original.
const U: f32 = 58.0;
/// Gravedad 9,81 × 1,5 (gravityScale) y el salto de jumpForce 400 en un paso de 0,02 s: 8 u/s.
const GRAVEDAD: f32 = 9.81 * 1.5 * U;
const SALTO: f32 = 8.0 * U;
/// maxSpeed 8, y hasta 1,5 veces eso.
const VELOCIDAD: f32 = 8.0 * U;
const VELOCIDAD_MAX: f32 = 1.5 * VELOCIDAD;
/// Un par cada 2,5 s (Spawn: spawnMin = spawnMax = 2,5).
const CADA: f32 = 2.5;
/// El hueco entre los dos cactus del prefab «muro»: 2 unidades.
const HUECO: f32 = 2.0 * U;
/// Altura del centro del hueco sobre el suelo: yMin y yMax de Spawn más 4, desde el suelo (-1,85).
const ALTURA_HUECO: [f32; 2] = [2.45 * U, 4.85 * U];
const ANCHO_CACTUS: f32 = 56.0;

struct Par {
    x: f32,
    /// Centro y alto del hueco entre los dos cactus.
    hueco: f32,
    alto: f32,
    moneda: bool,
}

pub struct SuperHappyJump {
    /// Distancia recorrida: la cámara.
    x: f32,
    y: f32,
    vy: f32,
    en_suelo: bool,
    doble_salto: bool,
    velocidad: f32,
    pares: Vec<Par>,
    proximo: f32,
    puntos: u32,
    tiempo: f32,
    /// Segundos desde que chocó.
    muerto: Option<f32>,
    polvo: Vec<(Vec2, f32)>,
}

impl SuperHappyJump {
    fn nuevo() -> Self {
        Self {
            x: 0.0,
            y: SUELO - CAJA.y,
            vy: 0.0,
            en_suelo: true,
            doble_salto: true,
            velocidad: VELOCIDAD,
            pares: Vec::new(),
            // 1,5 s más de carrera antes del primer par.
            proximo: ANCHO + 1.5 * VELOCIDAD,
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
            polvo: Vec::new(),
        }
    }

    /// Los dos cactus de un par, en coordenadas de pantalla.
    fn cactus(&self, par: &Par) -> [Rect; 2] {
        let x = par.x - self.x - ANCHO_CACTUS / 2.0;
        let arriba = par.hueco - par.alto / 2.0;
        let abajo = par.hueco + par.alto / 2.0;
        [
            Rect::new(x, -40.0, ANCHO_CACTUS, arriba + 40.0),
            Rect::new(x, abajo, ANCHO_CACTUS, SUELO - abajo),
        ]
    }
}

impl Minijuego for SuperHappyJump {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        self.polvo.retain_mut(|(_, t)| {
            *t += DT;
            *t < 0.4
        });
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.vy += GRAVEDAD * DT;
            self.y += self.vy * DT;
            return;
        }

        if e.accion() && (self.en_suelo || self.doble_salto) {
            if !self.en_suelo {
                self.doble_salto = false;
                sonar("doble_salto");
            } else {
                sonar("salto");
            }
            self.vy = -SALTO;
            self.en_suelo = false;
            self.polvo.push((vec2(HEROE_X, self.y + CAJA.y), 0.0));
        }
        self.vy += GRAVEDAD * DT;
        self.y += self.vy * DT;
        if self.y + CAJA.y >= SUELO {
            self.y = SUELO - CAJA.y;
            self.vy = 0.0;
            self.en_suelo = true;
            self.doble_salto = true;
        }
        if self.y < CAJA.y {
            self.y = CAJA.y;
            self.vy = self.vy.max(0.0);
        }
        self.x += self.velocidad * DT;

        // Un par cada 2,5 s como en el original, cada vez un poco más rápido.
        if self.x + ANCHO + 100.0 > self.proximo {
            self.pares.push(Par {
                x: self.proximo,
                hueco: SUELO - rand::gen_range(ALTURA_HUECO[0], ALTURA_HUECO[1]),
                alto: HUECO,
                moneda: true,
            });
            self.velocidad = (self.velocidad * 1.01).min(VELOCIDAD_MAX);
            self.proximo += self.velocidad * CADA;
        }
        self.pares.retain(|p| p.x - self.x > -ANCHO_CACTUS);

        let heroe = Rect::new(
            HEROE_X - CAJA.x,
            self.y - CAJA.y,
            CAJA.x * 2.0,
            CAJA.y * 2.0,
        );
        let mut choca = false;
        for i in 0..self.pares.len() {
            choca |= self
                .cactus(&self.pares[i])
                .iter()
                .any(|c| c.overlaps(&heroe));
            let par = &mut self.pares[i];
            if par.moneda && vec2(par.x - self.x, par.hueco).distance(vec2(HEROE_X, self.y)) < 44.0
            {
                par.moneda = false;
                self.puntos += 1;
                sonar("moneda");
            }
        }
        if choca {
            self.muerto = Some(0.0);
            self.vy = -600.0;
            sonar("choque");
        }
    }

    fn portrait_view(&self, aspect: f32) -> Option<(usize, Rect)> {
        let w = (680. * aspect).max(460.);
        let h = w / aspect;
        let view = Rect::new(HEROE_X - 0.17 * w, SUELO - 0.82 * h, w, h);
        Some((0, view))
    }

    fn dibujar(&self, l: &Lienzo) {
        l.landscape(self.x);
        self.dibujar_vertical(l, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        for k in 0..8 {
            let n = (self.x * 0.5 / 160.0) as i32 + k;
            let x = n as f32 * 160.0 - self.x * 0.5;
            if n % 3 != 0 {
                l.sprite_ex(
                    CACTUS,
                    vec2(x, SUELO - 40.0),
                    80.0,
                    0.0,
                    n % 2 == 0,
                    Color::new(0.75, 0.9, 0.85, 1.0),
                );
            }
        }
        for k in 0..26 {
            let x = k as f32 * 40.0 - self.x % 40.0;
            l.sprite(CERCA, vec2(x, SUELO - 18.0), 40.0);
        }
        l.surface_in(
            Rect::new(-self.x, SUELO, ANCHO + self.x, view.bottom() - SUELO),
            3,
            view,
        );
        draw_rectangle(0.0, SUELO, ANCHO, 8.0, Color::from_hex(0xc9a43c));
        for k in 0..6 {
            let n = (self.x / 230.0) as i32 + k;
            l.sprite(
                FLOR,
                vec2(n as f32 * 230.0 - self.x + 60.0, SUELO + 30.0),
                26.0,
            );
        }

        for par in &self.pares {
            // Show the next gap as soon as it is visible on desktop. The marker
            // stays at the true gap height until the obstacle reaches the edge.
            let x = par.x - self.x;
            if view != WIDE && x - ANCHO_CACTUS * 0.5 > view.right() && x <= ANCHO {
                let tip = vec2(view.right() - 6., par.hueco);
                let center = tip - vec2(34., 0.);
                draw_circle(center.x, center.y, 24., crate::ui::INK);
                draw_triangle(
                    tip,
                    tip - vec2(14., 11.),
                    tip - vec2(14., -11.),
                    crate::ui::INK,
                );
                l.sprite(MONEDA, center, 38.);
                continue;
            }
            for (i, mut c) in self.cactus(par).into_iter().enumerate() {
                if i == 0 && view.y < c.y {
                    c.h += c.y - view.y;
                    c.y = view.y;
                }
                let punta = if i == 0 { c.bottom() - 6.0 } else { c.y };
                draw_rectangle(c.x, c.y, c.w, c.h, Color::from_hex(0x2f7d32));
                draw_rectangle(c.x + 10.0, c.y, 8.0, c.h, Color::from_hex(0x4caf50));
                draw_rectangle(c.x + 34.0, c.y, 5.0, c.h, Color::from_hex(0x1f5e22));
                draw_rectangle(c.x, punta, c.w, 6.0, Color::from_hex(0x1f5e22));
            }
            if par.moneda {
                let salto = (self.tiempo * 5.0 + par.x).sin() * 4.0;
                l.sprite(MONEDA, vec2(par.x - self.x, par.hueco + salto), 44.0);
            }
        }

        for (p, t) in &self.polvo {
            let c = Color::new(1.0, 1.0, 1.0, 1.0 - t / 0.4);
            l.sprite_ex(
                POLVO,
                *p - vec2(self.velocidad * t, 0.0),
                30.0 + t * 60.0,
                0.0,
                false,
                c,
            );
        }
        let centro = vec2(HEROE_X, self.y);
        match self.muerto {
            Some(t) => l.sprite_ex(CAE, centro, LADO_HEROE, t * 8.0, false, WHITE),
            None if !self.en_suelo => l.sprite(SALTA, centro, LADO_HEROE),
            None => {
                let paso = (self.tiempo * 8.0) as i32 % 2;
                l.sprite(
                    if paso == 0 { CORRE_A } else { CORRE_B },
                    centro,
                    LADO_HEROE,
                );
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_huecos_son_los_del_original_y_se_alcanzan() {
        let mut j = SuperHappyJump::nuevo();
        let mut antes: Option<f32> = None;
        for _ in 0..60 * 20 {
            j.paso(&Entrada::default());
            j.muerto = None;
            if let Some(p) = j.pares.last() {
                let altura = SUELO - p.hueco;
                assert!(p.alto == HUECO && (ALTURA_HUECO[0]..=ALTURA_HUECO[1]).contains(&altura));
                if antes.is_some_and(|x| x != p.x) {
                    // Entre un par y el siguiente pasan 2,5 s a la velocidad del momento.
                    let d = p.x - antes.unwrap();
                    assert!((d / j.velocidad - CADA).abs() < 0.05, "{d}");
                }
                antes = Some(p.x);
            }
        }
        // Un salto llega al hueco más bajo sin tocar su cactus de arriba; con el doble salto se
        // llega al más alto.
        let salto = SALTO * SALTO / (2.0 * GRAVEDAD);
        let alto = CAJA.y * 2.0;
        assert!(salto > ALTURA_HUECO[0] - HUECO / 2.0);
        assert!(salto + alto < ALTURA_HUECO[0] + HUECO / 2.0);
        assert!(2.0 * salto > ALTURA_HUECO[1] - HUECO / 2.0);
        // Con la caja ancha aún se cruza un par a la velocidad más lenta: lo que cae alrededor de la
        // cima del salto mientras atraviesa el cactus cabe en el hueco que le sobra.
        let t = (ANCHO_CACTUS + 2.0 * CAJA.x) / VELOCIDAD;
        assert!(GRAVEDAD * t * t / 8.0 < HUECO - alto);
    }
}
