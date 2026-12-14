// The Meaning of Christmas (2011): un juego para móviles sobre el consumismo. Caen regalos sobre una
// noche con luna y desde abajo sube una montaña de dinero: cada regalo que llega sin quemar la hace
// crecer. Para quemar regalos hay que tocar tres a la misma altura: el primero se detiene y enciende
// una franja de fuego, los otros dos hay que tocarlos dentro de ella (tocar uno fuera apaga todo).
// Cada regalo quemado que cae al dinero da 25 puntos y lo hace bajar. Como en el original son nueve
// regalos para ocho columnas (uno espera a que se libere una) y caen más rápido cada 500 puntos;
// ya era infinito, solo que la rapidez tenía tope en 2,8 y ahora sigue subiendo. Se pierde cuando
// el dinero tapa la pantalla. Las dos columnas que el original dejaba fuera de la pantalla aquí
// se ven.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "the-meaning-of-christmas",
    titulo: "The Meaning of Christmas",
    anio: 2011,
    ayuda: "toca 3 regalos a la misma altura para quemarlos · teclado: ← → y Espacio",
    color: Color::new(0.55, 0.16, 0.22, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/the-meaning-of-christmas.png"),
    nuevo: || Box::new(MeaningOfChristmas::nuevo()),
};

// Celdas del atlas (arte/the-meaning-of-christmas.json).
const REGALO: usize = 0; // los tres regalos: 0, 1 y 2
const LUNA: usize = 3;
const FUEGO: usize = 4; // los cuatro cuadros de la llama: 4 a 7
const BILLETES: usize = 8;
const MONEDAS: usize = 9;
const SACO: usize = 10;
const ARBOL: usize = 11;

const COLUMNAS: usize = 8;
const ANCHO_COLUMNA: f32 = ANCHO / COLUMNAS as f32;
const LADO: f32 = 78.0;
/// Media caja de un regalo, para tocarlo.
const MEDIO: f32 = 34.0;
/// Media altura de la franja de fuego.
const FRANJA: f32 = 30.0;
/// Si la cima del dinero sube hasta aquí, se acabó.
const TOPE: f32 = 70.0;
/// Dónde empieza la cima del dinero, y de ahí no baja.
const FONDO: f32 = ALTO - 30.0;
/// Nueve regalos para ocho columnas, como en el original.
const REGALOS: usize = 9;
/// Lo que sube el dinero un regalo perdido (5 px de 648 en el original) y lo que baja uno quemado.
const SUBE: f32 = (FONDO - TOPE) * 5.0 / 648.0;
const BAJA: f32 = 2.0 * SUBE;

struct Regalo {
    pos: Vec2,
    tipo: usize,
    quemado: bool,
    /// Detenido en la franja, esperando a los otros dos.
    elegido: bool,
    /// Salió en una columna ocupada: no cae ni se ve hasta que sortea una libre.
    espera: bool,
}

pub struct MeaningOfChristmas {
    regalos: Vec<Regalo>,
    /// Altura de la franja de fuego, mientras haya regalos elegidos.
    franja: Option<f32>,
    /// Cima de la montaña de dinero.
    dinero: f32,
    /// La columna que se elige con el teclado.
    columna: usize,
    teclado: bool,
    flechas: (bool, bool),
    /// Llamaradas de los regalos quemados que llegan al dinero.
    llamas: Vec<(Vec2, f32)>,
    puntos: u32,
    tiempo: f32,
    /// Segundos desde que el dinero llegó al tope.
    muerto: Option<f32>,
}

impl MeaningOfChristmas {
    fn nuevo() -> Self {
        Self {
            regalos: Vec::new(),
            franja: None,
            dinero: FONDO,
            columna: COLUMNAS / 2,
            teclado: false,
            flechas: (false, false),
            llamas: Vec::new(),
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
        }
    }

    /// Un píxel por cuadro del original (de 720 de alto), y 0,2 más cada 500 puntos; el original
    /// paraba en 2,8.
    fn velocidad(&self) -> f32 {
        45.0 * (1.0 + 0.2 * (self.puntos / 500) as f32)
    }

    /// Un regalo en una columna al azar, de cero a cuatro regalos sobre la pantalla (Operaciones.
    /// setear): si la columna ya tiene uno, espera.
    fn colocar(&self) -> Regalo {
        let x = (rand::gen_range(0, COLUMNAS) as f32 + 0.5) * ANCHO_COLUMNA;
        Regalo {
            pos: vec2(x, -MEDIO - LADO * rand::gen_range(0, 5) as f32),
            tipo: rand::gen_range(0, 3),
            quemado: false,
            elegido: false,
            espera: self.regalos.iter().any(|r| !r.espera && r.pos.x == x),
        }
    }

    /// Un toque en `p`, como Regalo.actualizar del original.
    fn tocar(&mut self, p: Vec2) {
        let caja =
            |r: &Regalo| Rect::new(r.pos.x - MEDIO, r.pos.y - MEDIO, MEDIO * 2.0, MEDIO * 2.0);
        let Some(i) = self
            .regalos
            .iter()
            .position(|r| !r.quemado && !r.espera && caja(r).contains(p))
        else {
            return;
        };
        match self.franja {
            None => self.franja = Some(self.regalos[i].pos.y),
            Some(y) if (p.y - y).abs() <= FRANJA => {}
            Some(_) => {
                // Fuera de la franja: se apaga y todos los regalos vuelven a estar sin quemar.
                for r in &mut self.regalos {
                    (r.quemado, r.elegido) = (false, false);
                }
                self.franja = None;
                return;
            }
        }
        (self.regalos[i].quemado, self.regalos[i].elegido) = (true, true);
        sonar("regalo");
        if self.regalos.iter().filter(|r| r.elegido).count() == 3 {
            sonar("fuego");
            for r in &mut self.regalos {
                r.elegido = false;
            }
            self.franja = None;
        }
    }
}

impl Minijuego for MeaningOfChristmas {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        self.llamas.retain_mut(|(_, t)| {
            *t += DT;
            *t < 0.5
        });
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.dinero = (self.dinero - 500.0 * DT).max(-30.0);
            return;
        }

        // Con teclado, ← → eligen una columna y Espacio toca su regalo en la franja (o el más bajo).
        let (izquierda, derecha) = (e.izquierda && !self.flechas.0, e.derecha && !self.flechas.1);
        self.flechas = (e.izquierda, e.derecha);
        if izquierda || derecha {
            self.teclado = true;
            let paso = derecha as i32 - izquierda as i32;
            self.columna = (self.columna as i32 + paso).rem_euclid(COLUMNAS as i32) as usize;
        }
        let mut toque = e.puntero.filter(|_| e.toque);
        if e.a_pulsado || e.b_pulsado {
            self.teclado = true;
            let x = (self.columna as f32 + 0.5) * ANCHO_COLUMNA;
            let bajo = self
                .regalos
                .iter()
                .filter(|r| r.pos.x == x && !r.quemado && !r.espera && r.pos.y > 0.0)
                .map(|r| r.pos.y);
            toque = self.franja.or(bajo.reduce(f32::max)).map(|y| vec2(x, y));
        }
        if let Some(p) = toque {
            self.tocar(p);
        }

        let (v, dinero) = (self.velocidad(), self.dinero);
        let (mut quemados, mut perdidos) = (0, 0);
        // El que espera vuelve a sortear su columna en cada cuadro.
        for i in 0..self.regalos.len() {
            if self.regalos[i].espera {
                self.regalos[i] = self.colocar();
            }
        }
        for r in &mut self.regalos {
            if !r.elegido && !r.espera {
                r.pos.y += v * DT;
            }
            if r.pos.y + MEDIO / 2.0 >= dinero {
                if r.quemado {
                    quemados += 1;
                    self.llamas.push((r.pos, 0.0));
                } else {
                    perdidos += 1;
                }
            }
        }
        self.regalos.retain(|r| r.pos.y + MEDIO / 2.0 < dinero);
        if !self.regalos.iter().any(|r| r.elegido) {
            self.franja = None;
        }
        if quemados > 0 {
            sonar("dinero");
        }
        self.puntos += 25 * quemados;
        self.dinero = (self.dinero + BAJA * quemados as f32 - SUBE * perdidos as f32).min(FONDO);
        while self.regalos.len() < REGALOS {
            let r = self.colocar();
            self.regalos.push(r);
        }
        if self.dinero <= TOPE {
            self.muerto = Some(0.0);
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        // Cielo de noche en franjas, del negro al azul, con estrellas que titilan.
        for k in 0..18 {
            let c = Color::from_hex(0x07070f)
                .to_vec()
                .lerp(Color::from_hex(0x4c62c8).to_vec(), k as f32 / 17.0);
            draw_rectangle(0.0, k as f32 * 30.0, ANCHO, 31.0, Color::from_vec(c));
        }
        for k in 0..40u32 {
            let p = vec2((k * 397 % 960) as f32, (k * 211 % 320) as f32);
            let a = 0.5 + 0.5 * (self.tiempo * 2.0 + k as f32).sin();
            draw_circle(p.x, p.y, 1.5, Color::new(1.0, 1.0, 1.0, a));
        }
        l.sprite(LUNA, vec2(620.0, 130.0), 190.0);
        l.sprite(ARBOL, vec2(110.0, ALTO - 130.0), 250.0);
        if self.teclado {
            let x = self.columna as f32 * ANCHO_COLUMNA;
            draw_rectangle(x, 0.0, ANCHO_COLUMNA, ALTO, Color::new(1.0, 1.0, 1.0, 0.07));
            let m = x + ANCHO_COLUMNA / 2.0;
            draw_triangle(
                vec2(m - 12.0, 52.0),
                vec2(m + 12.0, 52.0),
                vec2(m, 66.0),
                Color::new(1.0, 1.0, 1.0, 0.6),
            );
        }

        if let Some(y) = self.franja {
            draw_rectangle(
                0.0,
                y - FRANJA,
                ANCHO,
                FRANJA * 2.0,
                Color::new(1.0, 0.45, 0.0, 0.18),
            );
            for k in 0..16 {
                let cuadro = FUEGO + ((self.tiempo * 12.0) as usize + k) % 4;
                l.sprite(cuadro, vec2(k as f32 * 64.0, y), 70.0);
            }
        }
        for r in self.regalos.iter().filter(|r| !r.espera) {
            let temblor = if r.elegido {
                vec2((self.tiempo * 50.0).sin() * 2.0, 0.0)
            } else {
                Vec2::ZERO
            };
            let color = if r.quemado {
                Color::new(1.0, 0.3, 0.25, 1.0)
            } else {
                WHITE
            };
            l.sprite_ex(REGALO + r.tipo, r.pos + temblor, LADO, 0.0, false, color);
        }
        for (p, t) in &self.llamas {
            let c = Color::new(1.0, 1.0, 1.0, 1.0 - t / 0.5);
            l.sprite_ex(
                FUEGO + (t * 16.0) as usize % 4,
                *p,
                70.0 + t * 120.0,
                0.0,
                false,
                c,
            );
        }

        // La montaña de dinero: un relleno verde con la cima abollada y billetes, monedas y algún
        // saco salpicados. La trama se ancla abajo, así que al subir va dejando ver más.
        let verde = Color::from_hex(0xa8d8a0);
        draw_rectangle(0.0, self.dinero, ANCHO, ALTO - self.dinero + 30.0, verde);
        for k in 0..=24 {
            let y = self.dinero + 6.0 + ((k * 7) % 5) as f32 * 3.0;
            draw_circle(k as f32 * 40.0, y, 26.0, verde);
        }
        for fila in 0..12i32 {
            let y = ALTO - 10.0 - fila as f32 * 48.0;
            if y < self.dinero + 6.0 {
                break;
            }
            for col in 0..13i32 {
                let azar = (fila.wrapping_mul(7919) ^ col.wrapping_mul(104_729)).rem_euclid(97);
                let x = col as f32 * 78.0 + (fila % 2) as f32 * 39.0 + (azar % 20) as f32 - 10.0;
                let celda = match azar % 13 {
                    0 => SACO,
                    1..=4 => MONEDAS,
                    _ => BILLETES,
                };
                l.sprite_ex(
                    celda,
                    vec2(x, y),
                    68.0,
                    (azar as f32 - 48.0) * 0.02,
                    azar % 2 == 0,
                    WHITE,
                );
            }
        }
        for k in 0..24 {
            let x = k as f32 * 40.0;
            draw_line(x, TOPE, x + 20.0, TOPE, 2.0, Color::new(1.0, 0.3, 0.3, 0.5));
        }
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.4)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn regalo(x: f32, y: f32) -> Regalo {
        Regalo {
            pos: vec2(x, y),
            tipo: 0,
            quemado: false,
            elegido: false,
            espera: false,
        }
    }

    #[test]
    fn tres_a_la_misma_altura_se_queman_y_uno_fuera_apaga_la_franja() {
        let mut j = MeaningOfChristmas::nuevo();
        j.regalos = vec![
            regalo(60.0, 200.0),
            regalo(300.0, 215.0),
            regalo(540.0, 400.0),
            regalo(780.0, 190.0),
        ];
        j.tocar(vec2(60.0, 200.0));
        assert_eq!(j.franja, Some(200.0));
        j.tocar(vec2(540.0, 400.0));
        assert!(j.franja.is_none() && j.regalos.iter().all(|r| !r.quemado));
        for p in [vec2(60.0, 200.0), vec2(300.0, 210.0), vec2(780.0, 195.0)] {
            j.tocar(p);
        }
        let quemados: Vec<bool> = j.regalos.iter().map(|r| r.quemado).collect();
        assert_eq!(quemados, [true, true, false, true]);
        assert!(j.franja.is_none() && j.regalos.iter().all(|r| !r.elegido));
    }

    #[test]
    fn sin_quemar_el_dinero_tapa_la_pantalla() {
        let mut j = MeaningOfChristmas::nuevo();
        for _ in 0..(400.0 / DT) as u32 {
            j.paso(&Entrada::default());
            // Nueve regalos y nunca dos que caen en la misma columna.
            let cayendo: Vec<f32> = j
                .regalos
                .iter()
                .filter(|r| !r.espera)
                .map(|r| r.pos.x)
                .collect();
            assert_eq!(j.regalos.len(), REGALOS);
            assert!(
                cayendo
                    .iter()
                    .enumerate()
                    .all(|(i, x)| !cayendo[..i].contains(x))
            );
            if j.terminado() {
                return;
            }
        }
        panic!("el dinero no llegó arriba en 400 s");
    }
}
