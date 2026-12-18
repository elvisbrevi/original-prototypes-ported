// The Meaning of Christmas (2011). Stop a gift and tap two more in its fire row.
// A missed gift raises the pile. Burning gifts lower it and score 25 points each.
// Nine gifts share eight lanes, with the spare waiting for a free lane.
// The original speed cap is lifted for endless play.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "the-meaning-of-christmas",
    titulo: "The Meaning of Christmas",
    artwork: (2, 0),
    unit: "pts",
    hint: "Click three gifts at the same height",
    touch_hint: "Tap three gifts at the same height",
    anio: 2011,
    ayuda: "Pick three aligned gifts with clicks or arrows and Space.",
    color: Color::new(0.55, 0.16, 0.22, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: None,
        zonas: &[],
    },
    outlined: &[],
    atlas: include_bytes!("../../assets/the-meaning-of-christmas.png"),
    nuevo: || Box::new(MeaningOfChristmas::nuevo()),
};

// Sprite slots in assets/the-meaning-of-christmas.png.
const REGALO: usize = 0; // Four wrapping colors share one bow silhouette.
const FUEGO: usize = 4; // los cuatro cuadros de la llama: 4 a 7
const BILLETES: usize = 8;
const MONEDAS: usize = 9;
const SACO: usize = 10;

// A normal three-gift match adds 3.6% of the starting speed over 0.6 seconds.
const BASE_SPEED: f32 = 45.0;
const SPEED_PER_POINT: f32 = BASE_SPEED * 0.24 / 500.0;
const ACCELERATION: f32 = BASE_SPEED * 0.06;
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
    /// Only completed rows burn until they hit the money.
    quemado: bool,
    encendido: f32,
    /// Detenido en la franja, esperando a los otros dos.
    elegido: bool,
    /// Salió en una columna ocupada: no cae ni se ve hasta que sortea una libre.
    espera: bool,
}

pub struct MeaningOfChristmas {
    regalos: Vec<Regalo>,
    /// Altura de la franja de fuego, mientras haya regalos elegidos.
    franja: Option<f32>,
    // Origin and start time of the traveling ignition, then the final burst.
    origin: Vec2,
    started: f32,
    burst: Option<(f32, f32)>,
    /// Cima de la montaña de dinero.
    dinero: f32,
    /// La columna que se elige con el teclado.
    columna: usize,
    teclado: bool,
    flechas: (bool, bool),
    /// Llamaradas de los regalos quemados que llegan al dinero.
    llamas: Vec<(Vec2, f32)>,
    fall_speed: f32,
    next_pile_sound: f32,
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
            origin: Vec2::ZERO,
            started: 0.,
            burst: None,
            dinero: FONDO,
            columna: COLUMNAS / 2,
            teclado: false,
            flechas: (false, false),
            llamas: Vec::new(),
            fall_speed: BASE_SPEED,
            next_pile_sound: 0.,
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
        }
    }

    fn advance_speed(&mut self) {
        let target = BASE_SPEED + self.puntos as f32 * SPEED_PER_POINT;
        self.fall_speed = (self.fall_speed + ACCELERATION * DT).min(target);
    }

    /// Un regalo en una columna al azar, de cero a cuatro regalos sobre la pantalla (Operaciones.
    /// setear): si la columna ya tiene uno, espera.
    fn colocar(&self) -> Regalo {
        let x = (rand::gen_range(0, COLUMNAS) as f32 + 0.5) * ANCHO_COLUMNA;
        Regalo {
            pos: vec2(x, -MEDIO - LADO * rand::gen_range(0, 5) as f32),
            tipo: rand::gen_range(0, 4),
            quemado: false,
            encendido: 0.,
            elegido: false,
            espera: self.regalos.iter().any(|r| !r.espera && r.pos.x == x),
        }
    }

    /// Un toque en `p`, como Regalo.actualizar del original.
    fn tocar(&mut self, p: Vec2) {
        // Lanes never overlap. Accept the entire width of a gift's lane on a small screen.
        let hit = |r: &Regalo| {
            (p.x - r.pos.x).abs() <= ANCHO_COLUMNA * 0.5 && (p.y - r.pos.y).abs() <= MEDIO
        };
        let Some(i) = self
            .regalos
            .iter()
            .position(|r| !r.quemado && !r.elegido && !r.espera && hit(r))
        else {
            return;
        };
        match self.franja {
            None => {
                self.origin = self.regalos[i].pos;
                self.franja = Some(self.origin.y);
                self.started = self.tiempo;
            }
            Some(y) if (p.y - y).abs() <= FRANJA => {}
            Some(_) => {
                // A miss cancels only the incomplete row.
                for r in &mut self.regalos {
                    r.elegido = false;
                }
                self.franja = None;
                return;
            }
        }
        self.regalos[i].elegido = true;
        self.regalos[i].encendido = self.tiempo;
        self.regalos[i].pos.y = self.origin.y;
        sonar("regalo");
        if self.regalos.iter().filter(|r| r.elegido).count() == 3 {
            sonar("fuego");
            self.burst = Some((self.origin.y, self.tiempo));
            for r in self.regalos.iter_mut().filter(|r| r.elegido) {
                r.quemado = true;
                r.encendido = self.tiempo;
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
        if toque.is_some() {
            self.teclado = false;
        }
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

        self.advance_speed();
        let dinero = self.dinero;
        let (mut quemados, mut perdidos) = (0, 0);
        // El que espera vuelve a sortear su columna en cada cuadro.
        for i in 0..self.regalos.len() {
            if self.regalos[i].espera {
                self.regalos[i] = self.colocar();
            }
        }
        for r in &mut self.regalos {
            if !r.elegido && !r.espera {
                r.pos.y += self.fall_speed * DT;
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
        // Neighboring gifts can touch down a frame apart. Group the sound,
        // while counting every gift towards the rising pile.
        if perdidos > 0 && self.tiempo >= self.next_pile_sound {
            sonar("pile");
            self.next_pile_sound = self.tiempo + 0.10;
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
        l.backdrop(crate::comun::WIDE);
        self.paint(l, Rect::new(0., 0., ANCHO, ALTO), LADO);
    }

    fn dibujar_vertical(&self, l: &Lienzo, area: Rect) {
        self.paint(l, area, area.w / COLUMNAS as f32);
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.4)
    }
}

impl MeaningOfChristmas {
    fn paint(&self, l: &Lienzo, field: Rect, side: f32) {
        let scale = field.size() / vec2(ANCHO, ALTO);
        let at = |p: Vec2| field.point() + p * scale;
        let time = self.tiempo;
        for i in 0..58 {
            let t = i as f32;
            let x = ((t * 397. + (time + t).sin() * 8.).rem_euclid(ANCHO)) * scale.x;
            let y = (t * 211. + time * (6. + t % 8.)).rem_euclid(field.h);
            draw_circle(
                field.x + x,
                field.y + y,
                1. + (i % 3) as f32 * 0.48,
                Color::new(1., 1., 1., 0.45 + 0.32 * (time * 2. + t).sin()),
            );
        }
        if self.teclado {
            let x = field.x + self.columna as f32 * field.w / COLUMNAS as f32;
            draw_rectangle(
                x,
                field.y,
                field.w / COLUMNAS as f32,
                field.h,
                Color::new(1., 1., 1., 0.1),
            );
            let m = x + field.w / (COLUMNAS * 2) as f32;
            let y = field.y + 52.;
            draw_triangle(vec2(m - 12., y), vec2(m + 12., y), vec2(m, y + 14.), WHITE);
        }
        // Danger line stays behind the fire, so it can't obscure a match.
        for k in 0..24 {
            let p = at(vec2(k as f32 * 40., TOPE));
            draw_line(
                p.x,
                p.y,
                p.x + 20. * scale.x,
                p.y,
                2.,
                Color::new(1., 0.43, 0.39, 0.48),
            );
        }
        if self.franja.is_some() {
            self.fire_row(l, field, at(self.origin), side, time - self.started, false);
        }
        if let Some((y, start)) = self.burst
            && time - start < 0.46
        {
            self.fire_row(l, field, at(vec2(ANCHO / 2., y)), side, time - start, true);
        }
        for r in self.regalos.iter().filter(|r| !r.espera) {
            let pos = at(r.pos);
            if pos.y + side * 0.5 < field.y {
                continue;
            }
            let age = time - r.encendido;
            let phase = r.pos.x * 0.21;
            let lit = r.elegido || r.quemado;
            let pop = if lit { (1. - age / 0.24).max(0.) } else { 0. };
            let gift = side * (1. + 0.15 * pop);
            if lit {
                let burn = if r.quemado { 1. } else { 0.65 };
                let pulse = 0.06 * (time * 17. + phase).sin();
                let crown = pos - vec2(0., side * (0.32 + 0.26 * burn));
                for i in 0..6 {
                    let radius = side * (1.05 - i as f32 * 0.1 + pulse);
                    draw_circle(
                        crown.x,
                        crown.y,
                        radius,
                        Color::new(1., 0.38, 0.02, 0.085 * burn),
                    );
                }
                // Tall flame trails the falling parcel. A short flame overlaps the
                // wrapping paper so the box remains recognizable underneath.
                self.flame(
                    l,
                    crown,
                    side * (0.55 + burn * 0.76 + pop * 0.34 + pulse),
                    phase,
                    1.,
                );
                for i in 0..9 {
                    let t = (age * 1.6 + i as f32 * 0.618 + phase).fract();
                    let x = pos.x + side * (phase + 4.1 * i as f32 + t * 1.7).sin() * 0.53;
                    let y = pos.y - side * (0.28 + t * (0.76 + burn));
                    draw_circle(
                        x,
                        y,
                        side * 0.045 * (1. - t),
                        Color::new(1., 0.72, 0.08, 1. - t),
                    );
                }
            }
            let color = if lit {
                Color::new(1., 0.76, 0.48, 1.)
            } else {
                WHITE
            };
            let tilt = if r.elegido {
                0.04 * (time * 19. + phase).sin()
            } else {
                0.
            };
            l.sprite_ex(REGALO + r.tipo, pos, gift, tilt, false, color);
            if lit {
                self.flame(
                    l,
                    pos + vec2(-0.16, 0.20) * side,
                    side * 0.55,
                    phase + 2.,
                    0.96,
                );
                self.flame(
                    l,
                    pos + vec2(0.19, 0.24) * side,
                    side * 0.42,
                    phase + 4.,
                    0.92,
                );
            }
        }

        let top = at(vec2(0., self.dinero)).y;
        // Dense overlapping rows of paper money, with the first row anchored to
        // the surface so even the initial pile has a consistent silhouette.
        draw_rectangle(
            field.x,
            top,
            field.w,
            field.bottom() - top,
            Color::from_hex(0x416749),
        );
        let cols = (field.w / side).round() as i32;
        let rows = ((field.bottom() - top) / (side * 0.57)).ceil() as i32;
        for row in 0..rows {
            for col in 0..cols {
                let seed = (row * 7919 + col * 61).rem_euclid(97);
                let cell = match seed % 11 {
                    0 => SACO,
                    1..=4 => MONEDAS,
                    _ => BILLETES,
                };
                let x = field.x + (col as f32 + 0.5) * field.w / cols as f32;
                let y = top + side * (0.22 + row as f32 * 0.57 + (seed % 6) as f32 * 0.025);
                l.sprite_ex(
                    cell,
                    vec2(x, y),
                    side * 1.28,
                    (seed as f32 - 48.) * 0.005,
                    seed % 2 == 0,
                    WHITE,
                );
            }
        }
        for (p, t) in &self.llamas {
            let c = at(*p) - vec2(0., t * side * 1.8);
            self.flame(l, c, side * (1. + t), 0., 1. - t / 0.5);
            l.title("+25", c, side * 0.46, side * 1.3, WHITE);
        }
    }

    fn flame(&self, l: &Lienzo, p: Vec2, size: f32, phase: f32, alpha: f32) {
        let frame = (self.tiempo * 13. + phase) as usize % 4;
        l.sprite_ex(
            FUEGO + frame,
            p,
            size,
            0.,
            false,
            Color::new(1., 1., 1., alpha),
        );
    }

    fn fire_row(&self, l: &Lienzo, field: Rect, origin: Vec2, side: f32, age: f32, burst: bool) {
        let y = origin.y;
        let half = FRANJA * field.h / ALTO;
        let a = if burst { 1. - age / 0.46 } else { 1. };
        let reach = if burst {
            field.w
        } else {
            side + age * field.w * 3.8
        };
        let left = (origin.x - reach).max(field.x);
        let right = (origin.x + reach).min(field.right());
        let glow = if burst { 0.55 } else { 0.19 };
        draw_rectangle(
            left,
            y - half,
            right - left,
            half * 2.,
            Color::new(1., 0.35, 0.02, glow * a),
        );
        for edge in [y - half, y + half] {
            for (width, alpha) in [(12., 0.11), (6., 0.28), (2., 0.96)] {
                draw_line(
                    left,
                    edge,
                    right,
                    edge,
                    width,
                    Color::new(1., 0.67, 0.11, alpha * a),
                );
            }
        }
        let count = (field.w / (side * 0.46)).ceil() as usize;
        for i in 0..count {
            let x = field.x + (i as f32 + 0.5) * field.w / count as f32;
            if x < left || x > right {
                continue;
            }
            let phase = i as f32 * 1.72;
            let h =
                side * (if burst { 1.4 } else { 0.65 } + 0.14 * (self.tiempo * 10. + phase).sin());
            self.flame(l, vec2(x, y + half - h * 0.38), h, phase, 0.86 * a);
        }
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
            encendido: 0.,
            elegido: false,
            espera: false,
        }
    }

    #[test]
    fn unlit_gifts_raise_the_pile_with_one_cue_per_cluster() {
        use crate::comun::pedidos;
        let mut game = MeaningOfChristmas::nuevo();
        game.regalos = vec![regalo(60., 493.), regalo(180., 493.), regalo(300., 490.)];
        pedidos();
        game.paso(&Entrada::default());
        assert_eq!(pedidos().0, ["pile"]);
        game.paso(&Entrada::default());
        assert!(pedidos().0.is_empty());
        assert!((game.dinero - (FONDO - 3. * SUBE)).abs() < 0.001);
        assert_eq!(game.puntos(), 0);
        for _ in 0..8 {
            game.paso(&Entrada::default());
        }
        game.regalos = vec![regalo(420., game.dinero - 17.)];
        game.paso(&Entrada::default());
        assert_eq!(pedidos().0, ["pile"]);
        let mut burning = regalo(540., game.dinero - 17.);
        burning.quemado = true;
        game.regalos = vec![burning];
        game.paso(&Entrada::default());
        assert_eq!(pedidos().0, ["dinero"]);
        assert_eq!(game.puntos(), 25);
    }

    #[test]
    fn every_match_smoothly_increases_speed_without_a_500_point_jump() {
        let mut game = MeaningOfChristmas::nuevo();
        game.advance_speed();
        assert_eq!(game.fall_speed, 45.);
        for (score, expected) in [(75, 46.62), (450, 54.72), (525, 56.34), (1000, 66.6)] {
            game.puntos = score;
            let before = game.fall_speed;
            game.advance_speed();
            assert!(game.fall_speed > before && game.fall_speed < expected);
            for _ in 0..240 {
                let prev = game.fall_speed;
                game.advance_speed();
                assert!((0.0..=0.046).contains(&(game.fall_speed - prev)));
            }
            assert!((game.fall_speed - expected).abs() < 0.001);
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
    fn completed_row_keeps_burning_after_a_later_miss_and_scores_once() {
        let mut game = MeaningOfChristmas::nuevo();
        game.regalos = vec![
            regalo(60., 410.),
            regalo(300., 416.),
            regalo(540., 402.),
            regalo(780., 120.),
            regalo(900., 250.),
        ];
        game.tocar(vec2(60., 410.));
        game.tocar(vec2(300., 416.));
        game.paso(&Entrada::default());
        assert!(
            game.regalos[..2]
                .iter()
                .all(|r| r.elegido && !r.quemado && r.pos.y == 410.)
        );
        game.tocar(vec2(540., 403.));
        game.tocar(vec2(780., 121.));
        game.tocar(vec2(900., 251.));
        game.paso(&Entrada::default());
        assert!(game.franja.is_none());
        assert!(
            game.regalos[..3]
                .iter()
                .all(|r| r.quemado && !r.elegido && r.pos.y > 410.)
        );
        for _ in 0..140 {
            game.paso(&Entrada::default());
            if game.puntos() > 0 {
                break;
            }
        }
        assert_eq!(game.puntos(), 75);
        assert_eq!(game.llamas.len(), 3);
        for _ in 0..60 {
            game.paso(&Entrada::default());
        }
        assert!(game.llamas.is_empty());
        assert_eq!(game.puntos(), 75);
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
