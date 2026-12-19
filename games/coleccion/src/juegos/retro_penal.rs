// Retro Penal (2015): penales con la Roja. Una flecha va y viene sobre el punto penal y al tocar
// el jugador patea hacia donde apunta; el arquero se tira a un lado o se agacha según una marca
// invisible que va y viene, y el arquero y los postes desvían la pelota. Con tres fallos se
// acababa y cada gol aceleraba la flecha y la marca, con tope (15 y 28): ya era sin fin hasta el
// tercer fallo, y ahora solo los topes son más altos para que siga poniéndose difícil. Como en el
// original, la marca es invisible y el gol vale si la pelota entra entera en un cuadro algo más
// angosto que el arco.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, WIDE, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "retro-penal",
    titulo: "Retro Penalty",
    artwork: (1, 2),
    unit: "goals",
    hint: "Press Space to shoot along the arrow",
    touch_hint: "Tap to shoot along the arrow",
    anio: 2015,
    ayuda: "Press Space to shoot in the direction of the arrow.",
    color: Color::new(0.16, 0.3, 0.62, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: None,
        zonas: &[],
    },
    outlined: &[PELOTA],
    atlas: include_bytes!("../../assets/retro-penal.png"),
    nuevo: || Box::new(RetroPenal::nuevo()),
};

// Sprite slots in assets/retro-penal.png.
const PARADO: usize = 0;
const CARRERA: usize = 1;
const PATEA: usize = 2;
const REMATE: usize = 3;
const GANO: usize = 4;
const PERDIO: usize = 5;
const ARQUERO: usize = 6;
const VUELA: usize = 7;
const TIRADO: usize = 8;
const AGACHADO: usize = 9;
const PELOTA: usize = 10;

const PENAL: Vec2 = vec2(480.0, 455.0);
const POSTES: [f32; 2] = [320.0, 640.0];
const TRAVESANO: f32 = 60.0;
const LINEA: f32 = 165.0;
/// Más arriba de esto la pelota ya cruzó el arco: dentro es gol, fuera es afuera.
const RED: f32 = 110.0;
const ARQUERO_Y: f32 = 150.0;
const RAPIDEZ: f32 = 640.0;
/// La patada sale en el tercer cuadro de la carrera, como en el original.
const SALE: f32 = 0.4;
/// El cuadro del gol (CuadroGol, de x = 51 a 350 en el original): la pelota tiene que entrar entera.
const CUADRO_GOL: [f32; 2] = [338.0, 623.0];
/// Hasta dónde se tira el arquero (x = 75 o 320 en el original) y a qué rapidez (3 px por cuadro).
const ESTIRADA: [f32; 2] = [-119.0, 114.0];
const VUELO: f32 = 171.0;
/// Segundos que se ve el resultado antes del tiro siguiente: lo que dura el sonido del gol, o 3 s.
const ESPERA_GOL: f32 = 1.9;
const ESPERA: f32 = 3.0;
const INTENTOS: u32 = 3;

pub struct RetroPenal {
    goles: u32,
    fallos: u32,
    tiempo: f32,
    /// El punto que sigue la flecha (de -3 a 3, 3 px sobre la pelota) y su sentido.
    punto: f32,
    sentido: f32,
    /// Ángulo del tiro (desde la vertical), elegido al tocar.
    tiro: f32,
    /// Segundos desde el toque.
    carrera: Option<f32>,
    pelota: Vec2,
    vel: Vec2,
    /// La marca del arquero (de -10 a 10) y su sentido; se congela cuando se tira.
    marca: f32,
    marca_sentido: f32,
    arquero_x: f32,
    /// Hacia dónde se tiró: -1, 1, o 0 si se agachó.
    tirada: Option<f32>,
    /// Si fue gol, el cartel y los segundos desde entonces.
    resultado: Option<(bool, &'static str, f32)>,
}

impl RetroPenal {
    fn nuevo() -> Self {
        Self {
            goles: 0,
            fallos: 0,
            tiempo: 0.0,
            punto: rand::gen_range(-3.0, 3.0),
            sentido: 1.0,
            tiro: 0.0,
            carrera: None,
            pelota: PENAL,
            vel: Vec2::ZERO,
            marca: rand::gen_range(-10.0, 10.0),
            marca_sentido: 1.0,
            arquero_x: PENAL.x,
            tirada: None,
            resultado: None,
        }
    }

    /// El tiro siguiente; la flecha y la marca siguen donde estaban.
    fn preparar(&mut self) {
        self.carrera = None;
        self.pelota = PENAL;
        self.vel = Vec2::ZERO;
        self.arquero_x = PENAL.x;
        self.tirada = None;
        self.resultado = None;
    }

    fn angulo(&self) -> f32 {
        self.punto.atan2(3.0)
    }

    /// La pelota se achica mientras se aleja.
    fn radio(&self) -> f32 {
        13.5 - 4.0 * ((PENAL.y - self.pelota.y) / (PENAL.y - RED)).clamp(0.0, 1.0)
    }

    /// El cuerpo del arquero según su pose.
    fn arquero(&self) -> Rect {
        let (w, h, dy) = match self.tirada {
            None => (46.0, 88.0, 0.0),
            Some(0.0) => (76.0, 40.0, 24.0),
            Some(_) => (110.0, 54.0, 10.0),
        };
        Rect::new(self.arquero_x - w / 2.0, ARQUERO_Y + dy - h / 2.0, w, h)
    }

    fn fallo(&mut self, cartel: &'static str, publico: &'static str) {
        sonar(publico);
        self.fallos += 1;
        self.resultado = Some((false, cartel, 0.0));
    }
}

impl Minijuego for RetroPenal {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        let goles = self.goles as f32;
        // La flecha no para nunca, ni siquiera escondida.
        self.punto += self.sentido * (5.0 + 0.5 * goles).min(20.0) * DT;
        if self.punto.abs() > 3.0 {
            self.punto = self.punto.clamp(-3.0, 3.0);
            self.sentido = -self.sentido;
        }
        match self.tirada {
            None => {
                self.marca += self.marca_sentido * (3.0 + 5.0 * goles).min(60.0) * DT;
                if self.marca.abs() > 10.0 {
                    self.marca = self.marca.clamp(-10.0, 10.0);
                    self.marca_sentido = -self.marca_sentido;
                }
            }
            Some(lado) => {
                let paso = VUELO * DT;
                self.arquero_x += (meta(lado) - self.arquero_x).clamp(-paso, paso);
            }
        }
        self.pelota += self.vel * DT;

        if let Some(r) = &mut self.resultado {
            r.2 += DT;
            if r.2 > espera(r.0) && self.fallos < INTENTOS {
                self.preparar();
            }
            return;
        }
        match self.carrera {
            None if e.accion() => {
                self.carrera = Some(0.0);
                self.tiro = self.angulo();
            }
            None => {}
            Some(t) => {
                self.carrera = Some(t + DT);
                if t + DT >= SALE && self.vel == Vec2::ZERO {
                    self.vel = vec2(self.tiro.sin(), -self.tiro.cos()) * RAPIDEZ;
                    sonar("tiro");
                    // El arquero se tira hacia donde iba su marca, o se agacha si estaba al medio.
                    self.tirada = Some(if self.marca.abs() < 3.0 {
                        0.0
                    } else {
                        self.marca_sentido
                    });
                }
            }
        }
        if self.vel == Vec2::ZERO {
            return;
        }

        let r = self.radio();
        let bola = Rect::new(self.pelota.x - r, self.pelota.y - r, 2.0 * r, 2.0 * r);
        let en_el_arco = (TRAVESANO..LINEA).contains(&self.pelota.y);
        if self.arquero().overlaps(&bola) {
            // Rebota hacia la cancha.
            self.vel = vec2(
                self.vel.x * 0.4 + rand::gen_range(-200.0, 200.0),
                self.vel.y.abs() * 0.5,
            );
            self.fallo("SAVED!", "atajada");
        } else if en_el_arco && POSTES.iter().any(|x| (self.pelota.x - x).abs() < r + 4.0) {
            self.vel = vec2(-self.vel.x * 0.8, self.vel.y.abs() * 0.4);
            sonar("poste");
            self.fallo("POST!", "publico_poste");
        } else if self.pelota.y < RED {
            if self.pelota.x - r >= CUADRO_GOL[0] && self.pelota.x + r <= CUADRO_GOL[1] {
                self.vel = Vec2::ZERO;
                self.goles += 1;
                self.resultado = Some((true, "GOAL", 0.0));
                sonar("gol");
            } else {
                self.fallo("WIDE!", "afuera");
            }
        }
    }

    fn portrait_view(&self, aspect: f32) -> Option<(usize, Rect)> {
        // Hold the goal line at the edge of the stands, even on narrow screens.
        let w = (660. * aspect).max(390.);
        let h = w / aspect;
        let view = Rect::new(PENAL.x - w * 0.5, LINEA - h * 0.36, w, h);
        Some((2, view))
    }

    fn dibujar(&self, l: &Lienzo) {
        // The grass starts 41% down the stadium painting. Align it to the
        // goal line just as the portrait artwork does.
        let h = (ALTO - LINEA) / (1. - 0.41);
        l.backdrop(Rect::new(0., ALTO - h, ANCHO, h));
        self.dibujar_vertical(l, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        // Recess the crowd behind the posts and the yellow keeper.
        draw_rectangle(
            view.x,
            view.y,
            view.w,
            LINEA - view.y,
            Color::new(0.04, 0.09, 0.23, 0.43),
        );
        let cal = Color::new(1.0, 1.0, 1.0, 0.75);
        draw_rectangle(0.0, LINEA - 2.0, ANCHO, 4.0, cal);
        draw_rectangle_lines(160.0, LINEA - 2.0, 640.0, 175.0, 4.0, cal);
        draw_ellipse(PENAL.x, PENAL.y + 8.0, 8.0, 4.0, 0.0, cal);
        // El arco: la red con su cuadrícula y los tres palos.
        let [izq, der] = POSTES;
        draw_rectangle(
            izq,
            TRAVESANO,
            der - izq,
            LINEA - TRAVESANO,
            Color::new(0.06, 0.16, 0.3, 0.52),
        );
        let hilo = Color::new(1.0, 1.0, 1.0, 0.59);
        for k in 1..20 {
            let x = izq + k as f32 * (der - izq) / 20.0;
            draw_line(x, TRAVESANO, x, LINEA, 1.0, hilo);
        }
        for k in 1..7 {
            let y = TRAVESANO + k as f32 * (LINEA - TRAVESANO) / 7.0;
            draw_line(izq, y, der, y, 1.0, hilo);
        }
        draw_rectangle(izq - 5.0, TRAVESANO - 5.0, der - izq + 10.0, 7.0, WHITE);
        draw_rectangle(
            izq - 5.0,
            TRAVESANO - 5.0,
            7.0,
            LINEA - TRAVESANO + 5.0,
            WHITE,
        );
        draw_rectangle(
            der - 2.0,
            TRAVESANO - 5.0,
            7.0,
            LINEA - TRAVESANO + 5.0,
            WHITE,
        );

        // A cool inner edge gives the posts depth against the crowd.
        let rim = Color::from_hex(0x98c2da);
        draw_line(izq, TRAVESANO + 2., der, TRAVESANO + 2., 3., rim);
        for x in [izq + 2., der - 2.] {
            draw_line(x, TRAVESANO, x, LINEA, 2., rim);
            draw_ellipse(x, LINEA + 2., 9., 3., 0., Color::new(0., 0., 0., 0.27));
        }

        let a = self.arquero();
        let espejo = self.tirada.is_some_and(|lado| lado < 0.0);
        let (cuadro, lado) = match self.tirada {
            None => (ARQUERO, 110.0),
            Some(0.0) => (AGACHADO, 100.0),
            Some(lado) if (meta(lado) - self.arquero_x).abs() > 1.0 => (VUELA, 160.0),
            Some(_) => (TIRADO, 150.0),
        };
        // The crouch and the landing have different transparent margins.
        // Keep the soles on one line and let only the dive leave it.
        let turf = ARQUERO_Y + 41.;
        let y = match cuadro {
            AGACHADO => turf - 28.,
            TIRADO => turf - 27.,
            _ => a.center().y,
        };
        let width = if cuadro == TIRADO { 67. } else { 44. };
        let shadow = if cuadro == VUELA { 0.12 } else { 0.26 };
        draw_ellipse(
            a.center().x,
            turf,
            width,
            5.,
            0.,
            Color::new(0., 0., 0., shadow),
        );
        l.sprite_ex(cuadro, vec2(a.center().x, y), lado, 0., espejo, WHITE);

        // El jugador: carrera y patada, o cómo le fue.
        let jugador = match (self.resultado, self.carrera) {
            (Some((true, _, _)), _) => GANO,
            (Some((false, _, t)), _) if t > 0.3 => PERDIO,
            (_, Some(t)) if t < 0.2 => PARADO,
            (_, Some(t)) if t < SALE => CARRERA,
            (_, Some(t)) if t < SALE + 0.2 => PATEA,
            (_, Some(_)) => REMATE,
            (_, None) => PARADO,
        };
        // Step towards the ball during the approach, then settle back for the result.
        let run = self.carrera.unwrap_or_default();
        let stride = if self.resultado.is_some() {
            0.
        } else {
            (run / SALE).min(1.)
        };
        let foot = vec2(PENAL.x - 69. + stride * 19., 406. - stride * 12.);
        draw_ellipse(
            foot.x,
            foot.y + 96.,
            52.,
            9.,
            0.,
            Color::new(0., 0., 0., 0.18),
        );
        l.sprite(jugador, foot, 218.);
        let r = self.radio();
        l.sprite_ex(
            PELOTA,
            self.pelota,
            r * 2.5,
            self.pelota.y / 12.0,
            false,
            WHITE,
        );

        // Keep the aim visible on the grass.
        if self.carrera.is_none() && self.resultado.is_none() {
            let dir = vec2(self.angulo().sin(), -self.angulo().cos());
            l.sprite_ex(11, PENAL + dir * 81., 114., self.angulo(), false, WHITE);
        }

        // Intentos: pelotas que quedan y círculos por los fallos, arriba a la izquierda.
        let attempts = if view == WIDE {
            vec2(191., 30.)
        } else {
            vec2(PENAL.x, view.y + view.h * 0.14)
        };
        crate::ui::badge_at(attempts, 133.);
        for i in 0..INTENTOS {
            let c = attempts + vec2((i as f32 - 1.) * 40., 0.);
            draw_circle(c.x, c.y, 18.0, Color::new(0.0, 0.0, 0.0, 0.4));
            if i < INTENTOS - self.fallos {
                l.sprite(PELOTA, c, 38.0);
            } else {
                draw_circle(c.x, c.y, 12.0, Color::from_hex(0x3d22e0));
            }
        }

        if let Some((gol, cartel, t)) = self.resultado {
            let tam = if gol { 150.0 } else { 64.0 } * (0.6 + t * 2.0).min(1.0);
            let tam = tam.min(view.w * if gol { 0.26 } else { 0.135 });
            let centro = vec2(
                ANCHO / 2.0,
                ALTO / 2.0 - if view == WIDE { 10. } else { 22. },
            );
            let color = if gol {
                Color::from_hex(0xf7e23b)
            } else {
                WHITE
            };
            l.title(cartel, centro, tam, view.w * 0.85, color);
        }
    }

    fn puntos(&self) -> u32 {
        self.goles
    }

    fn terminado(&self) -> bool {
        self.fallos >= INTENTOS && self.resultado.is_some_and(|r| r.2 > espera(r.0))
    }
}

/// Dónde termina la estirada hacia `lado` (-1, 1; 0 es agacharse).
fn meta(lado: f32) -> f32 {
    PENAL.x
        + match lado {
            l if l < 0.0 => ESTIRADA[0],
            l if l > 0.0 => ESTIRADA[1],
            _ => 0.0,
        }
}

fn espera(gol: bool) -> f32 {
    if gol { ESPERA_GOL } else { ESPERA }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn each_shot_triggers_its_crowd_once() {
        use crate::comun::pedidos;

        for (x, expected) in [
            (meta(1.0), &["atajada"][..]),
            (POSTES[0], &["poste", "publico_poste"]),
            (POSTES[0] - 40.0, &["afuera"]),
            (PENAL.x, &["gol"]),
        ] {
            let mut j = RetroPenal::nuevo();
            j.pelota = vec2(x, 220.0);
            j.vel = vec2(0.0, -RAPIDEZ);
            j.tirada = Some(1.0);
            j.arquero_x = meta(1.0);
            pedidos();
            let mut heard = Vec::new();
            for _ in 0..90 {
                j.paso(&Entrada::default());
                heard.extend(pedidos().0);
            }
            assert_eq!(heard, expected, "shot at x = {x}");
        }
    }

    #[test]
    fn el_gol_vale_solo_si_entra_entera_en_el_cuadro() {
        // Un tiro pegado al palo entra en la red pero no cuenta; uno al medio, con el arquero
        // tirado al otro lado, es gol.
        for (x, gol) in [(POSTES[0] + 22.0, false), (PENAL.x - 60.0, true)] {
            let mut j = RetroPenal::nuevo();
            (j.pelota, j.vel, j.tirada, j.arquero_x) =
                (vec2(x, 200.0), vec2(0.0, -RAPIDEZ), Some(1.0), meta(1.0));
            for _ in 0..30 {
                j.paso(&Entrada::default());
            }
            assert_eq!(
                (j.goles, j.fallos),
                (gol as u32, !gol as u32),
                "tiro en x = {x}"
            );
        }
    }
}
