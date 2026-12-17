// The museum keeps the original jump height at a gentler pace.
// The cowboy can jump once in the air, and earns a point for each coin.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, Tile, WIDE, sonar};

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
    outlined: &[0, 1, SALTA, CAE, MONEDA, 9, 10],
    atlas: include_bytes!("../../assets/super-happy-jump.png"),
    nuevo: || Box::new(SuperHappyJump::nuevo()),
};

// Sprite slots in assets/super-happy-jump.png.
const RUN: [usize; 4] = [0, 9, 1, 10];
const SALTA: usize = 2;
const CAE: usize = 3;
const MONEDA: usize = 4;
const CACTUS: usize = 5;
const CERCA: usize = 6;
const POLVO: usize = 7;
const FLOR: usize = 8;
const CACTUS_TOP: usize = 11;
const CACTUS_STEM: usize = 12;
const CACTUS_BOTTOM: usize = 13;

const SUELO: f32 = 470.0;
const HEROE_X: f32 = 220.0;
/// Medio ancho y medio alto de la caja del vaquero: lo que ocupa su dibujo de LADO_HEROE.
const CAJA: Vec2 = vec2(25.0, 30.0);
/// Keep the cowboy’s boots at ground level in each running pose.
const LADO_HEROE: f32 = 62.0;
/// Píxeles por unidad de Unity: la caja del vaquero mide 1,03 unidades en el original.
const U: f32 = 58.0;
// Scale the whole arc together. Slowing only the obstacles would leave
// the cowboy falling into the lower cactus while crossing a gap.
const PACE: f32 = 0.72;
const GRAVEDAD: f32 = 9.81 * 1.5 * U * PACE * PACE;
const SALTO: f32 = 8.0 * U * PACE;
// Keep a constant 2.4 seconds per portrait screen, even on long runs.
const PHONE_WIDTH: f32 = 480.;
const VELOCIDAD: f32 = PHONE_WIDTH / 2.4;
// Allow the same number of jumps between pairs.
const CADA: f32 = 2.5 / PACE;
// A slower crossing needs a little more room above and below the arc.
const HUECO: f32 = 136.;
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
        self.tiempo += DT * PACE;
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
        self.x += VELOCIDAD * DT;

        if self.x + ANCHO + 100.0 > self.proximo {
            self.pares.push(Par {
                x: self.proximo,
                hueco: SUELO - rand::gen_range(ALTURA_HUECO[0], ALTURA_HUECO[1]),
                alto: HUECO,
                moneda: true,
            });
            self.proximo += VELOCIDAD * CADA;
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
            self.vy = -600.0 * PACE;
            sonar("choque");
        }
    }

    fn portrait_view(&self, aspect: f32) -> Option<(usize, Rect)> {
        let w = (680. * aspect).max(PHONE_WIDTH);
        let h = w / aspect;
        let view = Rect::new(HEROE_X - 0.17 * w, SUELO - 0.82 * h, w, h);
        Some((0, view))
    }

    fn dibujar(&self, l: &Lienzo) {
        l.landscape(self.x);
        self.dibujar_vertical(l, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        // Keep the warm canyon in the distance. Only the solid columns are vivid green.
        draw_rectangle(
            view.x,
            view.y,
            view.w,
            view.h,
            Color::new(0.73, 0.91, 1., 0.27),
        );
        for k in 0..8 {
            let n = (self.x * 0.5 / 160.0) as i32 + k;
            let x = n as f32 * 160.0 - self.x * 0.5;
            if n % 3 != 0 {
                l.sprite_ex(
                    CACTUS,
                    vec2(x, SUELO - 26.),
                    58.,
                    0.0,
                    n % 2 == 0,
                    Color::new(0.52, 0.76, 0.92, 0.48),
                );
            }
        }
        for k in 0..26 {
            let x = k as f32 * 40.0 - self.x % 40.0;
            l.sprite_ex(
                CERCA,
                vec2(x, SUELO - 14.),
                40.,
                0.,
                false,
                Color::new(0.76, 0.66, 0.75, 0.43),
            );
        }
        l.surface_in(
            Rect::new(-self.x, SUELO, ANCHO + self.x, view.bottom() - SUELO),
            3,
            view,
        );
        l.tile_in(
            Rect::new(-self.x, SUELO, ANCHO + self.x, 14.),
            Tile::Canyon,
            view,
        );
        draw_rectangle(
            0.,
            SUELO + 12.,
            ANCHO,
            view.bottom() - SUELO - 12.,
            Color::new(0.19, 0.08, 0.26, 0.32),
        );
        draw_rectangle(0., SUELO, ANCHO, 4., Color::from_hex(0xffdf94));
        draw_rectangle(0., SUELO + 12., ANCHO, 2., Color::from_hex(0x793d38));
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
                if !view.overlaps(&c) {
                    continue;
                }
                // Keep the cap flush with the gap. Stretch only the repeating stem.
                let cap = 34_f32.min(c.h);
                let (slot, tip, stem) = if i == 0 {
                    (CACTUS_BOTTOM, c.bottom() - cap, c.y)
                } else {
                    (CACTUS_TOP, c.y, c.y + cap)
                };
                let pieces = ((c.h - cap) / 66.).round().max(1.) as usize;
                let h = (c.h - cap) / pieces as f32;
                for k in 0..pieces {
                    l.prop(CACTUS_STEM, Rect::new(c.x, stem + k as f32 * h, c.w, h));
                }
                l.prop(slot, Rect::new(c.x, tip, c.w, cap));
            }
            if par.moneda {
                let salto = (self.tiempo * 5.0 + par.x).sin() * 4.0;
                let coin = vec2(x, par.hueco + salto);
                draw_circle(
                    coin.x,
                    coin.y,
                    27. + salto * 0.4,
                    Color::new(1., 0.99, 0.68, 0.34),
                );
                l.sprite(MONEDA, coin, 44.0);
            }
        }

        for (p, t) in &self.polvo {
            let c = Color::new(1.0, 1.0, 1.0, 1.0 - t / 0.4);
            l.sprite_ex(
                POLVO,
                *p - vec2(VELOCIDAD * t, 0.0),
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
                let paso = (self.x / 24.) as usize % RUN.len();
                l.sprite(RUN[paso], centro, LADO_HEROE);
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
    fn the_opening_run_leaves_time_to_react() {
        let mut game = SuperHappyJump::nuevo();
        for _ in 0..60 {
            game.paso(&Entrada::default());
        }
        assert!((game.x - 200.).abs() < 1.);
        let (_, view) = game.portrait_view(0.45).unwrap();
        let approach = view.right() - HEROE_X - CAJA.x;
        assert!(approach / VELOCIDAD > 1.8);
        assert!(view.w / VELOCIDAD >= 2.4);
    }

    #[test]
    fn single_and_double_jumps_clear_the_extreme_gaps() {
        for (height, extra) in [(ALTURA_HUECO[0], 0), (ALTURA_HUECO[1], 45)] {
            let mut game = SuperHappyJump::nuevo();
            game.proximo = f32::INFINITY;
            game.pares.push(Par {
                x: HEROE_X + (45 + extra) as f32 * DT * VELOCIDAD,
                hueco: SUELO - height,
                alto: HUECO,
                moneda: true,
            });
            for tick in 0..135 {
                game.paso(&Entrada {
                    toque: tick == 0 || tick == extra,
                    ..Entrada::default()
                });
                assert!(game.muerto.is_none(), "{height} at {tick}");
            }
            assert_eq!(game.puntos(), 1);
        }
    }

    #[test]
    fn los_huecos_se_alcanzan() {
        let mut j = SuperHappyJump::nuevo();
        let mut antes: Option<f32> = None;
        for _ in 0..60 * 20 {
            j.paso(&Entrada::default());
            j.muerto = None;
            if let Some(p) = j.pares.last() {
                let altura = SUELO - p.hueco;
                assert!(p.alto == HUECO && (ALTURA_HUECO[0]..=ALTURA_HUECO[1]).contains(&altura));
                if antes.is_some_and(|x| x != p.x) {
                    let d = p.x - antes.unwrap();
                    assert!((d / VELOCIDAD - CADA).abs() < 0.05, "{d}");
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
