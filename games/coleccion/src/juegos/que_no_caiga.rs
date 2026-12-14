// Que No Caiga (2015): dominadas con tema del Mundial. El jugador no se mueve: cada toque es una
// patada, que solo alcanza a lo que esté a la altura de los pies; si la pelota llega al pasto se
// acaba. Cuenta los segundos; a los 9 y a los 40 cae otra pelota en la misma columna, desde los
// 20 s cada patada sube a una altura al azar y desde los 50 caen bombas: pateadas brillan y
// explotan en el aire, pero si llegan a los pies queman al jugador. Todo eso es como en el
// original; para que no termine de ponerse difícil, después del minuto las bombas son cada vez más
// seguidas y la gravedad sube de a poco.

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "que-no-caiga",
    titulo: "Que No Caiga",
    anio: 2015,
    ayuda: "toca o Espacio: patear (cuando la pelota llega a los pies)",
    color: Color::new(0.82, 0.2, 0.2, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: Some("MENÚ"),
        zonas: &[],
    },
    atlas: include_bytes!("../../assets/que-no-caiga.png"),
    nuevo: || Box::new(QueNoCaiga::nuevo()),
};

// Celdas del atlas (arte/que-no-caiga.json).
const PARADO: usize = 0;
const MIRA: usize = 1;
const PATEA: usize = 2;
const QUEMADO: usize = 3;
const PELOTA: usize = 4;
const BOMBA: usize = 5;
const BRILLA: usize = 6;
const EXPLOSION: usize = 7;
const HUMO: usize = 8;

/// Escala vertical del original (500 px de alto) a esta pantalla.
const E: f32 = ALTO / 500.0;
/// La columna por la que cae todo (Pelota.X()) y el jugador, un poco a su izquierda.
const COLUMNA: f32 = ANCHO / 2.0;
const JUGADOR: f32 = COLUMNA - 40.0;
/// La línea de los pies (y del Limite).
const SUELO: f32 = 385.0 * E;
const HORIZONTE: f32 = 150.0;
/// Radio de las pelotas y las bombas (dibujadas).
const R: f32 = 22.0;
/// LimiteCorrecto: lo que tenga el borde de abajo entre estas alturas se puede patear.
const PIES: [f32; 2] = [361.0 * E, 384.5 * E];
/// La animación «patear» (un cuadro a 5 por segundo).
const PATADA: f32 = 0.2;
/// VelocidadSubida, GravedadPelota y la caída máxima del Platform.
const SUBIDA: f32 = 350.0 * E;
const GRAVEDAD: f32 = 400.0 * E;
const CAIDA_MAX: f32 = 1000.0 * E;

/// Una pelota o una bomba; `y` es su borde de abajo.
struct Cosa {
    y: f32,
    vy: f32,
    bomba: bool,
    /// Bomba pateada: explota en el aire en cuanto empieza a caer.
    brilla: bool,
}

pub struct QueNoCaiga {
    /// Segundos que le quedan a la animación de la patada.
    patada: f32,
    cosas: Vec<Cosa>,
    /// Segundos enteros que se llevan contados.
    segundos: u32,
    proxima_bomba: u32,
    tiempo: f32,
    /// Segundos desde que perdió, y si fue quemado por una bomba.
    muerto: Option<f32>,
    quemado: bool,
    /// Altura, segundos y tamaño de cada explosión.
    explosiones: Vec<(f32, f32, f32)>,
}

impl QueNoCaiga {
    fn nuevo() -> Self {
        Self {
            patada: 0.0,
            // Como el primer toque del original: la pelota sale hacia arriba desde los pies.
            cosas: vec![Cosa {
                y: 383.0 * E,
                vy: -SUBIDA,
                bomba: false,
                brilla: false,
            }],
            segundos: 0,
            proxima_bomba: 50,
            tiempo: 0.0,
            muerto: None,
            quemado: false,
            explosiones: Vec::new(),
        }
    }

    /// 400 y desde los 30 s 450, como el original; después del minuto sube de a poco.
    fn gravedad(&self) -> f32 {
        let extra = if self.tiempo < 30.0 { 0.0 } else { 50.0 * E };
        GRAVEDAD + extra + (3.0 * (self.tiempo - 60.0)).clamp(0.0, 250.0)
    }

    /// A qué velocidad sale una pelota pateada (VelocidadAzar).
    fn subida(&self) -> f32 {
        match self.segundos {
            0..20 => SUBIDA,
            20..30 => rand::gen_range(250.0, 400.0) * E,
            _ => rand::gen_range(350.0, 450.0) * E,
        }
    }

    /// Cada segundo, lo que cae nuevo (siempre por la misma columna).
    fn contar(&mut self) {
        self.segundos += 1;
        let cae = |y: f32, bomba| Cosa {
            y,
            vy: 0.0,
            bomba,
            brilla: false,
        };
        if matches!(self.segundos, 9 | 40) {
            self.cosas.push(cae(97.0 * E, false));
        }
        if self.segundos == self.proxima_bomba {
            self.cosas.push(cae(95.0 * E, true));
            // A los 50 y a los 56, y luego cada 6 s; después del minuto, cada vez más seguido.
            self.proxima_bomba += match self.segundos {
                50 => 6,
                s => (6 - (s.saturating_sub(60) / 60) as i32).max(3) as u32,
            };
        }
    }
}

impl Minijuego for QueNoCaiga {
    fn paso(&mut self, e: &Entrada) {
        self.explosiones.retain_mut(|(_, t, _)| {
            *t += DT;
            *t < 0.6
        });
        if let Some(t) = &mut self.muerto {
            *t += DT;
            return;
        }

        self.tiempo += DT;
        if self.tiempo >= (self.segundos + 1) as f32 {
            self.contar();
        }
        self.patada -= DT;
        if e.accion() {
            self.patada = PATADA;
        }

        let (g, patea) = (self.gravedad(), self.patada > 0.0);
        let mut estallidos = Vec::new();
        let mut cayo = false;
        for i in 0..self.cosas.len() {
            let subida = if self.cosas[i].bomba {
                SUBIDA
            } else {
                self.subida()
            };
            let c = &mut self.cosas[i];
            c.vy = (c.vy + g * DT).min(CAIDA_MAX);
            c.y += c.vy * DT;
            if patea && c.y > PIES[0] && c.y <= PIES[1] {
                c.vy = -subida;
                c.brilla |= c.bomba;
                sonar("patada");
            }
            if c.y > PIES[1] {
                c.y = PIES[1];
                if c.bomba {
                    estallidos.push((c.y, true));
                } else {
                    cayo = true;
                }
            } else if c.brilla && c.vy > 0.0 {
                estallidos.push((c.y, false));
            }
        }
        self.cosas
            .retain(|c| !(c.bomba && (c.y >= PIES[1] || c.brilla && c.vy > 0.0)));
        for (y, en_los_pies) in estallidos {
            sonar("explosion");
            self.explosiones
                .push((y - R, 0.0, if en_los_pies { 260.0 } else { 150.0 }));
            if en_los_pies {
                self.quemado = true;
                self.muerto = Some(0.0);
            }
        }
        if cayo {
            sonar("caida");
            self.muerto = Some(0.0);
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x3cc3f0));
        // El árbol y el arbusto del fondo original, con figuras planas.
        let tronco = Color::from_hex(0x8a2b1c);
        draw_line(110.0, HORIZONTE, 104.0, 30.0, 10.0, tronco);
        draw_line(107.0, 95.0, 150.0, 55.0, 6.0, tronco);
        draw_line(105.0, 70.0, 70.0, 40.0, 6.0, tronco);
        for (cx, cy, r) in [
            (70.0, 38.0, 24.0),
            (112.0, 18.0, 22.0),
            (152.0, 52.0, 26.0),
            (100.0, 62.0, 18.0),
        ] {
            draw_circle(cx, cy, r, Color::from_hex(0x5aa61b));
            draw_circle(cx - 4.0, cy - 4.0, r - 6.0, Color::from_hex(0x9be22d));
        }
        draw_circle(830.0, HORIZONTE, 30.0, Color::from_hex(0x3f8f1a));
        draw_circle(862.0, HORIZONTE - 6.0, 24.0, Color::from_hex(0x5aa61b));
        // La cancha: franjas de pasto y líneas blancas.
        for k in 0..8 {
            let verde = if k % 2 == 0 { 0x6fb246 } else { 0x62a33c };
            draw_rectangle(
                0.0,
                HORIZONTE + k as f32 * 50.0,
                ANCHO,
                50.0,
                Color::from_hex(verde),
            );
        }
        let linea = Color::new(1.0, 1.0, 1.0, 0.6);
        draw_rectangle(0.0, HORIZONTE, ANCHO, 4.0, linea);
        draw_rectangle(0.0, 260.0, ANCHO, 4.0, linea);
        draw_rectangle(0.0, SUELO + 26.0, ANCHO, 6.0, linea);

        let sombra = Color::new(0.0, 0.0, 0.0, 0.22);
        draw_ellipse(JUGADOR, SUELO, 30.0, 7.0, 0.0, sombra);
        for c in &self.cosas {
            let alto = ((SUELO - c.y) / 500.0).clamp(0.0, 1.0);
            draw_ellipse(COLUMNA, SUELO, R * (1.3 - 0.7 * alto), 5.0, 0.0, sombra);
        }

        // Mira hacia arriba mientras la pelota sube, como las animaciones «mirar» y «bajar».
        let mira_arriba = self.cosas.iter().any(|c| !c.bomba && c.vy < 0.0);
        let cuadro = match self.muerto {
            Some(_) if self.quemado => QUEMADO,
            Some(_) => PARADO,
            None if self.patada > 0.0 => PATEA,
            None if mira_arriba => MIRA,
            None => PARADO,
        };
        l.sprite(cuadro, vec2(JUGADOR, SUELO - 56.0), 140.0);

        for c in &self.cosas {
            let p = vec2(COLUMNA, c.y - R);
            if c.bomba {
                let brilla = c.brilla && (self.tiempo * 10.0) as i32 % 2 == 0;
                l.sprite(if brilla { BRILLA } else { BOMBA }, p, 64.0);
            } else {
                l.sprite_ex(PELOTA, p, 56.0, c.y / R, false, WHITE);
            }
        }
        for (y, t, lado) in &self.explosiones {
            let (cuadro, alfa) = if *t < 0.3 {
                (EXPLOSION, 1.0)
            } else {
                (HUMO, 1.0 - (t - 0.3) / 0.3)
            };
            l.sprite_ex(
                cuadro,
                vec2(COLUMNA, *y),
                lado * (0.7 + t),
                0.0,
                false,
                Color::new(1.0, 1.0, 1.0, alfa),
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.segundos
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Patea justo cuando lo más bajo que cae llega a los pies.
    fn a_tiempo(j: &QueNoCaiga) -> Entrada {
        let toca = j
            .cosas
            .iter()
            .any(|c| c.vy > 0.0 && c.y + c.vy * DT > PIES[0] && j.patada <= 0.0);
        Entrada {
            toque: toca,
            ..Default::default()
        }
    }

    #[test]
    fn todo_cae_a_los_pies_y_se_aguanta_pateando_a_tiempo() {
        let mut j = QueNoCaiga::nuevo();
        for _ in 0..(70.0 / DT) as u32 {
            let e = a_tiempo(&j);
            j.paso(&e);
            assert!(j.muerto.is_none(), "perdió a los {} s", j.segundos);
        }
        // Dos pelotas más (a los 9 y a los 40) y ya cayeron bombas, pateadas y explotadas.
        assert_eq!(j.cosas.iter().filter(|c| !c.bomba).count(), 3);
        assert!(j.proxima_bomba > 62);
        // Sin patear, la pelota llega al pasto.
        for _ in 0..(5.0 / DT) as u32 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado() && !j.quemado);
    }
}
