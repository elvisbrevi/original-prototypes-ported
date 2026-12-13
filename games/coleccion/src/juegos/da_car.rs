// Da Car (2015): un rally Dakar en moto sobre cerros que salen al azar; se acelera con ↑, se
// inclina la moto con ← → y, si el piloto se golpea la cabeza, se pierde. Aquí la pista no termina:
// los cerros son cada vez más altos y seguidos, y desde atrás avanza una tormenta de arena cada vez
// más rápida. Un punto por metro; la carrera acaba con un cabezazo o si la tormenta te alcanza.

use std::f32::consts::PI;

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "da-car",
    titulo: "Da Car",
    anio: 2015,
    ayuda: "↑, Espacio o toca: acelerar · ← →: inclinar la moto (¡cuidado con la cabeza!)",
    color: Color::new(0.78, 0.5, 0.18, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[Boton {
            letra: "B",
            etiqueta: "GAS",
        }],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/da-car.png"),
    nuevo: || Box::new(DaCar::nuevo()),
};

// Celdas del atlas (arte/da-car.json).
const MOTO: usize = 0;
const RUEDA: usize = 1;
const PILOTO: usize = 2;
const CAIDO: usize = 3;
const POLVO: usize = 4;
const ARCO: usize = 5;

/// Altura del llano, donde empieza la moto y cada cuántos píxeles hay un metro.
const BASE: f32 = 450.0;
const INICIO: f32 = 300.0;
const METRO: f32 = 50.0;
/// Radio de las ruedas y distancia entre ellas (las ruedas del sprite de la moto).
const R: f32 = 18.0;
const EJE: f32 = 78.0;
const GRAVEDAD: f32 = 1400.0;
/// Empuje de cada rueda en el suelo y velocidad máxima.
const ACEL: f32 = 520.0;
const VMAX: f32 = 520.0;
/// Inclinación: aceleración y velocidad angular máximas (el original fijaba 200°/s).
const GIRO: f32 = 16.0;
const GIRO_MAX: f32 = 3.5;

/// Un cerro: una loma de coseno centrada en `x`.
struct Cerro {
    x: f32,
    ancho: f32,
    alto: f32,
}

pub struct DaCar {
    /// Rueda trasera y delantera (integración de Verlet: la velocidad es `ruedas - antes`).
    ruedas: [Vec2; 2],
    antes: [Vec2; 2],
    apoyo: [bool; 2],
    giro_ruedas: f32,
    camara: f32,
    /// Lo más lejos que llegó la moto: los puntos.
    lejos: f32,
    /// Frente de la tormenta de arena.
    tormenta: f32,
    cerros: Vec<Cerro>,
    proximo: f32,
    tiempo: f32,
    /// Segundos desde el choque, y el piloto que sale volando (posición y velocidad).
    muerto: Option<f32>,
    piloto: (Vec2, Vec2),
    polvo: Vec<(Vec2, Vec2, f32)>,
}

impl DaCar {
    fn nuevo() -> Self {
        let mut juego = Self {
            ruedas: [Vec2::ZERO; 2],
            antes: [Vec2::ZERO; 2],
            apoyo: [true; 2],
            giro_ruedas: 0.0,
            camara: 0.0,
            lejos: INICIO,
            tormenta: INICIO - 900.0,
            cerros: Vec::new(),
            proximo: INICIO + 700.0,
            tiempo: 0.0,
            muerto: None,
            piloto: (Vec2::ZERO, Vec2::ZERO),
            polvo: Vec::new(),
        };
        for (i, x) in [INICIO - EJE / 2.0, INICIO + EJE / 2.0]
            .into_iter()
            .enumerate()
        {
            juego.ruedas[i] = vec2(x, juego.altura(x) - R);
        }
        juego.antes = juego.ruedas;
        juego
    }

    fn altura(&self, x: f32) -> f32 {
        let mut y = BASE + 14.0 * (x / 260.0).sin();
        for c in &self.cerros {
            let t = (x - c.x) / c.ancho;
            if t.abs() < 1.0 {
                y -= c.alto * (1.0 + (t * PI).cos()) / 2.0;
            }
        }
        y
    }

    fn pendiente(&self, x: f32) -> f32 {
        (self.altura(x + 2.0) - self.altura(x - 2.0)) / 4.0
    }

    /// Saca la rueda del suelo a lo largo de su normal, si lo toca.
    fn apoyar(&self, p: Vec2) -> Option<Vec2> {
        let s = self.pendiente(p.x);
        let largo = (1.0 + s * s).sqrt();
        let dist = (self.altura(p.x) - p.y) / largo;
        (dist < R).then(|| p + vec2(s, -1.0) / largo * (R - dist))
    }

    /// Centro de la moto, su eje (de la rueda trasera a la delantera) y su "arriba".
    fn cuerpo(&self) -> (Vec2, Vec2, Vec2) {
        let eje = (self.ruedas[1] - self.ruedas[0]).normalize();
        let arriba = vec2(eje.y, -eje.x);
        (
            (self.ruedas[0] + self.ruedas[1]) / 2.0 + arriba * 24.0,
            eje,
            arriba,
        )
    }

    fn generar(&mut self) {
        while self.proximo < self.camara + ANCHO + 600.0 {
            // Cada 120 m los cerros crecen y se juntan más.
            let d = ((self.proximo - INICIO) / 6000.0).min(6.0);
            let ancho = rand::gen_range(90.0, 180.0 + 20.0 * d);
            let alto = ancho * rand::gen_range(0.12, (0.25 + 0.04 * d).min(0.45));
            self.cerros.push(Cerro {
                x: self.proximo + ancho,
                ancho,
                alto,
            });
            self.proximo += ancho * rand::gen_range(0.8, 2.0)
                + rand::gen_range(0.0, (500.0 - 70.0 * d).max(40.0));
        }
        let camara = self.camara;
        self.cerros.retain(|c| c.x + c.ancho > camara - 300.0);
    }
}

impl Minijuego for DaCar {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        for (p, v, t) in &mut self.polvo {
            *p += *v * DT;
            *t += DT;
        }
        self.polvo.retain(|(_, _, t)| *t < 0.7);
        let vivo = self.muerto.is_none();
        if let Some(t) = &mut self.muerto {
            *t += DT;
            // El piloto sale volando y rebota en la arena.
            let (mut p, mut v) = self.piloto;
            v.y += GRAVEDAD * DT;
            p += v * DT;
            let suelo = self.altura(p.x) - 14.0;
            if p.y > suelo {
                p.y = suelo;
                v *= vec2(0.6, -0.3);
            }
            self.piloto = (p, v);
        }

        // Verlet: cada rueda sigue con su velocidad y cae.
        for i in 0..2 {
            let v = self.ruedas[i] - self.antes[i];
            self.antes[i] = self.ruedas[i];
            self.ruedas[i] += v + vec2(0.0, GRAVEDAD * DT * DT);
        }
        let (_, eje, arriba) = self.cuerpo();
        let gas = vivo && (e.arriba || e.a || e.b || e.puntero.is_some());
        for i in 0..2 {
            if !self.apoyo[i] {
                continue;
            }
            let tangente = vec2(1.0, self.pendiente(self.ruedas[i].x)).normalize();
            let v = (self.ruedas[i] - self.antes[i]) / DT;
            if gas && v.dot(tangente) < VMAX {
                self.ruedas[i] += tangente * ACEL * DT * DT;
            } else if !gas {
                self.antes[i] = self.ruedas[i] - (self.ruedas[i] - self.antes[i]) * 0.996;
            }
        }
        // Inclinar: las ruedas se empujan en sentidos contrarios, hasta GIRO_MAX.
        let inclinar = if vivo {
            e.izquierda as i32 as f32 - e.derecha as i32 as f32
        } else {
            0.0
        };
        let vel = [0, 1].map(|i| self.ruedas[i] - self.antes[i]);
        let w = (vel[1] - vel[0]).dot(arriba) / (EJE * DT);
        if inclinar * w < GIRO_MAX {
            let k = inclinar * GIRO * EJE / 2.0 * DT * DT;
            self.ruedas[1] += arriba * k;
            self.ruedas[0] -= arriba * k;
        }
        self.giro_ruedas += vel[0].dot(eje) / R;

        self.apoyo = [false; 2];
        for _ in 0..3 {
            let d = self.ruedas[1] - self.ruedas[0];
            let ajuste = d * (0.5 * (d.length() - EJE) / d.length());
            self.ruedas[0] += ajuste;
            self.ruedas[1] -= ajuste;
            for i in 0..2 {
                if let Some(p) = self.apoyar(self.ruedas[i]) {
                    self.ruedas[i] = p;
                    self.apoyo[i] = true;
                }
            }
        }

        let (centro, eje, arriba) = self.cuerpo();
        if gas && self.apoyo[0] && rand::gen_range(0, 4) == 0 {
            let v = vec2(rand::gen_range(-90.0, -30.0), rand::gen_range(-50.0, -10.0));
            self.polvo
                .push((self.ruedas[0] + vec2(-6.0, R - 6.0), v, 0.0));
        }
        self.camara = centro.x - INICIO;
        self.lejos = self.lejos.max(centro.x);
        self.tormenta = (self.tormenta + (110.0 + 1.6 * self.tiempo) * DT).max(centro.x - 1000.0);
        self.generar();

        // Como en el original: la cabeza contra el suelo termina la carrera.
        let cabeza = centro + arriba * 64.0 - eje * 2.0;
        if vivo && (cabeza.y + 9.0 > self.altura(cabeza.x) || centro.x < self.tormenta) {
            self.muerto = Some(0.0);
            self.piloto = (
                centro + arriba * 34.0,
                (vel[0] + vel[1]) / 2.0 / DT + vec2(0.0, -350.0),
            );
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x9fd4f2));
        draw_circle(780.0, 90.0, 46.0, Color::from_hex(0xfff2b0));
        // Dunas lejanas a media velocidad y el terreno, en tiras de 8 px.
        let arena = Color::from_hex(0xe8c58a);
        let tierra = Color::from_hex(0xc68a3a);
        let borde = Color::from_hex(0x9c6424);
        for k in 0..121 {
            let x = k as f32 * 8.0;
            let fondo = (x + self.camara * 0.4) / 150.0;
            let y = 340.0 + 30.0 * fondo.sin() + 18.0 * (fondo * 2.3).cos();
            draw_rectangle(x, y, 8.0, ALTO - y, arena);
            let (y0, y1) = (
                self.altura(self.camara + x),
                self.altura(self.camara + x + 8.0),
            );
            let (a, b) = (vec2(x, y0), vec2(x + 8.0, y1));
            draw_triangle(a, b, vec2(x + 8.0, ALTO), tierra);
            draw_triangle(a, vec2(x + 8.0, ALTO), vec2(x, ALTO), tierra);
            draw_line(a.x, a.y, b.x, b.y, 4.0, borde);
        }
        // Un arco cada 100 m.
        let cien = 100.0 * METRO;
        let primero = ((self.camara - INICIO) / cien).floor() as i32;
        for n in primero.max(1)..primero + 3 {
            let x = INICIO + n as f32 * cien;
            let pie = vec2(x - self.camara, self.altura(x));
            l.sprite(ARCO, pie - vec2(0.0, 62.0), 130.0);
            l.texto(
                &format!("{} m", n * 100),
                pie - vec2(0.0, 140.0),
                22.0,
                BLACK,
            );
        }

        for (p, _, t) in &self.polvo {
            let c = Color::new(1.0, 1.0, 1.0, 0.8 - t);
            l.sprite_ex(
                POLVO,
                *p - vec2(self.camara, 0.0),
                22.0 + t * 50.0,
                *t,
                false,
                c,
            );
        }
        let (centro, eje, arriba) = self.cuerpo();
        let angulo = eje.y.atan2(eje.x);
        let pantalla = |p: Vec2| p - vec2(self.camara, 0.0);
        for rueda in self.ruedas {
            l.sprite_ex(
                RUEDA,
                pantalla(rueda),
                2.0 * R,
                self.giro_ruedas,
                false,
                WHITE,
            );
        }
        l.sprite_ex(MOTO, pantalla(centro), 100.0, angulo, false, WHITE);
        match self.muerto {
            None => l.sprite_ex(
                PILOTO,
                pantalla(centro + arriba * 34.0 - eje * 4.0),
                90.0,
                angulo,
                false,
                WHITE,
            ),
            Some(t) => l.sprite_ex(
                CAIDO,
                pantalla(self.piloto.0),
                90.0,
                angulo + t * 9.0,
                false,
                WHITE,
            ),
        }

        // La tormenta: una pared de arena con nubes de polvo en el frente; antes de verse, oscurece
        // el borde izquierdo.
        let frente = self.tormenta - self.camara;
        let color = Color::new(0.8, 0.62, 0.36, 0.9);
        if frente > 0.0 {
            draw_rectangle(0.0, 0.0, frente, ALTO, color);
            for k in 0..9 {
                let y = k as f32 * 64.0;
                let x = frente + (self.tiempo * 3.0 + k as f32).sin() * 14.0;
                l.sprite_ex(
                    POLVO,
                    vec2(x, y),
                    110.0,
                    self.tiempo + k as f32,
                    k % 2 == 0,
                    color,
                );
            }
        } else if frente > -500.0 {
            draw_rectangle(
                0.0,
                0.0,
                60.0,
                ALTO,
                Color::new(0.8, 0.62, 0.36, 0.6 * (1.0 + frente / 500.0)),
            );
        }
    }

    fn puntos(&self) -> u32 {
        ((self.lejos - INICIO) / METRO) as u32
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.5)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acelerar_avanza_y_quedarse_quieto_pierde() {
        let mut j = DaCar::nuevo();
        let gas = Entrada {
            arriba: true,
            ..Default::default()
        };
        for _ in 0..(4.0 / DT) as u32 {
            j.paso(&gas);
        }
        assert!(
            j.muerto.is_none() && j.puntos() >= 10,
            "{} puntos",
            j.puntos()
        );
        for _ in 0..(60.0 / DT) as u32 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado(), "la tormenta no alcanzó a la moto parada");
    }
}
