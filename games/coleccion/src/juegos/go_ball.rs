// Go Ball (2011): un puzle en 3D con una pelota de fútbol que rueda y salta sobre cajas de pasto;
// para llegar al cubo amarillo hay que arrastrar con el ratón cajas de madera hacia arriba o abajo,
// y el fuego, las sierras y las caídas la hacen estallar. Aquí el camino no termina: se arma solo
// con escalones, fosos y muros que se salvan moviendo cajas, fuego y sierras. Cada cubo da un punto
// y el tramo siguiente es más difícil: fosos más anchos, más fuego y sierras más rápidas.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};

pub const FICHA: Ficha = Ficha {
    slug: "go-ball",
    titulo: "Go Ball",
    anio: 2011,
    ayuda: "← →: rodar · ↑ o Espacio: saltar · arrastra las cajas de madera (o Z + ↑ ↓)",
    color: Color::new(0.3, 0.6, 0.28, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[Boton {
            letra: "B",
            etiqueta: "SALTO",
        }],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/go-ball.png"),
    nuevo: || Box::new(GoBall::nuevo()),
};

// Celdas del atlas (arte/go-ball.json).
const BOLA: usize = 0;
const CUBO: usize = 1;
const CAJA: usize = 2;
const FUEGO: usize = 3;
const PASTO: usize = 4;
const PIEDRA: usize = 5;
const CHISPA: usize = 6;

/// Lado de una caja y radio de la pelota.
const B: f32 = 72.0;
const R: f32 = 16.0;
const GRAVEDAD: f32 = 1800.0;
/// Salta algo más de una caja y media.
const SALTO: f32 = 640.0;
const ACEL: f32 = 520.0;
const VMAX: f32 = 260.0;
const ROCE: f32 = 380.0;
/// Alturas entre las que va el camino y entre las que se mueven las cajas de madera.
const NIVEL_MIN: f32 = 240.0;
const NIVEL_MAX: f32 = 420.0;
const CAJA_MIN: f32 = 60.0;
const CAJA_MAX: f32 = ALTO - 30.0;
/// Las cajas con el teclado.
const VEL_CAJA: f32 = 300.0;
/// Bajo de los bloques de madera de los que cuelgan las sierras, y radio de la sierra.
const TECHO: f32 = 56.0;
const RS: f32 = 28.0;

struct Sierra {
    x: f32,
    nivel: f32,
    fase: f32,
    vel: f32,
}

pub struct GoBall {
    pos: Vec2,
    vel: Vec2,
    giro: f32,
    en_suelo: bool,
    arriba_antes: bool,
    camara: f32,
    /// Cajas de pasto fijas (llegan hasta abajo) y cajas de madera que se mueven en vertical.
    cajas: Vec<Rect>,
    moviles: Vec<Rect>,
    /// La caja de madera que arrastra el puntero y su distancia vertical al puntero.
    agarrada: Option<(usize, f32)>,
    fuegos: Vec<Rect>,
    sierras: Vec<Sierra>,
    cubos: Vec<Vec2>,
    adornos: Vec<(usize, Vec2, f32)>,
    /// Dónde sigue el camino, a qué altura y cuántas piezas lleva (cada cinco, un cubo).
    fin: f32,
    nivel: f32,
    piezas: u32,
    puntos: u32,
    tiempo: f32,
    muerto: Option<f32>,
    estallo: bool,
    chispas: Vec<(Vec2, Vec2, f32, Color)>,
}

/// La pelota en `c` toca el rectángulo `r`.
fn toca(r: Rect, c: Vec2) -> bool {
    c.distance(c.clamp(r.point(), r.point() + r.size())) < R
}

impl GoBall {
    fn nuevo() -> Self {
        let mut juego = Self {
            pos: vec2(3.0 * B, 400.0 - R),
            vel: Vec2::ZERO,
            giro: 0.0,
            en_suelo: true,
            arriba_antes: false,
            camara: 0.0,
            cajas: Vec::new(),
            moviles: Vec::new(),
            agarrada: None,
            fuegos: Vec::new(),
            sierras: Vec::new(),
            cubos: Vec::new(),
            adornos: Vec::new(),
            fin: 0.0,
            nivel: 400.0,
            piezas: 0,
            puntos: 0,
            tiempo: 0.0,
            muerto: None,
            estallo: false,
            chispas: Vec::new(),
        };
        juego.llano(7);
        juego
    }

    /// `n` cajas de pasto a la altura del camino.
    fn bloque(&mut self, n: u32) {
        self.cajas.push(Rect::new(
            self.fin,
            self.nivel,
            n as f32 * B,
            ALTO + 60.0 - self.nivel,
        ));
        self.fin += n as f32 * B;
    }

    /// Como `bloque`, con pasto o piedras encima.
    fn llano(&mut self, n: u32) {
        for k in 0..n {
            let x = self.fin + k as f32 * B;
            match rand::gen_range(0, 8) {
                0..=2 => self.adornos.push((
                    PASTO,
                    vec2(x + rand::gen_range(16.0, B - 16.0), self.nivel - 14.0),
                    34.0,
                )),
                3 => self
                    .adornos
                    .push((PIEDRA, vec2(x + B / 2.0, self.nivel - 22.0), 48.0)),
                _ => {}
            }
        }
        self.bloque(n);
    }

    fn pieza(&mut self) {
        self.piezas += 1;
        let tramo = self.piezas / 5;
        if self.piezas.is_multiple_of(5) {
            self.cubos.push(vec2(self.fin + 1.5 * B, self.nivel - 44.0));
            self.llano(3);
            return;
        }
        match rand::gen_range(0, 3 + tramo.min(2)) {
            // Escalón de una caja, arriba o abajo: se salta.
            0 => {
                let paso = if rand::gen_range(0, 2) == 0 { -B } else { B };
                self.nivel = (self.nivel + paso).clamp(NIVEL_MIN, NIVEL_MAX);
                self.llano(rand::gen_range(2, 4));
            }
            // Fuego sobre una caja (dos, más adelante).
            1 => {
                self.llano(1);
                let n = if tramo >= 3 { 2 } else { 1 };
                self.fuegos.push(Rect::new(
                    self.fin + 6.0,
                    self.nivel - 44.0,
                    n as f32 * B - 12.0,
                    44.0,
                ));
                self.bloque(n);
                self.llano(2);
            }
            // Foso con una plataforma de madera fuera de sitio: hay que ponerla a la altura del camino.
            2 => {
                let hueco = 2 + (tramo / 2).min(2);
                let x = self.fin + (hueco - 2) as f32 * B / 2.0;
                let abajo = (self.nivel + rand::gen_range(1.6, 2.6) * B).min(CAJA_MAX);
                let arriba = (self.nivel - rand::gen_range(1.8, 2.6) * B).max(CAJA_MIN);
                let y = if abajo > self.nivel + B && rand::gen_range(0, 3) > 0 {
                    abajo
                } else {
                    arriba
                };
                self.moviles.push(Rect::new(x, y, 2.0 * B, B));
                self.fin += hueco as f32 * B;
                self.llano(2);
            }
            // Muro de dos cajas con un escalón de madera hundido delante (o una bajada si no cabe).
            3 => {
                if self.nivel - 2.0 * B < NIVEL_MIN {
                    self.nivel = NIVEL_MAX;
                } else {
                    self.moviles.push(Rect::new(self.fin, CAJA_MAX, B, B));
                    self.fin += B;
                    self.nivel -= 2.0 * B;
                }
                self.llano(3);
            }
            // Una sierra que sube y baja colgada de un bloque de madera.
            _ => {
                self.llano(1);
                self.sierras.push(Sierra {
                    x: self.fin + 1.5 * B,
                    nivel: self.nivel,
                    fase: rand::gen_range(0.0, 6.0),
                    vel: (1.5 + 0.25 * tramo as f32).min(4.0),
                });
                self.bloque(3);
                self.llano(1);
            }
        }
    }

    fn sierra(&self, s: &Sierra) -> Vec2 {
        let (alto, bajo) = (TECHO + 24.0 + RS, s.nivel - RS * 0.5);
        vec2(
            s.x,
            alto + (bajo - alto) * (0.5 - 0.5 * (s.fase + self.tiempo * s.vel).cos()),
        )
    }

    /// La caja de madera que mueve el teclado: la primera que la pelota no ha dejado atrás.
    fn elegida(&self) -> Option<usize> {
        let fin = self.camara + ANCHO;
        self.moviles
            .iter()
            .position(|r| r.right() > self.pos.x - R && r.x < fin)
    }

    fn arrastrar(&mut self, e: &Entrada) {
        if let (true, Some(p)) = (e.toque, e.puntero) {
            let p = p + vec2(self.camara, 0.0);
            let cerca =
                |r: &Rect| Rect::new(r.x - 14.0, r.y - 14.0, r.w + 28.0, r.h + 28.0).contains(p);
            self.agarrada = self
                .moviles
                .iter()
                .position(cerca)
                .map(|i| (i, self.moviles[i].y - p.y));
        }
        let objetivo = match (self.agarrada, e.puntero) {
            (Some((i, d)), Some(p)) => Some((i, p.y + d)),
            _ => {
                self.agarrada = None;
                let dy = e.abajo as i32 as f32 - e.arriba as i32 as f32;
                match self.elegida() {
                    Some(i) if e.a && dy != 0.0 => {
                        Some((i, self.moviles[i].y + dy * VEL_CAJA * DT))
                    }
                    _ => None,
                }
            }
        };
        let Some((i, y)) = objetivo else { return };
        let mut r = self.moviles[i];
        let dy = (y.clamp(CAJA_MIN, CAJA_MAX) - r.y).clamp(-12.0, 12.0);
        r.y += dy;
        if toca(r, self.pos) {
            // Al subir levanta la pelota que lleva encima; contra la pelota no se mueve.
            if dy < 0.0 && self.pos.y < r.y {
                self.pos.y += dy;
            } else {
                return;
            }
        }
        self.moviles[i] = r;
    }

    fn chispazo(&mut self, en: Vec2, n: usize, color: Color) {
        for _ in 0..n {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            self.chispas.push((
                en,
                vec2(a.cos(), a.sin()) * rand::gen_range(80.0, 340.0),
                0.0,
                color,
            ));
        }
    }
}

impl Minijuego for GoBall {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        for (p, v, t, _) in &mut self.chispas {
            v.y += 600.0 * DT;
            *p += *v * DT;
            *t += DT;
        }
        self.chispas.retain(|c| c.2 < 0.8);
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.vel.y += GRAVEDAD * DT;
            self.pos += self.vel * DT;
            return;
        }

        self.arrastrar(e);
        // Rueda acelerando poco a poco, como la Bola original; salta solo apoyada en una caja.
        let dir = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
        if dir != 0.0 {
            self.vel.x = (self.vel.x + dir * ACEL * DT).clamp(-VMAX, VMAX);
        } else if self.en_suelo {
            self.vel.x -= self.vel.x.signum() * (ROCE * DT).min(self.vel.x.abs());
        }
        let salta = (e.arriba && !self.arriba_antes && !e.a) || e.b_pulsado;
        self.arriba_antes = e.arriba;
        if salta && self.en_suelo {
            self.vel.y = -SALTO;
        }
        self.vel.y = (self.vel.y + GRAVEDAD * DT).min(900.0);
        let (mut p, mut v) = (self.pos + self.vel * DT, self.vel);
        let mut en_suelo = false;
        for r in self.cajas.iter().chain(&self.moviles) {
            let q = p.clamp(r.point(), r.point() + r.size());
            let dist = p.distance(q);
            if dist >= R {
                continue;
            }
            let n = if dist > 0.01 {
                (p - q) / dist
            } else {
                vec2(0.0, -1.0)
            };
            p = if dist > 0.01 {
                q + n * R
            } else {
                vec2(p.x, r.y - R)
            };
            v -= n * v.dot(n).min(0.0);
            en_suelo |= n.y < -0.6;
        }
        p.x = p.x.max(self.camara + R);
        self.giro += (p.x - self.pos.x) / R;
        (self.pos, self.vel, self.en_suelo) = (p, v, en_suelo);

        let fuego = self
            .fuegos
            .iter()
            .any(|f| toca(Rect::new(f.x + 6.0, f.y + 12.0, f.w - 12.0, f.h - 12.0), p));
        if fuego
            || self
                .sierras
                .iter()
                .any(|s| self.sierra(s).distance(p) < R + RS * 0.85)
        {
            self.muerto = Some(0.0);
            self.estallo = true;
            self.chispazo(p, 30, ORANGE);
            self.chispazo(p, 12, WHITE);
        } else if p.y > ALTO + 3.0 * R {
            self.muerto = Some(0.0);
        }
        if let Some(i) = self.cubos.iter().position(|c| c.distance(p) < R + 26.0) {
            let c = self.cubos.swap_remove(i);
            self.puntos += 1;
            self.chispazo(c, 20, YELLOW);
        }

        self.camara = self.camara.max(p.x - 360.0);
        while self.fin < self.camara + ANCHO + 2.0 * B {
            self.pieza();
        }
        let borde = self.camara - 3.0 * B;
        self.cajas.retain(|r| r.right() > borde);
        if self.agarrada.is_none() {
            self.moviles.retain(|r| r.right() > borde);
        }
        self.fuegos.retain(|r| r.right() > borde);
        self.sierras.retain(|s| s.x + B > borde);
        self.cubos.retain(|c| c.x > borde);
        self.adornos.retain(|a| a.1.x > borde - B);
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x9be0f5));
        // El sol fuerte del original y nubes de tres círculos.
        draw_poly(
            ANCHO / 2.0,
            -40.0,
            64,
            280.0,
            0.0,
            Color::new(1.0, 1.0, 0.92, 0.3),
        );
        draw_poly(
            ANCHO / 2.0,
            -40.0,
            64,
            160.0,
            0.0,
            Color::new(1.0, 1.0, 0.95, 0.6),
        );
        for k in 0..6 {
            let x = (k as f32 * 230.0 - self.camara * 0.2).rem_euclid(1380.0) - 160.0;
            let y = 80.0 + (k % 3) as f32 * 45.0;
            for (dx, dy, r) in [(-34.0, 6.0, 24.0), (0.0, -6.0, 32.0), (36.0, 6.0, 22.0)] {
                draw_circle(x + dx, y + dy, r, Color::new(1.0, 1.0, 1.0, 0.85));
            }
        }
        let cam = vec2(self.camara, 0.0);

        // Las cajas de pasto: tierra en cuadros de una caja y una franja de pasto encima.
        let linea = Color::from_hex(0xb48a55);
        for r in &self.cajas {
            let x = r.x - self.camara;
            draw_rectangle(x, r.y, r.w, ALTO - r.y, Color::from_hex(0xdcb67c));
            for k in 0..=(r.w / B) as i32 {
                let xk = x + k as f32 * B;
                draw_line(xk, r.y, xk, ALTO, 2.0, linea);
            }
            for k in 1..4 {
                draw_line(
                    x,
                    r.y + k as f32 * B,
                    x + r.w,
                    r.y + k as f32 * B,
                    2.0,
                    linea,
                );
            }
            draw_rectangle(x, r.y, r.w, 16.0, Color::from_hex(0x6cc644));
            draw_rectangle(x, r.y + 16.0, r.w, 5.0, Color::from_hex(0x4c9a30));
        }
        for (i, p, lado) in &self.adornos {
            l.sprite(*i, *p - cam, *lado);
        }

        let marcada = self.agarrada.map(|a| a.0).or(self.elegida());
        for (i, r) in self.moviles.iter().enumerate() {
            let x = r.x - self.camara;
            draw_rectangle(x, r.y, r.w, r.h, Color::from_hex(0xa87b4f));
            for k in 0..(r.w / B) as i32 {
                l.sprite(CAJA, vec2(x + (k as f32 + 0.5) * B, r.y + B / 2.0), B);
            }
            if Some(i) == marcada {
                draw_rectangle_lines(x, r.y, r.w, r.h, 4.0, YELLOW);
            }
            l.texto(
                "↕",
                vec2(x + r.w / 2.0, r.y + r.h / 2.0),
                34.0,
                Color::new(1.0, 1.0, 1.0, 0.8),
            );
        }

        // El fuego era un sistema de partículas que teñía una llama blanca: tres capas que laten.
        let capas = [
            (1.0, Color::from_hex(0xff5a1f)),
            (0.72, Color::from_hex(0xffa024)),
            (0.45, Color::from_hex(0xffe36b)),
        ];
        for f in &self.fuegos {
            for k in 0..((f.w + 12.0) / B).round() as i32 {
                let pie = vec2(
                    f.x - 6.0 + (k as f32 + 0.5) * B - self.camara,
                    f.bottom() + 4.0,
                );
                for (n, (escala, color)) in capas.iter().enumerate() {
                    let alto = escala
                        * (70.0 + (self.tiempo * 11.0 + (k * 3 + n as i32) as f32).sin() * 8.0);
                    let espejo = (self.tiempo * 8.0 + n as f32) as i32 % 2 == 0;
                    l.sprite_ex(
                        FUEGO,
                        pie - vec2(0.0, alto / 2.0),
                        alto,
                        0.0,
                        espejo,
                        *color,
                    );
                }
            }
        }
        for s in &self.sierras {
            let c = self.sierra(s) - cam;
            draw_line(c.x, TECHO, c.x, c.y, 6.0, Color::from_hex(0x5a5a5a));
            for k in [-0.5, 0.5] {
                l.sprite(CAJA, vec2(c.x + k * B, TECHO - B / 2.0), B);
            }
            let giro = self.tiempo * 720.0;
            let acero = Color::from_hex(0xc9ced6);
            draw_poly(c.x, c.y, 8, RS, giro, acero);
            draw_poly(c.x, c.y, 8, RS, giro + 22.5, acero);
            draw_circle(c.x, c.y, RS * 0.7, Color::from_hex(0xe4e8ee));
            draw_circle(c.x, c.y, RS * 0.2, Color::from_hex(0x5a5a5a));
        }
        for c in &self.cubos {
            let p = *c - cam + vec2(0.0, (self.tiempo * 3.0 + c.x).sin() * 5.0);
            l.sprite_ex(CUBO, p, 50.0, (self.tiempo * 2.0).sin() * 0.3, false, WHITE);
        }
        if !self.estallo {
            l.sprite_ex(BOLA, self.pos - cam, 2.0 * R, self.giro, false, WHITE);
        }
        for (p, _, t, c) in &self.chispas {
            l.sprite_ex(
                CHISPA,
                *p - cam,
                20.0 - t * 12.0,
                0.0,
                false,
                Color {
                    a: 1.0 - t / 0.8,
                    ..*c
                },
            );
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
    fn el_camino_no_se_sale_de_la_pantalla() {
        let mut j = GoBall::nuevo();
        while j.piezas < 100 {
            j.pieza();
            assert!((NIVEL_MIN..=NIVEL_MAX).contains(&j.nivel));
            assert!(
                j.moviles
                    .iter()
                    .all(|r| (CAJA_MIN..=CAJA_MAX).contains(&r.y))
            );
        }
        assert_eq!(j.cubos.len(), 20);
    }

    #[test]
    fn z_y_flecha_suben_la_caja() {
        let mut j = GoBall::nuevo();
        j.moviles.push(Rect::new(10.0 * B, CAJA_MAX, 2.0 * B, B));
        let subir = Entrada {
            a: true,
            arriba: true,
            ..Default::default()
        };
        for _ in 0..30 {
            j.paso(&subir);
        }
        assert!(j.moviles[0].y < CAJA_MAX - 100.0 && j.en_suelo);
    }
}
