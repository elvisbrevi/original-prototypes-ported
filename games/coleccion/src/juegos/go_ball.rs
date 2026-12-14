// Go Ball (2011): un puzle en 3D visto de frente con una pelota de fútbol que rueda y salta sobre
// cajas de pasto; para llegar al diamante amarillo hay que arrastrar con el ratón algunas cajas hacia
// arriba o abajo (o de lado), y el fuego, las sierras y las caídas la hacen estallar.
// Aquí se juegan primero los cinco niveles originales (niveles/go-ball.txt, que saca de la escena
// tools/niveles/go-ball.py) y después otros que se arman con sus mismas piezas: la escalera de cajas
// del nivel 1, el trampolín sobre el fuego del 2, la tabla sobre el mar de fuego del 3, las prensas
// con sierras y el hueco del 4 y la caja que se arrastra sobre el suelo de sierras del 5. Cada
// diamante es un punto; al perder se repite el nivel, y hay tres vidas.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "go-ball",
    titulo: "Go Ball",
    anio: 2011,
    ayuda: "← →: rodar · ↑ o Espacio: saltar · arrastra las cajas (o Z + flechas; Z sola: otra caja)",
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
const DIAMANTE: usize = 1;
const CAJA: usize = 2;
const FUEGO: usize = 3;
const PASTO: usize = 4;
const PIEDRA: usize = 5;
const CHISPA: usize = 6;

// La física del original a 80 px por unidad de Unity, la escala de niveles/go-ball.txt.
/// Radio de la pelota (0,24).
const R: f32 = 19.0;
/// La gravedad del proyecto, 9,81.
const G: f32 = 785.0;
/// El salto pone la velocidad vertical en 4 unidades/s: sube 65 px.
const SALTO: f32 = 320.0;
const ALTURA_SALTO: f32 = SALTO * SALTO / (2.0 * G);
/// Rodando no pasa de 1,68 unidades/s en el original; aquí algo más ágil.
const VMAX: f32 = 150.0;
const ACEL: f32 = 260.0;
const ROCE: f32 = 220.0;
/// El original acerca la caja al ratón 0,05 unidades por cuadro: 3 unidades/s.
const VEL_CAJA: f32 = 300.0;
/// Radio en el que la pelota toca el diamante y en el que la mata una sierra.
const TOQUE: f32 = 26.0;
const SIERRA_MATA: f32 = 40.0;
const VIDAS: u32 = 3;
/// Lo que dura la explosión (o la caída) y el fundido a blanco al ganar.
const MUERTE: f32 = 1.0;
const FUNDIDO: f32 = 1.0;

// Las piezas de los niveles nuevos, con las medidas de las originales.
/// Una caja: 2 x 2,5 unidades.
const C: f32 = 160.0;
const ALTO_CAJA: f32 = 200.0;
/// Las tablas de los niveles 3 y 5: 2,5 x 1.
const ANCHO_TABLA: f32 = 200.0;
const ALTO_TABLA: f32 = 80.0;
/// El fuego del nivel 2, algo a la izquierda en su caja.
const FUEGO_X: f32 = 53.0;
const FUEGO_ANCHO: f32 = 64.0;
const FUEGO_ALTO: f32 = 100.0;
/// Las sierras: radio, a qué distancia del centro de su caja van las dos y cuánto bajo su borde de
/// arriba (las de las prensas cuelgan del borde de abajo; las del suelo asoman por arriba).
const SIERRA: f32 = 45.0;
const SIERRA_DX: f32 = 34.0;
const SIERRA_PRENSA: f32 = 198.0;
const SIERRA_SUELO: f32 = 9.0;
/// El suelo de sierras del nivel 5 y el límite de caída de todos (la y = -2 del original).
const SUELO_SIERRAS: f32 = 384.0;
const LIMITE: f32 = 530.0;
/// El escalón más alto que el resolvedor da por bueno: el salto sube 65 px y la pelota tiene que
/// pasar la esquina.
const ESCALON: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Pasto,
    Piedra,
    Madera,
}

#[derive(Clone, Copy, Debug)]
enum Mov {
    Fija,
    /// El jugador la arrastra entre `min` y `max` (su borde de arriba o el izquierdo).
    Arrastre {
        vertical: bool,
        min: f32,
        max: f32,
    },
    /// Va y viene sola (MoverObjeto con Auto) desde `inicio`, primero hacia `max` o hacia `min`.
    Vaiven {
        vertical: bool,
        min: f32,
        max: f32,
        vel: f32,
        inicio: f32,
        hacia_max: bool,
    },
}

#[derive(Clone, Debug)]
struct Caja {
    r: Rect,
    tipo: Tipo,
    mov: Mov,
}

impl Caja {
    fn arrastrable(&self) -> Option<bool> {
        match self.mov {
            Mov::Arrastre { vertical, .. } => Some(vertical),
            _ => None,
        }
    }
}

/// Algo pegado a una caja (o fijo): una sierra o un adorno.
#[derive(Clone, Debug)]
struct Pegado {
    rel: Vec2,
    caja: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Deco {
    Roca,
    Planta,
    Arbol,
    Caja,
}

#[derive(Clone, Default, Debug)]
struct Nivel {
    pelota: Vec2,
    diamante: Vec2,
    limite: f32,
    cajas: Vec<Caja>,
    sierras: Vec<Pegado>,
    fuegos: Vec<Rect>,
    adornos: Vec<(Deco, Pegado, f32)>,
}

impl Nivel {
    fn donde(&self, p: &Pegado) -> Vec2 {
        p.caja.map_or(Vec2::ZERO, |i| self.cajas[i].r.point()) + p.rel
    }

    fn pegar(&self, en: Vec2, caja: Option<usize>) -> Pegado {
        Pegado {
            rel: en - caja.map_or(Vec2::ZERO, |i| self.cajas[i].r.point()),
            caja,
        }
    }

    /// De dónde a dónde en x llega el nivel, contando el recorrido de lo que se mueve de lado.
    fn extension(&self) -> (f32, f32) {
        let mut x0 = self.pelota.x.min(self.diamante.x) - 40.0;
        let mut x1 = self.pelota.x.max(self.diamante.x) + 40.0;
        for c in &self.cajas {
            let (a, b) = match c.mov {
                Mov::Arrastre {
                    vertical: false,
                    min,
                    max,
                }
                | Mov::Vaiven {
                    vertical: false,
                    min,
                    max,
                    ..
                } => (min, max + c.r.w),
                _ => (c.r.x, c.r.right()),
            };
            x0 = x0.min(a);
            x1 = x1.max(b);
        }
        (x0, x1)
    }
}

/// Los cinco niveles de niveles/go-ball.txt.
fn originales() -> Vec<Nivel> {
    let mut niveles: Vec<Nivel> = Vec::new();
    for linea in include_str!("../../niveles/go-ball.txt").lines() {
        let mut p = linea.split_whitespace();
        let Some(clave) = p.next().filter(|c| !c.starts_with('#')) else {
            continue;
        };
        let palabras: Vec<&str> = p.collect();
        let num: Vec<f32> = palabras.iter().filter_map(|s| s.parse().ok()).collect();
        if clave == "nivel" {
            niveles.push(Nivel::default());
            continue;
        }
        let n = niveles.last_mut().expect("go-ball.txt: falta «nivel»");
        match clave {
            "pelota" => n.pelota = vec2(num[0], num[1]),
            "diamante" => n.diamante = vec2(num[0], num[1]),
            "limite" => n.limite = num[0],
            "caja" => {
                let r = Rect::new(num[0], num[1], num[2], num[3]);
                let tipo = match palabras[0] {
                    "pasto" => Tipo::Pasto,
                    "piedra" => Tipo::Piedra,
                    _ => Tipo::Madera,
                };
                let vertical = palabras.get(5).is_some_and(|m| m.ends_with("-v"));
                let mov = match palabras.get(5).and_then(|m| m.split('-').next()) {
                    None => Mov::Fija,
                    Some("arrastre") => Mov::Arrastre {
                        vertical,
                        min: num[4],
                        max: num[5],
                    },
                    _ => Mov::Vaiven {
                        vertical,
                        min: num[4],
                        max: num[5],
                        vel: num[6],
                        inicio: if vertical { r.y } else { r.x },
                        // En vertical el 1 es «sube» (hacia la y menor); en horizontal, «a la derecha».
                        hacia_max: (num[7] != 0.0) != vertical,
                    },
                };
                n.cajas.push(Caja { r, tipo, mov });
            }
            "sierra" => {
                let s = n.pegar(vec2(num[0], num[1]), num.get(3).map(|&i| i as usize));
                n.sierras.push(s);
            }
            "fuego" => n.fuegos.push(Rect::new(num[0], num[1], num[2], num[3])),
            "adorno" => {
                let tipo = match palabras[0] {
                    "roca" => Deco::Roca,
                    "arbol" => Deco::Arbol,
                    "caja" => Deco::Caja,
                    _ => Deco::Planta,
                };
                let a = n.pegar(vec2(num[0], num[1]), num.get(3).map(|&i| i as usize));
                n.adornos.push((tipo, a, num[2]));
            }
            otra => panic!("go-ball.txt: no sé qué es «{otra}»"),
        }
    }
    niveles
}

/// Dónde está a los `t` segundos lo que va y viene entre `min` y `max` a `vel` desde `inicio`.
/// Como MoverObjeto: al llegar a un extremo (o si empieza en él) da la vuelta.
fn vaiven(min: f32, max: f32, inicio: f32, hacia_max: bool, vel: f32, t: f32) -> f32 {
    let l = max - min;
    if l <= 0.0 {
        return min;
    }
    // El recorrido de ida y vuelta desenrollado: de 0 a l va hacia max, de l a 2l vuelve.
    let u0 = if hacia_max {
        inicio - min
    } else {
        2.0 * l - (inicio - min)
    };
    let u = (u0 + vel * t).rem_euclid(2.0 * l);
    min + if u <= l { u } else { 2.0 * l - u }
}

/// La pelota en `c` toca el rectángulo `r`.
fn toca(r: Rect, c: Vec2) -> bool {
    c.distance(c.clamp(r.point(), r.point() + r.size())) < R
}

// ---------------------------------------------------------------------------------------------
// Los niveles nuevos: una fila de tramos hechos con las piezas de los originales.

#[derive(Clone, Copy, Debug)]
enum Tramo {
    /// `n` cajas fijas con el borde de arriba en `y`.
    Suelo { y: f32, n: u32, tipo: Tipo },
    /// Una caja de pasto que se arrastra en vertical entre `min` y `max` y empieza en `y` (las de
    /// los niveles 1, 3, 4 y 5).
    Ascensor { y: f32, min: f32, max: f32 },
    /// Una caja de piedra con fuego: hay que saltarla desde más arriba (nivel 2).
    Fuego { y: f32 },
    /// `n` cajas de piedra, cada una bajo una prensa de madera con dos sierras que sube y baja a
    /// contratiempo de la de al lado (nivel 4).
    Prensas {
        y: f32,
        n: u32,
        min: f32,
        max: f32,
        vel: f32,
    },
    /// `n` cajas en llamas y una tabla de madera que va y viene encima a la altura `alto`; `x` es
    /// dónde empieza la tabla, de 0 (a la izquierda) a 1 (nivel 3).
    Tabla {
        y: f32,
        n: u32,
        alto: f32,
        vel: f32,
        x: f32,
    },
    /// `n` cajas de madera con sierras y una caja de pasto que se arrastra de lado a la altura
    /// `alto`, con `prensas` prensas (una columna libre entre ellas) desde la columna `desde` + 1
    /// (nivel 5).
    Sierras {
        n: u32,
        alto: f32,
        x: f32,
        prensas: u32,
        desde: u32,
        rango: f32,
        vel: f32,
    },
}

impl Tramo {
    fn columnas(&self) -> u32 {
        match *self {
            Tramo::Suelo { n, .. }
            | Tramo::Prensas { n, .. }
            | Tramo::Tabla { n, .. }
            | Tramo::Sierras { n, .. } => n,
            Tramo::Ascensor { .. } | Tramo::Fuego { .. } => 1,
        }
    }

    /// Las prensas del tramo, con la x relativa a su comienzo.
    fn prensas(&self) -> Vec<Prensa> {
        let alterna = |k: u32, min: f32, max: f32| if k.is_multiple_of(2) { max } else { min };
        match *self {
            Tramo::Prensas {
                n, min, max, vel, ..
            } => (0..n)
                .map(|k| Prensa {
                    x: k as f32 * C,
                    min,
                    max,
                    vel,
                    inicio: alterna(k, min, max),
                })
                .collect(),
            Tramo::Sierras {
                alto,
                prensas,
                desde,
                rango,
                vel,
                ..
            } => {
                // Como en el nivel 5: en lo más bajo sus sierras rozan la caja que se arrastra.
                let max = alto - SIERRA_PRENSA - 35.0;
                (0..prensas)
                    .map(|k| Prensa {
                        x: (desde + 1 + 2 * k) as f32 * C,
                        min: max - rango,
                        max,
                        vel,
                        inicio: alterna(k, max - rango, max),
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Una prensa: una caja de madera que va y viene en vertical con dos sierras debajo.
struct Prensa {
    x: f32,
    min: f32,
    max: f32,
    vel: f32,
    inicio: f32,
}

impl Prensa {
    fn arriba(&self, t: f32) -> f32 {
        vaiven(self.min, self.max, self.inicio, false, self.vel, t)
    }

    fn sierras(&self, t: f32) -> [Vec2; 2] {
        let y = self.arriba(t) + SIERRA_PRENSA;
        [-SIERRA_DX, SIERRA_DX].map(|dx| vec2(self.x + C / 2.0 + dx, y))
    }
}

struct Plan {
    tramos: Vec<Tramo>,
    /// La altura del centro del diamante, sobre la última caja.
    diamante: f32,
}

fn azar(a: f32, b: f32) -> f32 {
    rand::gen_range(a, b.max(a + 1.0)).round()
}

fn moneda() -> bool {
    rand::gen_range(0, 2) == 0
}

/// Un nivel nuevo para el número `numero` (del 6 en adelante), que el resolvedor da por bueno.
fn generar(numero: u32) -> Plan {
    let d = numero.saturating_sub(5).max(1);
    for _ in 0..300 {
        let plan = intento(d);
        if resoluble(&plan) {
            return plan;
        }
    }
    // shortcut: si nada sale (no pasa en las pruebas), un nivel 1 en pequeño, que siempre se puede.
    Plan {
        tramos: vec![
            Tramo::Suelo {
                y: 380.0,
                n: 1,
                tipo: Tipo::Pasto,
            },
            Tramo::Ascensor {
                y: 200.0,
                min: 200.0,
                max: 380.0,
            },
        ],
        diamante: 200.0 - R,
    }
}

/// Un nivel al azar con `d` de dificultad: más piezas, más cajas por hueco, más prensas y más
/// rápidas cuanto mayor.
fn intento(d: u32) -> Plan {
    use Tramo::*;
    let mut t = Vec::new();
    let mut y = azar(300.0, 390.0);
    // Se empieza sobre una caja de pasto, que a veces se arrastra (niveles 3 y 5).
    if moneda() {
        t.push(Suelo {
            y,
            n: 1,
            tipo: Tipo::Pasto,
        });
    } else {
        t.push(Ascensor {
            y,
            min: y - azar(120.0, 200.0),
            max: y,
        });
    }
    let mut antes = 9;
    for _ in 0..2 + (d / 3).min(3) {
        let pieza = loop {
            let p = rand::gen_range(0, 6);
            if p != antes {
                break p;
            }
        };
        antes = pieza;
        match pieza {
            // La escalera del nivel 1: cajas seguidas que hay que poner a la altura justa.
            0 => {
                for _ in 0..1 + rand::gen_range(0, 1 + (d / 3).min(2)) {
                    y = (y + azar(-50.0, 50.0)).clamp(300.0, 400.0);
                    let (min, max) = (y - azar(90.0, 200.0), (y + azar(0.0, 30.0)).min(400.0));
                    let inicio = match rand::gen_range(0, 3) {
                        0 => min,
                        1 => max,
                        _ => azar(min, max),
                    };
                    t.push(Ascensor {
                        y: inicio,
                        min,
                        max,
                    });
                }
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Pasto,
                });
            }
            // El hueco del nivel 4: la caja que lo tapa empieza alzada, como un muro.
            1 => {
                let (min, max) = (y - 275.0, y - 3.0);
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
                t.push(Ascensor {
                    y: min + azar(0.0, 60.0),
                    min,
                    max,
                });
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
            }
            // El trampolín del nivel 2: subir la caja y saltar el fuego desde arriba.
            2 => {
                t.push(Ascensor {
                    y,
                    min: y - azar(120.0, 180.0),
                    max: y,
                });
                t.push(Fuego { y });
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
            }
            // Las prensas del nivel 4: más y más rápidas.
            3 => {
                let max = y - SIERRA_PRENSA - SIERRA;
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
                t.push(Prensas {
                    y,
                    n: 1 + rand::gen_range(0, 1 + (d / 2).min(3)),
                    min: max - azar(170.0, 230.0),
                    max,
                    vel: (140.0 + 6.0 * d as f32 + azar(0.0, 20.0)).min(210.0),
                });
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
            }
            // El mar de fuego del nivel 3: subir la caja hasta la tabla que pasa por encima.
            4 => {
                let campo = azar(350.0, 400.0);
                let alto = azar(120.0, campo - FUEGO_ALTO - ALTO_TABLA - 10.0);
                t.push(Ascensor {
                    y: azar(alto, y),
                    min: alto - azar(0.0, 30.0),
                    max: y,
                });
                t.push(Tabla {
                    y: campo,
                    n: 3 + rand::gen_range(0, 1 + (d / 3).min(3)),
                    alto,
                    vel: (56.0 + 5.0 * d as f32 + azar(0.0, 20.0)).min(130.0),
                    x: rand::gen_range(0.0, 1.0),
                });
                y = azar(alto.max(300.0), 400.0);
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Piedra,
                });
            }
            // El suelo de sierras del nivel 5: llevar la caja de pasto hasta el otro lado.
            _ => {
                let alto = azar(200.0, 260.0);
                let prensas = (d / 4).min(2);
                let n = 3 + 2 * prensas + rand::gen_range(0, 2);
                t.push(Ascensor {
                    y,
                    min: alto - azar(0.0, 40.0),
                    max: y.max(alto),
                });
                t.push(Sierras {
                    n,
                    alto,
                    x: rand::gen_range(0.3, 1.0),
                    prensas,
                    desde: rand::gen_range(0, n - 2 * prensas),
                    rango: azar(150.0, 200.0),
                    vel: (110.0 + 6.0 * d as f32).min(190.0),
                });
                y = azar(alto.max(300.0), 400.0);
                t.push(Suelo {
                    y,
                    n: 1,
                    tipo: Tipo::Pasto,
                });
            }
        }
    }
    // El final: el diamante sobre una caja que hay que subir (nivel 1) o a un salto del suelo (4).
    let diamante = if moneda() {
        let (min, max) = (y - azar(120.0, 180.0), y);
        t.push(Ascensor {
            y: if moneda() { min } else { max },
            min,
            max,
        });
        min - R - azar(0.0, 30.0)
    } else {
        t.push(Suelo {
            y,
            n: 2,
            tipo: Tipo::Pasto,
        });
        y - R - azar(48.0, 62.0)
    };
    Plan {
        tramos: t,
        diamante,
    }
}

/// Saltando a toda velocidad desde el borde de una caja con el borde de arriba en `a`, la pelota
/// pasa sobre el fuego de la caja siguiente (con el borde de arriba en `y`).
fn salta_fuego(a: f32, y: f32) -> bool {
    let fuego = Rect::new(
        FUEGO_X - FUEGO_ANCHO / 2.0,
        y - FUEGO_ALTO,
        FUEGO_ANCHO,
        FUEGO_ALTO,
    );
    // Un poco por debajo de lo que da la pelota: el jugador no salta perfecto.
    let (mut p, mut v) = (vec2(-R / 2.0, a - R), vec2(0.9 * VMAX, -0.97 * SALTO));
    while p.x - R <= fuego.right() {
        v.y += G * DT;
        p += v * DT;
        if toca(fuego, p) || (p.x > 0.0 && p.y + R > y) || p.y > ALTO {
            return false;
        }
    }
    true
}

/// La pelota rodando a la altura `y` de `x0` a `x1` pasa bajo las prensas sin tocar una sierra si
/// sale en el momento justo (si espera antes de entrar).
fn cruza(prensas: &[Prensa], x0: f32, x1: f32, y: f32) -> bool {
    let lejos = R + SIERRA_MATA + 4.0;
    let periodo = prensas
        .iter()
        .map(|p| 2.0 * (p.max - p.min) / p.vel)
        .fold(0.0, f32::max);
    (0..=(periodo / 0.05) as u32).any(|k| {
        let (mut x, mut t) = (x0 - lejos, k as f32 * 0.05);
        while x < x1 + lejos {
            let pelota = vec2(x, y);
            if prensas
                .iter()
                .any(|p| p.sierras(t).iter().any(|s| s.distance(pelota) < lejos))
            {
                return false;
            }
            x += 0.92 * VMAX * DT;
            t += DT;
        }
        true
    })
}

/// El resolvedor: sigue de tramo en tramo las alturas (el borde de arriba de la caja) en las que
/// puede quedar parada la pelota, eligiendo la altura de cada caja arrastrable, y al final mira si
/// desde alguna llega al diamante.
fn resoluble(plan: &Plan) -> bool {
    // De la más alta (y menor) a la más baja.
    let mut alturas: Option<(f32, f32)> = None;
    for t in &plan.tramos {
        let (entra, sale) = match *t {
            Tramo::Suelo { y, .. } => (y, (y, y)),
            Tramo::Ascensor { min, max, .. } => (max, (min, max)),
            Tramo::Fuego { y } => {
                if !alturas.is_some_and(|(a, _)| salta_fuego(a, y)) {
                    return false;
                }
                (y, (y, y))
            }
            Tramo::Prensas { y, n, .. } => {
                if !cruza(&t.prensas(), 0.0, n as f32 * C, y - R) {
                    return false;
                }
                (y, (y, y))
            }
            Tramo::Tabla { y, alto, .. } => {
                // La tabla pasa por encima del fuego.
                if alto + ALTO_TABLA > y - FUEGO_ALTO - 8.0 {
                    return false;
                }
                (alto, (alto, alto))
            }
            Tramo::Sierras { alto, .. } => {
                // Entre prensa y prensa hay una columna libre: se pasan de a una.
                let prensas = t.prensas();
                if !prensas
                    .iter()
                    .all(|p| cruza(std::slice::from_ref(p), p.x, p.x + C, alto - R))
                {
                    return false;
                }
                (alto, (alto, alto))
            }
        };
        // Desde lo más alto se puede bajar a cualquier parte, y subir solo un escalón.
        if !alturas.is_none_or(|(a, _)| a <= entra + ESCALON) {
            return false;
        }
        alturas = Some(sale);
    }
    // Parada en c, el centro de la pelota va de c - R a c - R - ALTURA_SALTO saltando.
    let Some((a, b)) = alturas else { return false };
    let d = plan.diamante;
    a.max(d + R - TOQUE + 4.0) <= b.min(d + R + ALTURA_SALTO + TOQUE - 8.0)
}

/// Las cajas, las sierras y el fuego de un plan, de izquierda a derecha desde x = 0.
fn construir(plan: &Plan) -> Nivel {
    let mut n = Nivel {
        limite: LIMITE,
        ..Default::default()
    };
    let caja = |n: &mut Nivel, x: f32, y: f32, tipo: Tipo, mov: Mov| {
        n.cajas.push(Caja {
            r: Rect::new(x, y, C, ALTO_CAJA),
            tipo,
            mov,
        });
        n.cajas.len() - 1
    };
    let sierras = |n: &mut Nivel, i: usize, bajo: f32| {
        for dx in [-SIERRA_DX, SIERRA_DX] {
            n.sierras.push(Pegado {
                rel: vec2(C / 2.0 + dx, bajo),
                caja: Some(i),
            });
        }
    };
    let mut x = 0.0;
    for (k, t) in plan.tramos.iter().enumerate() {
        match *t {
            Tramo::Suelo { y, n: m, tipo } => {
                for j in 0..m {
                    let i = caja(&mut n, x + j as f32 * C, y, tipo, Mov::Fija);
                    // Pasto y rocas encima, como en los originales.
                    let tam = azar(36.0, 70.0);
                    let deco = match rand::gen_range(0, 5) {
                        0 | 1 => Some(Deco::Planta),
                        2 => Some(Deco::Roca),
                        _ => None,
                    };
                    if let Some(deco) = deco {
                        let en = vec2(x + j as f32 * C + azar(30.0, C - 30.0), y);
                        let a = n.pegar(en, Some(i));
                        n.adornos.push((deco, a, tam));
                    }
                }
            }
            Tramo::Ascensor { y, min, max } => {
                let mov = Mov::Arrastre {
                    vertical: true,
                    min,
                    max,
                };
                caja(&mut n, x, y, Tipo::Pasto, mov);
            }
            Tramo::Fuego { y } => {
                caja(&mut n, x, y, Tipo::Piedra, Mov::Fija);
                n.fuegos.push(Rect::new(
                    x + FUEGO_X - FUEGO_ANCHO / 2.0,
                    y - FUEGO_ALTO,
                    FUEGO_ANCHO,
                    FUEGO_ALTO,
                ));
            }
            Tramo::Prensas { y, n: m, .. } => {
                for j in 0..m {
                    caja(&mut n, x + j as f32 * C, y, Tipo::Piedra, Mov::Fija);
                }
            }
            Tramo::Tabla {
                y,
                n: m,
                alto,
                vel,
                x: fx,
            } => {
                let ancho = m as f32 * C;
                for j in 0..m {
                    caja(&mut n, x + j as f32 * C, y, Tipo::Piedra, Mov::Fija);
                }
                let mut f = x + 40.0;
                while f < x + ancho - 30.0 {
                    n.fuegos.push(Rect::new(
                        f - FUEGO_ANCHO / 2.0,
                        y - FUEGO_ALTO,
                        FUEGO_ANCHO,
                        FUEGO_ALTO,
                    ));
                    f += azar(100.0, 130.0);
                }
                let (min, max) = (x + 12.0, x + ancho - 12.0 - ANCHO_TABLA);
                let inicio = (min + fx * (max - min)).round();
                n.cajas.push(Caja {
                    r: Rect::new(inicio, alto, ANCHO_TABLA, ALTO_TABLA),
                    tipo: Tipo::Madera,
                    mov: Mov::Vaiven {
                        vertical: false,
                        min,
                        max,
                        vel,
                        inicio,
                        hacia_max: moneda(),
                    },
                });
            }
            Tramo::Sierras {
                n: m, alto, x: fx, ..
            } => {
                let ancho = m as f32 * C;
                for j in 0..m {
                    let i = caja(
                        &mut n,
                        x + j as f32 * C,
                        SUELO_SIERRAS,
                        Tipo::Madera,
                        Mov::Fija,
                    );
                    sierras(&mut n, i, SIERRA_SUELO);
                }
                let (min, max) = (x + 12.0, x + ancho - 12.0 - ANCHO_TABLA);
                n.cajas.push(Caja {
                    r: Rect::new(
                        (min + fx * (max - min)).round(),
                        alto,
                        ANCHO_TABLA,
                        ALTO_TABLA,
                    ),
                    tipo: Tipo::Pasto,
                    mov: Mov::Arrastre {
                        vertical: false,
                        min,
                        max,
                    },
                });
            }
        }
        for p in t.prensas() {
            let mov = Mov::Vaiven {
                vertical: true,
                min: p.min,
                max: p.max,
                vel: p.vel,
                inicio: p.inicio,
                hacia_max: false,
            };
            let i = caja(&mut n, x + p.x, p.inicio, Tipo::Madera, mov);
            sierras(&mut n, i, SIERRA_PRENSA);
        }
        if k == 0 {
            n.pelota = vec2(C / 2.0, n.cajas[0].r.y - R);
            if moneda() {
                n.adornos.push((
                    Deco::Arbol,
                    Pegado {
                        rel: vec2(-30.0, n.cajas[0].r.y),
                        caja: None,
                    },
                    azar(260.0, 400.0),
                ));
            }
        }
        x += t.columnas() as f32 * C;
    }
    n.diamante = vec2(x - C / 2.0, plan.diamante);
    n
}

fn nivel(numero: u32) -> Nivel {
    if numero <= 5 {
        originales().swap_remove(numero as usize - 1)
    } else {
        construir(&generar(numero))
    }
}

// ---------------------------------------------------------------------------------------------

pub struct GoBall {
    /// El nivel que se juega (desde 1), cómo empieza (para repetirlo) y cómo va.
    numero: u32,
    plantilla: Nivel,
    n: Nivel,
    /// Segundos desde que empezó el nivel: mueven lo que va y viene.
    t: f32,
    pos: Vec2,
    vel: Vec2,
    giro: f32,
    /// La caja en la que está apoyada la pelota (la lleva si se mueve).
    apoyo: Option<usize>,
    arriba_antes: bool,
    a_antes: bool,
    /// Con Z apretada se movió la caja (al soltarla no cambia de caja).
    z_movio: bool,
    /// Se usó el teclado para las cajas: se marca la elegida.
    teclado: bool,
    elegida: Option<usize>,
    /// La caja que arrastra el puntero y su distancia al puntero.
    agarrada: Option<(usize, f32)>,
    camara: f32,
    vidas: u32,
    puntos: u32,
    muerto: Option<f32>,
    estallo: bool,
    ganado: Option<f32>,
    tiempo: f32,
    chispas: Vec<(Vec2, Vec2, f32, Color)>,
}

impl GoBall {
    fn nuevo() -> Self {
        let plantilla = nivel(1);
        let mut juego = Self {
            numero: 1,
            n: plantilla.clone(),
            plantilla,
            t: 0.0,
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            giro: 0.0,
            apoyo: None,
            arriba_antes: false,
            a_antes: false,
            z_movio: false,
            teclado: false,
            elegida: None,
            agarrada: None,
            camara: 0.0,
            vidas: VIDAS,
            puntos: 0,
            muerto: None,
            estallo: false,
            ganado: None,
            tiempo: 0.0,
            chispas: Vec::new(),
        };
        juego.empezar();
        juego
    }

    /// El nivel desde el principio.
    fn empezar(&mut self) {
        self.n = self.plantilla.clone();
        self.t = 0.0;
        self.pos = self.n.pelota;
        self.vel = Vec2::ZERO;
        self.apoyo = None;
        self.elegida = None;
        self.agarrada = None;
        self.muerto = None;
        self.estallo = false;
        self.ganado = None;
        self.camara = self.objetivo_camara();
    }

    fn objetivo_camara(&self) -> f32 {
        const MARGEN: f32 = 20.0;
        let (x0, x1) = self.n.extension();
        if x1 - x0 + 2.0 * MARGEN <= ANCHO {
            (x0 + x1 - ANCHO) / 2.0
        } else {
            (self.pos.x - ANCHO * 0.4).clamp(x0 - MARGEN, x1 + MARGEN - ANCHO)
        }
    }

    /// Las cajas que se arrastran, de izquierda a derecha.
    fn movibles(&self) -> Vec<usize> {
        let mut m: Vec<usize> = (0..self.n.cajas.len())
            .filter(|&i| self.n.cajas[i].arrastrable().is_some())
            .collect();
        m.sort_by(|&a, &b| self.n.cajas[a].r.x.total_cmp(&self.n.cajas[b].r.x));
        m
    }

    /// La caja que mueve el teclado: la elegida con Z o la primera que la pelota no dejó atrás.
    fn elegida(&self) -> Option<usize> {
        self.elegida.or_else(|| {
            let m = self.movibles();
            m.iter()
                .copied()
                .find(|&i| self.n.cajas[i].r.right() > self.pos.x - R)
                .or(m.last().copied())
        })
    }

    fn arrastrar(&mut self, e: &Entrada) {
        let cam = vec2(self.camara, 0.0);
        let coord = |c: &Caja, p: Vec2| {
            if c.arrastrable() == Some(true) {
                (c.r.y, p.y)
            } else {
                (c.r.x, p.x)
            }
        };
        if let (true, Some(p)) = (e.toque, e.puntero) {
            let p = p + cam;
            let cerca =
                |r: Rect| Rect::new(r.x - 12.0, r.y - 12.0, r.w + 24.0, r.h + 24.0).contains(p);
            self.agarrada = self
                .movibles()
                .into_iter()
                .find(|&i| cerca(self.n.cajas[i].r))
                .map(|i| {
                    let (c, q) = coord(&self.n.cajas[i], p);
                    (i, c - q)
                });
            if self.agarrada.is_some() {
                sonar("caja");
            }
        }
        let objetivo = match (self.agarrada, e.puntero) {
            (Some((i, d)), Some(p)) => Some((i, coord(&self.n.cajas[i], p + cam).1 + d)),
            _ => {
                self.agarrada = None;
                let flechas = vec2(
                    e.derecha as i32 as f32 - e.izquierda as i32 as f32,
                    e.abajo as i32 as f32 - e.arriba as i32 as f32,
                );
                let mut objetivo = None;
                if e.a && flechas != Vec2::ZERO {
                    (self.z_movio, self.teclado) = (true, true);
                    if let Some(i) = self.elegida() {
                        let c = &self.n.cajas[i];
                        let (actual, d) = coord(c, flechas);
                        objetivo = Some((i, actual + d * VEL_CAJA * DT));
                    }
                }
                // Z apretada y soltada sin mover nada: la caja siguiente.
                if !e.a && self.a_antes && !self.z_movio {
                    let m = self.movibles();
                    let k = self
                        .elegida()
                        .and_then(|a| m.iter().position(|&i| i == a))
                        .map_or(0, |k| (k + 1) % m.len());
                    self.elegida = m.get(k).copied();
                    self.teclado = true;
                }
                objetivo
            }
        };
        if !e.a {
            self.z_movio = false;
        }
        self.a_antes = e.a;
        let Some((i, meta)) = objetivo else { return };
        let c = &mut self.n.cajas[i];
        let Mov::Arrastre { vertical, min, max } = c.mov else {
            return;
        };
        let actual = if vertical { c.r.y } else { c.r.x };
        let nuevo = actual + (meta.clamp(min, max) - actual).clamp(-VEL_CAJA * DT, VEL_CAJA * DT);
        if vertical {
            c.r.y = nuevo;
        } else {
            c.r.x = nuevo;
        }
    }

    /// Mueve las cajas y devuelve cuánto se movió cada una.
    fn mover_cajas(&mut self, e: &Entrada) -> Vec<Vec2> {
        let antes: Vec<Vec2> = self.n.cajas.iter().map(|c| c.r.point()).collect();
        for c in &mut self.n.cajas {
            if let Mov::Vaiven {
                vertical,
                min,
                max,
                vel,
                inicio,
                hacia_max,
            } = c.mov
            {
                let v = vaiven(min, max, inicio, hacia_max, vel, self.t);
                if vertical {
                    c.r.y = v;
                } else {
                    c.r.x = v;
                }
            }
        }
        self.arrastrar(e);
        self.n
            .cajas
            .iter()
            .zip(antes)
            .map(|(c, a)| c.r.point() - a)
            .collect()
    }

    /// Saca a la pelota de las cajas y dice en cuál quedó apoyada.
    fn chocar(&mut self) {
        let mut apoyo = None;
        for _ in 0..2 {
            for (i, c) in self.n.cajas.iter().enumerate() {
                let r = c.r;
                let q = self.pos.clamp(r.point(), r.point() + r.size());
                let dist = self.pos.distance(q);
                if dist >= R {
                    continue;
                }
                // Con el centro dentro (una caja que sube de golpe) sale por arriba, como en el original.
                let n = if dist > 0.01 {
                    (self.pos - q) / dist
                } else {
                    vec2(0.0, -1.0)
                };
                self.pos = if dist > 0.01 {
                    q + n * R
                } else {
                    vec2(self.pos.x, r.y - R)
                };
                self.vel -= n * self.vel.dot(n).min(0.0);
                if n.y < -0.6 {
                    apoyo = Some(i);
                }
            }
        }
        self.apoyo = apoyo;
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

    fn morir(&mut self, estalla: bool) {
        self.muerto = Some(0.0);
        self.vidas -= 1;
        self.agarrada = None;
        if estalla {
            sonar("explosion");
            self.estallo = true;
            self.chispazo(self.pos, 30, ORANGE);
            self.chispazo(self.pos, 12, WHITE);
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
            if *t > MUERTE && self.vidas > 0 {
                self.empezar();
            } else if !self.estallo {
                self.vel.y += G * DT;
                self.pos += self.vel * DT;
            }
            return;
        }
        if let Some(t) = &mut self.ganado {
            *t += DT;
            if *t > FUNDIDO {
                self.numero += 1;
                self.plantilla = nivel(self.numero);
                self.empezar();
            }
            return;
        }
        self.t += DT;

        let movidas = self.mover_cajas(e);
        if let Some(i) = self.apoyo {
            self.pos += movidas[i];
        }
        // Rueda acelerando poco a poco, como la Bola original; salta solo apoyada en una caja. Con Z
        // apretada las flechas son para la caja.
        let manda = !e.a;
        let dir = if manda {
            e.derecha as i32 as f32 - e.izquierda as i32 as f32
        } else {
            0.0
        };
        if dir != 0.0 {
            self.vel.x = (self.vel.x + dir * ACEL * DT).clamp(-VMAX, VMAX);
        } else if self.apoyo.is_some() {
            self.vel.x -= self.vel.x.signum() * (ROCE * DT).min(self.vel.x.abs());
        }
        let salta = (e.arriba && !self.arriba_antes && manda) || e.b_pulsado;
        self.arriba_antes = e.arriba;
        if salta && self.apoyo.is_some() {
            sonar("rebote");
            self.vel.y = -SALTO;
        }
        self.vel.y = (self.vel.y + G * DT).min(900.0);
        let antes = self.pos.x;
        self.pos += self.vel * DT;
        self.chocar();
        self.giro += (self.pos.x - antes) / R;

        let p = self.pos;
        let quema = self
            .n
            .fuegos
            .iter()
            .any(|f| toca(Rect::new(f.x + 4.0, f.y + 4.0, f.w - 8.0, f.h - 4.0), p));
        let corta = self
            .n
            .sierras
            .iter()
            .any(|s| self.n.donde(s).distance(p) < R + SIERRA_MATA);
        if quema || corta {
            self.morir(true);
        } else if p.y > self.n.limite {
            self.morir(false);
        } else if p.distance(self.n.diamante) < R + TOQUE {
            sonar("objetivo");
            self.ganado = Some(0.0);
            self.puntos += 1;
            self.chispazo(self.n.diamante, 30, YELLOW);
        }
        self.camara += (self.objetivo_camara() - self.camara) * (6.0 * DT).min(1.0);
    }

    fn dibujar(&self, l: &Lienzo) {
        clear_background(Color::from_hex(0x9be0f5));
        // El sol fuerte del original y sus nubes, que van y vienen.
        for (r, a) in [(300.0, 0.25), (170.0, 0.5), (90.0, 0.7)] {
            draw_poly(
                ANCHO / 2.0,
                -30.0,
                64,
                r,
                0.0,
                Color::new(1.0, 1.0, 0.93, a),
            );
        }
        for k in 0..6 {
            let x = (k as f32 * 230.0 + self.tiempo * 12.0 - self.camara * 0.2).rem_euclid(1380.0)
                - 160.0;
            let y = 70.0 + (k % 3) as f32 * 45.0;
            for (dx, dy, r) in [(-34.0, 6.0, 24.0), (0.0, -6.0, 32.0), (36.0, 6.0, 22.0)] {
                draw_circle(x + dx, y + dy, r, Color::new(1.0, 1.0, 1.0, 0.8));
            }
        }
        let cam = vec2(self.camara, 0.0);
        let n = &self.n;

        // Los árboles, al fondo.
        for (tipo, a, tam) in &n.adornos {
            if *tipo == Deco::Arbol {
                let pie = n.donde(a) - cam;
                let tronco = Color::from_hex(0xa08060);
                draw_rectangle(
                    pie.x - tam * 0.03,
                    pie.y - tam * 0.6,
                    tam * 0.06,
                    tam * 0.6,
                    tronco,
                );
                for (dx, dy, r) in [(-0.14, 0.62, 0.17), (0.13, 0.66, 0.16), (0.0, 0.8, 0.2)] {
                    draw_circle(
                        pie.x + dx * tam,
                        pie.y - dy * tam,
                        r * tam,
                        Color::new(0.74, 0.88, 0.45, 0.95),
                    );
                }
            }
        }
        // Las sierras van detrás de las cajas: asoman bajo las prensas y sobre el suelo.
        for s in &n.sierras {
            let c = n.donde(s) - cam;
            let giro = self.tiempo * 240.0;
            let acero = Color::from_hex(0xc9ced6);
            for k in 0..6 {
                draw_poly(c.x, c.y, 3, SIERRA, giro + k as f32 * 20.0, acero);
            }
            draw_circle(c.x, c.y, SIERRA * 0.72, Color::from_hex(0xe4e8ee));
            draw_circle(c.x, c.y, SIERRA * 0.18, Color::from_hex(0x6a6a6a));
        }

        let marcada = self
            .agarrada
            .map(|a| a.0)
            .or(self.elegida().filter(|_| self.teclado));
        for (i, c) in n.cajas.iter().enumerate() {
            dibujar_caja(c, c.r.x - self.camara, Some(i) == marcada);
        }

        for (tipo, a, tam) in &n.adornos {
            let pie = n.donde(a) - cam;
            match tipo {
                Deco::Planta => {
                    let t = tam.clamp(28.0, 110.0);
                    l.sprite(PASTO, pie - vec2(0.0, t * 0.45), t);
                }
                Deco::Roca => {
                    let t = tam.clamp(30.0, 90.0);
                    l.sprite(PIEDRA, pie - vec2(0.0, t * 0.38), t);
                }
                Deco::Caja => {
                    let t = tam * 0.8;
                    l.sprite(CAJA, pie - vec2(0.0, t / 2.0), t);
                }
                Deco::Arbol => {}
            }
        }

        // El fuego era un sistema de partículas que teñía una llama blanca: tres capas que laten.
        let capas = [
            (1.0, Color::from_hex(0xff5a1f)),
            (0.72, Color::from_hex(0xffa024)),
            (0.45, Color::from_hex(0xffe36b)),
        ];
        for (k, f) in n.fuegos.iter().enumerate() {
            let pie = vec2(f.center().x - self.camara, f.bottom() + 6.0);
            for (j, (escala, color)) in capas.iter().enumerate() {
                let alto =
                    escala * f.h * (1.15 + 0.08 * (self.tiempo * 11.0 + (k * 3 + j) as f32).sin());
                let espejo = (self.tiempo * 8.0 + j as f32 + k as f32) as i32 % 2 == 0;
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

        if self.ganado.is_none() {
            // Gira de un lado a otro (iTween RotateBy con pingPong) y brilla.
            let d = n.diamante - cam + vec2(0.0, (self.tiempo * 2.5).sin() * 4.0);
            draw_circle(d.x, d.y, 40.0, Color::new(1.0, 1.0, 0.4, 0.25));
            l.sprite_ex(
                DIAMANTE,
                d,
                60.0,
                (self.tiempo * 1.6).sin() * 0.5,
                false,
                WHITE,
            );
        }
        if !self.estallo {
            l.sprite_ex(BOLA, self.pos - cam, 2.0 * R + 2.0, self.giro, false, WHITE);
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

        // El nivel y las vidas, arriba a la izquierda.
        draw_rectangle(16.0, 14.0, 150.0, 64.0, Color::new(0.0, 0.0, 0.0, 0.3));
        l.texto(
            &format!("NIVEL {}", self.numero),
            vec2(91.0, 32.0),
            24.0,
            WHITE,
        );
        for i in 0..VIDAS {
            let color = if i < self.vidas {
                WHITE
            } else {
                Color::new(0.0, 0.0, 0.0, 0.35)
            };
            l.sprite_ex(
                BOLA,
                vec2(55.0 + i as f32 * 36.0, 60.0),
                26.0,
                0.0,
                false,
                color,
            );
        }

        // El fundido a blanco de Transicion al ganar, y de vuelta al empezar.
        let blanco = match self.ganado {
            Some(t) => t / FUNDIDO,
            None => 1.0 - self.t / 0.4,
        };
        if blanco > 0.0 {
            draw_rectangle(
                0.0,
                0.0,
                ANCHO,
                ALTO,
                Color::new(1.0, 1.0, 1.0, blanco.min(1.0)),
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.vidas == 0 && self.muerto.is_some_and(|t| t > MUERTE)
    }
}

/// Una caja vista de frente, en tonos planos: tierra con pasto, piedra con hiedra o madera.
fn dibujar_caja(c: &Caja, x: f32, marcada: bool) {
    let Rect { y, w, h, .. } = c.r;
    let borde = match c.tipo {
        Tipo::Pasto => {
            draw_rectangle(x, y, w, h, Color::from_hex(0xdcb67c));
            for k in 1..4 {
                let gy = y + h * k as f32 / 4.0;
                draw_line(
                    x + w * 0.2,
                    gy,
                    x + w * 0.45,
                    gy + 8.0,
                    2.0,
                    Color::from_hex(0xc49c64),
                );
            }
            let pasto = (h * 0.22).min(22.0);
            draw_rectangle(x, y, w, pasto, Color::from_hex(0x6cc644));
            draw_rectangle(x, y + pasto, w, 5.0, Color::from_hex(0x4c9a30));
            Color::from_hex(0x8a6a40)
        }
        Tipo::Piedra => {
            draw_rectangle(x, y, w, h, Color::from_hex(0xb4bcaa));
            // Manchas de hiedra que no cambian con la caja.
            for k in 0..4 {
                let s = |f: f32| ((c.r.x + c.r.y) * 0.013 + k as f32 * f).sin() * 0.5 + 0.5;
                draw_circle(
                    x + s(1.7) * w,
                    y + 24.0 + s(2.9) * (h - 40.0),
                    12.0 + s(4.1) * 16.0,
                    Color::new(0.36, 0.62, 0.28, 0.6),
                );
            }
            draw_rectangle(x, y, w, 12.0, Color::from_hex(0x6cc644));
            Color::from_hex(0x6f7a68)
        }
        Tipo::Madera => {
            draw_rectangle(x, y, w, h, Color::from_hex(0xc8a06a));
            let tablas = (w / 27.0).round().max(2.0);
            for k in 1..tablas as i32 {
                let xk = x + k as f32 * w / tablas;
                draw_line(xk, y, xk, y + h, 2.0, Color::from_hex(0x9c7440));
            }
            Color::from_hex(0x7a5530)
        }
    };
    draw_rectangle_lines(x, y, w, h, 3.0, borde);
    // Las que se arrastran llevan flechas; la que mueve el teclado o el puntero, un marco.
    if let Some(vertical) = c.arrastrable() {
        let m = vec2(x + w / 2.0, y + h.min(140.0) / 2.0);
        let col = Color::new(1.0, 1.0, 1.0, 0.8);
        let (a, b) = if vertical {
            (vec2(0.0, 1.0), vec2(1.0, 0.0))
        } else {
            (vec2(1.0, 0.0), vec2(0.0, 1.0))
        };
        for s in [-1.0, 1.0] {
            draw_triangle(
                m + a * s * 30.0,
                m + a * s * 14.0 + b * 12.0,
                m + a * s * 14.0 - b * 12.0,
                col,
            );
        }
        draw_line(
            m.x - a.x * 14.0,
            m.y - a.y * 14.0,
            m.x + a.x * 14.0,
            m.y + a.y * 14.0,
            6.0,
            col,
        );
    }
    if marcada {
        draw_rectangle_lines(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 5.0, YELLOW);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pasos(j: &mut GoBall, n: usize, e: Entrada) {
        for _ in 0..n {
            j.paso(&e);
        }
    }

    #[test]
    fn los_cinco_niveles_originales() {
        let niveles = originales();
        assert_eq!(niveles.len(), 5);
        for (k, n) in niveles.iter().enumerate() {
            assert!(n.cajas.len() >= 3, "nivel {}", k + 1);
            assert!(n.cajas.iter().any(|c| c.arrastrable().is_some()));
            // La pelota empieza sobre una caja y el diamante está en la pantalla.
            assert!(n.cajas.iter().any(|c| c.r.x <= n.pelota.x
                && n.pelota.x <= c.r.right()
                && (c.r.y - R - n.pelota.y).abs() < 4.0));
            assert!((0.0..ALTO).contains(&n.diamante.y));
            assert_eq!(n.limite, LIMITE);
        }
        let cuenta = |n: &Nivel, f: fn(&Caja) -> bool| n.cajas.iter().filter(|c| f(c)).count();
        // Nivel 1: tres cajas de pasto, todas arrastrables.
        assert_eq!(cuenta(&niveles[0], |c| c.arrastrable() == Some(true)), 3);
        // Niveles 2 y 3: fuego (seis llamas en el 3) y la tabla que va y viene en el 3.
        assert_eq!(niveles[1].fuegos.len(), 1);
        assert_eq!(niveles[2].fuegos.len(), 6);
        assert_eq!(
            cuenta(&niveles[2], |c| matches!(
                c.mov,
                Mov::Vaiven {
                    vertical: false,
                    ..
                }
            )),
            1
        );
        // Nivel 4: tres prensas con dos sierras cada una. Nivel 5: dos prensas, el suelo de sierras
        // y la caja que se arrastra de lado.
        assert_eq!(
            cuenta(&niveles[3], |c| matches!(
                c.mov,
                Mov::Vaiven { vertical: true, .. }
            )),
            3
        );
        assert_eq!(niveles[3].sierras.len(), 6);
        assert_eq!(niveles[4].sierras.len(), 12);
        assert_eq!(cuenta(&niveles[4], |c| c.arrastrable() == Some(false)), 1);
        assert!(niveles[3].sierras.iter().all(|s| s.caja.is_some()));
    }

    #[test]
    fn los_niveles_nuevos_se_pueden_pasar_y_caben() {
        rand::srand(7);
        let mut primeros = 0;
        for numero in 6..56 {
            let d = numero - 5;
            primeros += (0..10).filter(|_| resoluble(&intento(d))).count();
            let plan = generar(numero);
            assert!(resoluble(&plan), "nivel {numero}: {:?}", plan.tramos);
            assert!(plan.tramos.len() >= 4, "nivel {numero} es el de reserva");
            let n = construir(&plan);
            assert!((40.0..=400.0).contains(&n.diamante.y));
            assert!((n.pelota.y - n.cajas[0].r.y + R).abs() < 0.1);
            for c in &n.cajas {
                assert!(c.r.y < 420.0 && c.r.y > -260.0, "nivel {numero}: {c:?}");
                if let Mov::Arrastre {
                    vertical: true,
                    min,
                    max,
                } = c.mov
                {
                    assert!(min >= 20.0 && max <= 405.0 && (min..=max).contains(&c.r.y));
                }
            }
            for f in &n.fuegos {
                assert!(f.y > 0.0 && f.bottom() <= SUELO_SIERRAS + 20.0);
            }
            let (x0, x1) = n.extension();
            assert!(x0 > -100.0 && x1 < 9000.0);
        }
        // Que el resolvedor no tape un generador roto: al menos un tercio sale a la primera.
        assert!(primeros > 50 * 10 / 3, "{primeros} de 500");
    }

    #[test]
    fn el_resolvedor_rechaza_lo_imposible() {
        let suelo = |y| Tramo::Suelo {
            y,
            n: 1,
            tipo: Tipo::Piedra,
        };
        let plan = |tramos: Vec<Tramo>, diamante| Plan { tramos, diamante };
        // Un muro de 100 px no se salta; uno de 40, sí.
        assert!(!resoluble(&plan(
            vec![suelo(380.0), suelo(280.0)],
            280.0 - R
        )));
        assert!(resoluble(&plan(
            vec![suelo(380.0), suelo(340.0)],
            340.0 - R
        )));
        // El fuego no se salta desde su misma altura, pero sí desde una caja alzada.
        let fuego = vec![suelo(380.0), Tramo::Fuego { y: 380.0 }, suelo(380.0)];
        assert!(!resoluble(&plan(fuego, 380.0 - R)));
        let alzada = Tramo::Ascensor {
            y: 380.0,
            min: 230.0,
            max: 380.0,
        };
        let fuego = vec![
            suelo(380.0),
            alzada,
            Tramo::Fuego { y: 380.0 },
            suelo(380.0),
        ];
        assert!(resoluble(&plan(fuego, 380.0 - R)));
        // El diamante muy alto no se alcanza.
        assert!(!resoluble(&plan(vec![suelo(380.0)], 380.0 - R - 120.0)));
    }

    /// Un nivel de prueba con cajas fijas de 160 px (x, y del borde de arriba).
    fn de_prueba(cajas: &[(f32, f32)]) -> GoBall {
        let mut j = GoBall::nuevo();
        j.plantilla = Nivel {
            pelota: vec2(cajas[0].0 + 40.0, cajas[0].1 - R),
            diamante: vec2(-500.0, 0.0),
            limite: LIMITE,
            cajas: cajas
                .iter()
                .map(|&(x, y)| Caja {
                    r: Rect::new(x, y, C, ALTO_CAJA),
                    tipo: Tipo::Piedra,
                    mov: Mov::Fija,
                })
                .collect(),
            ..Default::default()
        };
        j.empezar();
        j
    }

    #[test]
    fn la_pelota_sube_el_escalon_que_da_el_resolvedor() {
        let mut j = de_prueba(&[(0.0, 400.0), (C, 400.0 - ESCALON)]);
        let derecha = Entrada {
            derecha: true,
            ..Default::default()
        };
        // Salta a unos 60 px del borde, ya a toda velocidad.
        while j.pos.x < 100.0 {
            pasos(&mut j, 1, derecha);
        }
        pasos(
            &mut j,
            1,
            Entrada {
                derecha: true,
                b_pulsado: true,
                ..Default::default()
            },
        );
        pasos(&mut j, 60, derecha);
        assert_eq!(j.apoyo, Some(1));
        assert!(j.pos.x > C + R);
    }

    #[test]
    fn z_y_flecha_suben_la_caja_con_la_pelota() {
        let mut j = GoBall::nuevo();
        // Nivel 1: la pelota está sobre la primera caja, que es la que mueve el teclado.
        pasos(&mut j, 30, Entrada::default());
        let y = j.n.cajas[0].r.y;
        let subir = Entrada {
            a: true,
            arriba: true,
            ..Default::default()
        };
        pasos(&mut j, 30, subir);
        assert!(j.n.cajas[0].r.y < y - 100.0);
        assert_eq!(j.apoyo, Some(0));
        assert!((j.pos.y - (j.n.cajas[0].r.y - R)).abs() < 2.0);
    }

    #[test]
    fn el_nivel_1_se_pasa_como_en_el_original() {
        let mut j = GoBall::nuevo();
        let e = |f: fn(&mut Entrada)| {
            let mut e = Entrada::default();
            f(&mut e);
            e
        };
        pasos(&mut j, 30, Entrada::default());
        // Z sola: la caja del medio (alzada como un muro); Z + ↓ la baja.
        pasos(&mut j, 2, e(|e| e.a = true));
        pasos(&mut j, 1, Entrada::default());
        assert_eq!(j.elegida, Some(1));
        pasos(&mut j, 60, e(|e| (e.a, e.abajo) = (true, true)));
        pasos(&mut j, 1, Entrada::default());
        // Rodar hasta la tercera caja saltando el escaloncito.
        for k in 0..200 {
            if j.pos.x > 285.0 {
                break;
            }
            pasos(&mut j, 1, e(|e| e.derecha = true));
            if k % 30 == 0 {
                pasos(&mut j, 1, e(|e| (e.derecha, e.b_pulsado) = (true, true)));
            }
        }
        pasos(&mut j, 60, Entrada::default());
        assert_eq!(j.apoyo, Some(2), "{:?}", j.pos);
        // Z sola: la tercera caja; Z + ↑ la sube con la pelota hasta el diamante.
        pasos(&mut j, 2, e(|e| e.a = true));
        pasos(&mut j, 1, Entrada::default());
        pasos(&mut j, 60, e(|e| (e.a, e.arriba) = (true, true)));
        assert_eq!(j.puntos(), 1);
        pasos(&mut j, 70, Entrada::default());
        assert_eq!(j.numero, 2);
    }

    #[test]
    fn tres_caidas_terminan_la_partida() {
        let mut j = GoBall::nuevo();
        for vida in (0..VIDAS).rev() {
            j.pos = vec2(-400.0, LIMITE + 10.0);
            pasos(&mut j, 1, Entrada::default());
            assert_eq!(j.vidas, vida);
            assert!(!j.terminado());
            pasos(&mut j, 70, Entrada::default());
        }
        assert!(j.terminado());
        assert_eq!((j.puntos(), j.numero), (0, 1));
    }

    #[test]
    fn el_vaiven_da_la_vuelta_en_los_extremos() {
        // Empieza abajo «bajando», como las prensas del nivel 4: sube enseguida.
        assert!(vaiven(0.0, 100.0, 100.0, true, 50.0, 0.5) < 100.0);
        assert_eq!(vaiven(0.0, 100.0, 100.0, false, 50.0, 2.0), 0.0);
        assert_eq!(vaiven(0.0, 100.0, 100.0, false, 50.0, 4.0), 100.0);
    }
}
