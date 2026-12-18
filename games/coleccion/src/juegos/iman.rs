// IMAN (2009): plataformas de XNA en las que un niño usa el imán de su mochila para atraer cajas y
// para colgarse de plataformas que suben y bajan. La partida empieza con los dos escenarios del
// original tal cual (niveles/iman.txt, extraído de games/iman por tools/niveles/iman.py) y sigue con
// niveles generados con las mismas piezas: muros que se suben con las soluciones de esos escenarios
// (arrastrar una caja o un barril y usarlo de escalón, bajar con el imán la caja del borde del muro,
// trepar vigas, subirse a un ascensor o colgarse de él con el imán hacia arriba), cada vez más
// muros, más altos y con menos tiempo. El original no tenía muerte: aquí cada nivel tiene un reloj y,
// si se acaba (o el jugador se rinde manteniendo abajo), se pierde una de las 3 vidas y el nivel
// vuelve a empezar. Un punto por nivel completado.

use macroquad::prelude::*;
use macroquad::rand::gen_range;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego, sonar, sostener};

pub const FICHA: Ficha = Ficha {
    slug: "iman",
    titulo: "Magnet",
    artwork: (0, 1),
    unit: "levels",
    hint: "Arrows to move    X to jump    Z for magnet",
    touch_hint: "Move with the pad    B to jump    A for magnet",
    anio: 2009,
    ayuda: "Hold Z for the magnet, X to jump, Down to give up.",
    color: Color::new(0.27, 0.52, 0.78, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "JUMP",
            },
            Boton {
                letra: "A",
                etiqueta: "MAGNET",
            },
        ],
        start: None,
        zonas: &[],
    },
    outlined: &[],
    atlas: include_bytes!("../../assets/iman.png"),
    nuevo: || Box::new(Iman::nuevo()),
};

// Sprite slots in assets/iman.png. The unflipped poses face right.
const CAMINA: [usize; 4] = [0, 1, 2, 3];
const QUIETO: usize = 4;
const APEX: usize = 5;
const RISE: usize = 12;
const FALL: usize = 13;
const LAND: usize = 14;
const AIM: usize = 28;
const HANG: [usize; 2] = [29, 30];
const BRACE: usize = 31;
const STRIDE: f32 = 72.;
const CAJA: usize = 7;
const BALANCE: usize = 11;
const FLAG: usize = 10;
const RAIL_INSET: f32 = 20.;

// The six full-width strips under the four rows of character sprites.
#[derive(Clone, Copy)]
enum Material {
    Turf,
    Sandstone,
    Beam,
    Lift,
    Deck,
    Panel,
}

impl Material {
    fn draw(self, l: &Lienzo, r: Rect) {
        let src = Rect::new(0.5, 512.5 + self as u8 as f32 * 64., 511., 63.);
        // Keep the entire top lip and both end bolts on short platforms.
        let (width, height) = match self {
            Self::Turf => (168., r.h),
            Self::Sandstone => (210., 48.),
            Self::Panel => (276., 46.),
            Self::Beam | Self::Lift | Self::Deck => (88., r.h),
        };
        let columns = (r.w / width).round().max(1.);
        l.atlas_strip(src, vec2(r.w / columns, height), r);
    }
}

// Medidas y física del original (Iman.Objetos e Iman.Fisicas), en px y pasos de 1/60 s.
const NINO: Vec2 = vec2(80.0, 105.0);
// The backpack and outstretched hands still hit walls, but cannot bear weight.
const FOOT_INSET: f32 = 12.;
const CONTACT_EPSILON: f32 = 0.01;
const CAMINAR: f32 = 3.0;
/// El salto arranca a 7 px por paso y frena 0,2 por paso mientras se mantiene B.
const SALTO: f32 = 7.0;
const FRENO: f32 = 0.2;
/// La caída acelera 1 px por paso hasta 9.
const CAIDA: f32 = 9.0;
/// El campo del imán mide 50 px y empieza a 10 px del cuerpo; arrastra y levanta 5 px por paso.
const ALCANCE: f32 = 50.0;
const HUECO: f32 = 10.0;
const TIRON: f32 = 5.0;
/// Lo que sube un salto completo (7 + 6,8 + ... + 0,4) y lo que las pruebas les piden a los
/// niveles nuevos.
#[cfg(test)]
const ALTURA_SALTO: f32 = 125.8;
#[cfg(test)]
const SALTO_UTIL: f32 = 110.0;

const VIDAS: u32 = 3;
/// Segundos manteniendo abajo para rendirse, y los que se ve el cartel del nivel.
const RENDIRSE: f32 = 1.0;
const CARTEL: f32 = 2.0;
/// Hasta dónde bajan los bloques de los niveles generados.
const FONDO: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tipo {
    Repisa,
    Bloque,
    Viga,
    Caja,
    Barril,
    Ascensor,
}

/// Un objeto de un nivel, como en niveles/iman.txt.
#[derive(Clone, Copy, Debug)]
struct Pieza {
    tipo: Tipo,
    r: Rect,
    recorrido: f32,
    velocidad: f32,
}

fn pieza(tipo: Tipo, x: f32, y: f32, w: f32, h: f32) -> Pieza {
    Pieza {
        tipo,
        r: Rect::new(x, y, w, h),
        recorrido: 0.0,
        velocidad: 0.0,
    }
}

/// Un ascensor de 150 x 20 cuya cara de arriba va de `desde` a `hasta`.
fn ascensor(x: f32, desde: f32, hasta: f32, velocidad: f32) -> Pieza {
    Pieza {
        recorrido: hasta - desde,
        velocidad,
        ..pieza(Tipo::Ascensor, x, desde, 150.0, 20.0)
    }
}

#[derive(Clone, Debug, Default)]
struct Nivel {
    piezas: Vec<Pieza>,
    nino: Vec2,
    limites: (f32, f32),
    /// Se gana con el niño en x >= meta.x e y < meta.y.
    meta: Vec2,
    /// Segundos para completarlo.
    tiempo: f32,
}

/// Los escenarios del original, de niveles/iman.txt.
fn originales() -> Vec<Nivel> {
    let mut niveles: Vec<Nivel> = Vec::new();
    for linea in include_str!("../../niveles/iman.txt").lines() {
        let mut campos = linea.split_whitespace();
        let Some(clave) = campos.next().filter(|c| !c.starts_with('#')) else {
            continue;
        };
        let n: Vec<f32> = campos
            .map(|v| v.parse().expect("niveles/iman.txt: número"))
            .collect();
        if clave == "nivel" {
            niveles.push(Nivel {
                tiempo: 150.0,
                ..Default::default()
            });
            continue;
        }
        let nivel = niveles.last_mut().expect("niveles/iman.txt: falta `nivel`");
        let tipo = match clave {
            "nino" => {
                nivel.nino = vec2(n[0], n[1]);
                continue;
            }
            "limites" => {
                nivel.limites = (n[0], n[1]);
                continue;
            }
            "meta" => {
                nivel.meta = vec2(n[0], n[1]);
                continue;
            }
            "repisa" => Tipo::Repisa,
            "bloque" => Tipo::Bloque,
            "viga" => Tipo::Viga,
            "caja" => Tipo::Caja,
            "barril" => Tipo::Barril,
            "ascensor" => Tipo::Ascensor,
            otra => panic!("niveles/iman.txt: pieza desconocida {otra}"),
        };
        nivel.piezas.push(Pieza {
            recorrido: n.get(4).copied().unwrap_or(0.0),
            velocidad: n.get(5).copied().unwrap_or(0.0),
            ..pieza(tipo, n[0], n[1], n[2], n[3])
        });
    }
    niveles
}

#[derive(Clone, Copy)]
enum Puzzle {
    DragCrate,
    Beams,
    RideLift,
    PullDown,
    CrateToBeam,
    DragBarrel,
    Hang,
}

// Each group has a vertical magnet puzzle, a horizontal pull and a jumping break.
// Alternate between pulling a crate off a ledge and hanging from a high lift.
// Keep the first wall magnetic even if the player has a perfect running jump.
fn route(g: u32) -> Vec<Puzzle> {
    use Puzzle::*;
    match g {
        0 => return vec![DragCrate, Beams],
        1 => return vec![Hang, DragBarrel, RideLift],
        _ => {}
    }
    let groups = (3 + (g - 2) / 3).min(5);
    let first = gen_range(0, 2);
    let mut puzzles = Vec::new();
    for i in 0..groups {
        let vertical = if (i + first).is_multiple_of(2) {
            PullDown
        } else {
            Hang
        };
        let drag = match (i + g % 3) % 3 {
            0 => DragCrate,
            1 => DragBarrel,
            _ => CrateToBeam,
        };
        let jump = if gen_range(0, 2) == 0 {
            Beams
        } else {
            RideLift
        };
        let mut group = [vertical, drag, jump];
        group.swap(1, gen_range(1, 3));
        if i > 0 {
            group.swap(0, gen_range(0, 3));
        }
        puzzles.extend(group);
    }
    puzzles
}

/// Generated levels follow the two original stages. Keep loose steps far enough
/// from their targets that the player must drag them before jumping.
fn generar(g: u32) -> Nivel {
    let d = (g as f32 / 12.0).min(1.0);
    let puzzles = route(g);
    let tramos = puzzles.len();
    // Las medidas se acercan al tope de su rango a medida que sube la dificultad.
    let medida = |a: f32, b: f32| gen_range(a, a + (b - a) * (0.4 + 0.6 * d));
    let velocidad = || if gen_range(0.0, 1.0) < d { 2.0 } else { 1.0 };
    let mut piezas = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for puzzle in puzzles {
        let (ancho, subida) = match puzzle {
            // Caja suelta: llevarla al muro con el imán y subirse a ella.
            Puzzle::DragCrate => {
                piezas.push(pieza(
                    Tipo::Caja,
                    x + gen_range(90.0, 150.0),
                    y - 50.0,
                    50.0,
                    50.0,
                ));
                (gen_range(460.0, 520.0), medida(140.0, 158.0))
            }
            // Vigas en zigzag (escenario 1).
            Puzzle::Beams => {
                let n = if gen_range(0.0, 1.0) < d { 3 } else { 2 };
                let paso = medida(70.0, 95.0);
                let ancho = 90.0 + 160.0 + 110.0 * (n - 1) as f32 + 30.0 + gen_range(0.0, 60.0);
                let muro = x + ancho;
                let mut vx = muro - 160.0 - gen_range(0.0, 30.0);
                for j in (1..=n).rev() {
                    piezas.push(pieza(Tipo::Viga, vx, y - paso * j as f32, 160.0, 18.0));
                    let corrida = gen_range(60.0, 110.0);
                    let corrida = if (n - j) % 2 == 0 { -corrida } else { corrida };
                    vx = (vx + corrida).clamp(x + 90.0, muro - 160.0);
                }
                (ancho, paso * (n + 1) as f32)
            }
            // Un ascensor al que se sube de un salto y que pasa sobre el muro (escenario 1).
            Puzzle::RideLift => {
                let (ancho, subida) = (gen_range(280.0, 360.0), medida(170.0, 260.0));
                piezas.push(ascensor(
                    x + ancho - 150.0 - gen_range(5.0, 20.0),
                    y - subida - gen_range(0.0, 25.0),
                    y - gen_range(70.0, 95.0),
                    velocidad(),
                ));
                (ancho, subida)
            }
            // La caja al borde del muro (escenario 1): se baja saltando con el imán.
            Puzzle::PullDown => {
                let (ancho, subida) = (gen_range(320.0, 390.0), medida(140.0, 158.0));
                piezas.push(pieza(Tipo::Caja, x + ancho, y - subida - 50.0, 50.0, 50.0));
                (ancho, subida)
            }
            // Una caja para alcanzar la viga y de la viga al muro (escenario 1).
            Puzzle::CrateToBeam => {
                let ancho = gen_range(630.0, 680.0);
                let viga = medida(135.0, 155.0);
                piezas.push(pieza(
                    Tipo::Viga,
                    x + ancho - 160.0 - gen_range(0.0, 30.0),
                    y - viga,
                    160.0,
                    18.0,
                ));
                piezas.push(pieza(
                    Tipo::Caja,
                    x + gen_range(90.0, 140.0),
                    y - 50.0,
                    50.0,
                    50.0,
                ));
                (ancho, viga + medida(60.0, 95.0))
            }
            // El barril de escalón (escenario 2).
            Puzzle::DragBarrel => {
                piezas.push(pieza(
                    Tipo::Barril,
                    x + gen_range(90.0, 180.0),
                    y - 100.0,
                    50.0,
                    100.0,
                ));
                (gen_range(490.0, 540.0), medida(175.0, 200.0))
            }
            // Un ascensor alto del que se cuelga con el imán hacia arriba y que, arriba, deja los
            // pies sobre el muro (escenario 2).
            Puzzle::Hang => {
                let (ancho, subida) = (gen_range(280.0, 360.0), medida(190.0, 250.0));
                // El borde de abajo del ascensor, en lo más bajo y en lo más alto.
                let bajo = y - gen_range(190.0, 230.0);
                let alto = y - subida - 125.0 - gen_range(10.0, 40.0);
                piezas.push(ascensor(
                    x + ancho - 150.0 - gen_range(0.0, 15.0),
                    alto - 20.0,
                    bajo - 20.0,
                    velocidad(),
                ));
                (ancho, subida)
            }
        };
        piezas.push(pieza(Tipo::Bloque, x, y, ancho, FONDO - y));
        x += ancho;
        y -= subida;
    }
    piezas.push(pieza(Tipo::Bloque, x, y, 300.0, FONDO - y));
    Nivel {
        piezas,
        nino: vec2(30.0, -NINO.y),
        limites: (0.0, x + 300.0),
        meta: vec2(x, y - NINO.y + 1.0),
        tiempo: 20.0 + 30.0 * tramos as f32 * (1.0 - 0.3 * d),
    }
}

/// Plataforma que sube y baja (Plataforma.mover con Movimiento.Vertical).
struct Ascensor {
    r: Rect,
    desde: f32,
    hasta: f32,
    v: f32,
    /// Lo que se movió en este paso, para llevar al niño.
    dy: f32,
}

/// Caja o barril: cae y lo arrastra el imán.
struct Caja {
    r: Rect,
    vy: f32,
}

/// Lo que encontró un cuerpo al moverse: el índice de lo que pisa y si chocó con un techo.
#[derive(Default)]
struct Choque {
    suelo: Option<usize>,
    techo: bool,
}

/// Se solapan de verdad (tocarse por un borde no cuenta).
fn choca(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() - CONTACT_EPSILON
        && b.x < a.right() - CONTACT_EPSILON
        && a.y < b.bottom() - CONTACT_EPSILON
        && b.y < a.bottom() - CONTACT_EPSILON
}

/// Mueve `r` en x y luego en y. Los bloques frenan por todos lados; lo pisable (que incluye a los
/// bloques) solo frena al caer sobre su cara de arriba, como la Colision.Superior del original.
fn mover(r: &mut Rect, d: Vec2, bloques: &[Rect], pisables: &[Rect], inset: f32) -> Choque {
    let mut c = Choque::default();
    let antes = *r;
    r.x += d.x;
    for b in bloques {
        if choca(r, b) && !choca(&antes, b) {
            r.x = if d.x > 0.0 { b.x - r.w } else { b.right() };
        }
    }
    let antes = *r;
    r.y += d.y;
    if d.y < 0.0 {
        for b in bloques {
            if choca(r, b) && !choca(&antes, b) {
                r.y = b.bottom();
                c.techo = true;
            }
        }
        return c;
    }
    // If only the hands clip the corner on descent, slide down the outside
    // of a solid block. One-way beams and lifts remain passable from the side.
    if inset > 0. {
        for b in bloques {
            if choca(r, b) && !choca(&antes, b) {
                if r.right() - inset <= b.x {
                    r.x = b.x - r.w;
                } else if r.x + inset >= b.right() {
                    r.x = b.right();
                }
            }
        }
    }
    // La cara más alta que cruzó al bajar (3 px de holgura para lo que sube).
    let mut pisa: Option<(usize, f32)> = None;
    for (i, p) in pisables.iter().enumerate() {
        let encima = r.x + inset < p.right() && p.x < r.right() - inset;
        // With fractional heights (p.y - r.h) + r.h can round below p.y.
        if encima
            && antes.bottom() <= p.y + 3.0
            && r.bottom() >= p.y - CONTACT_EPSILON
            && pisa.is_none_or(|(_, y)| p.y < y)
        {
            pisa = Some((i, p.y));
        }
    }
    if let Some((i, y)) = pisa {
        r.y = y - r.h;
        c.suelo = Some(i);
    }
    c
}

pub struct Iman {
    originales: Vec<Nivel>,
    /// El nivel que se juega (desde 1) y su definición, para empezarlo otra vez.
    numero: u32,
    nivel: Nivel,
    /// Repisas, bloques y vigas.
    fijos: Vec<Pieza>,
    cajas: Vec<Caja>,
    ascensores: Vec<Ascensor>,
    /// Lo que puede mostrar la cámara.
    bordes: Rect,
    r: Rect,
    vy: f32,
    /// La velocidad del salto en curso.
    salto: Option<f32>,
    /// Índice en `pisables` de lo que pisa: los ascensores van primero.
    suelo: Option<usize>,
    /// Hacia dónde mira; el imán sale por la espalda, salvo que apunte hacia arriba.
    izquierda: bool,
    arriba: bool,
    // Animation follows resolved movement. A held key against a wall is idle.
    stride: f32,
    walking: bool,
    landing: f32,
    hanging: f32,
    /// El campo del imán en este paso y si apunta hacia arriba.
    haz: Option<(Rect, bool)>,
    colgado: Option<Rect>,
    vidas: u32,
    completados: u32,
    reloj: f32,
    rendirse: f32,
    cartel: f32,
    motivo: &'static str,
    tiempo: f32,
    /// Segundos desde que perdió la última vida.
    muerto: Option<f32>,
}

impl Iman {
    fn nuevo() -> Self {
        let originales = originales();
        let nivel = originales[0].clone();
        let mut j = Self {
            originales,
            numero: 1,
            nivel: Nivel::default(),
            fijos: Vec::new(),
            cajas: Vec::new(),
            ascensores: Vec::new(),
            bordes: Rect::default(),
            r: Rect::default(),
            vy: 0.0,
            salto: None,
            suelo: None,
            izquierda: true,
            arriba: true,
            stride: 0.,
            walking: false,
            landing: 0.,
            hanging: 0.,
            haz: None,
            colgado: None,
            vidas: VIDAS,
            completados: 0,
            reloj: 0.0,
            rendirse: 0.0,
            cartel: 0.0,
            motivo: "",
            tiempo: 0.0,
            muerto: None,
        };
        j.cargar(nivel, "original level");
        j
    }

    fn cargar(&mut self, nivel: Nivel, motivo: &'static str) {
        use Tipo::*;
        self.fijos = (nivel.piezas.iter())
            .filter(|p| matches!(p.tipo, Repisa | Bloque | Viga))
            .copied()
            .collect();
        self.cajas = (nivel.piezas.iter())
            .filter(|p| matches!(p.tipo, Caja | Barril))
            .map(|p| self::Caja { r: p.r, vy: 0.0 })
            .collect();
        self.ascensores = (nivel.piezas.iter())
            .filter(|p| p.tipo == Ascensor)
            .map(|p| self::Ascensor {
                r: p.r,
                desde: p.r.y,
                hasta: p.r.y + p.recorrido,
                v: p.velocidad,
                dy: 0.0,
            })
            .collect();
        let arriba = (nivel.piezas.iter().map(|p| p.r.y)).fold(nivel.meta.y, f32::min) - 80.0;
        let abajo = (nivel.piezas.iter())
            .filter(|p| matches!(p.tipo, Repisa | Bloque))
            .map(|p| p.r.y)
            .fold(f32::MIN, f32::max)
            + 60.0;
        let (x0, x1) = nivel.limites;
        self.bordes = Rect::new(x0, arriba, x1 - x0, abajo - arriba);
        self.r = Rect::new(nivel.nino.x, nivel.nino.y, NINO.x, NINO.y);
        (self.vy, self.salto, self.suelo, self.haz) = (0.0, None, None, None);
        (self.izquierda, self.arriba, self.colgado) = (true, true, None);
        (self.stride, self.walking, self.landing, self.hanging) = (0., false, 0., 0.);
        (self.reloj, self.rendirse) = (nivel.tiempo, 0.0);
        (self.cartel, self.motivo) = (CARTEL, motivo);
        self.nivel = nivel;
    }

    fn siguiente(&mut self) {
        self.completados += 1;
        self.numero += 1;
        let i = self.numero as usize - 1;
        match self.originales.get(i) {
            Some(n) => self.cargar(n.clone(), "original level"),
            None => self.cargar(generar((i - self.originales.len()) as u32), "new level"),
        }
    }

    fn perder(&mut self) {
        self.vidas -= 1;
        if self.vidas == 0 {
            self.muerto = Some(0.0);
            self.vy = -10.0;
        } else {
            let motivo = if self.reloj <= 0.0 {
                "time's up!"
            } else {
                "try again"
            };
            self.cargar(self.nivel.clone(), motivo);
        }
    }

    fn bloques(&self) -> Vec<Rect> {
        (self.fijos.iter())
            .filter(|p| p.tipo == Tipo::Bloque)
            .map(|p| p.r)
            .collect()
    }

    /// Las caras que se pisan: ascensores, cajas (salvo `sin`) y fijos, en ese orden.
    fn pisables(&self, sin: Option<usize>) -> impl Iterator<Item = Rect> {
        (self.ascensores.iter().map(|a| a.r))
            .chain(
                (self.cajas.iter().enumerate())
                    .filter(move |&(i, _)| Some(i) != sin)
                    .map(|(_, c)| c.r),
            )
            .chain(self.fijos.iter().map(|p| p.r))
    }

    // The first exit is a height reached on a lift. Other exits are on solid ground.
    fn exit_lift(&self) -> Option<&Ascensor> {
        let line = self.nivel.meta.y + NINO.y;
        self.ascensores.iter().find(|a| {
            self.nivel.meta.x == self.nivel.limites.0 && a.desde <= line && line <= a.hasta
        })
    }

    fn pose(&self, edge: bool) -> usize {
        if self.muerto.is_some() {
            return FALL;
        }
        if self.colgado.is_some() {
            return HANG[(self.hanging * 3.) as usize % 2];
        }
        if self.suelo.is_none() {
            return if self.haz.is_some_and(|(_, up)| up) {
                AIM
            } else if self.salto.is_some_and(|v| v > 2.2) {
                RISE
            } else if self.vy < 5. {
                APEX
            } else {
                FALL
            };
        }
        if edge {
            return BALANCE;
        }
        if self.landing > 0. {
            return LAND;
        }
        if self.walking {
            return CAMINA[(self.stride / (STRIDE / 4.)) as usize];
        }
        match self.haz {
            Some((_, true)) => AIM,
            Some((_, false)) => BRACE,
            None => QUIETO,
        }
    }

    /// La esquina de arriba a la izquierda de la vista: sigue al niño sin salir de los bordes.
    fn camara(&self) -> Vec2 {
        let b = self.bordes;
        let eje = |centro: f32, desde: f32, largo: f32, vista: f32| {
            if largo <= vista {
                desde + (largo - vista) / 2.0
            } else {
                (centro - vista / 2.0).clamp(desde, desde + largo - vista)
            }
        };
        let c = self.r.center();
        vec2(eje(c.x, b.x, b.w, ANCHO), eje(c.y + 40.0, b.y, b.h, ALTO))
    }
}

impl Minijuego for Iman {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        self.cartel = (self.cartel - DT).max(0.0);
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.vy += 0.6;
            self.r.y += self.vy;
            return;
        }

        // Plataforma.mover: bajan primero y vuelven.
        for a in &mut self.ascensores {
            a.dy = a.v;
            a.r.y += a.v;
            if (a.v > 0.0 && a.r.y >= a.hasta) || (a.v < 0.0 && a.r.y <= a.desde) {
                a.v = -a.v;
            }
        }
        if let Some(a) = self.suelo.and_then(|i| self.ascensores.get(i)) {
            self.r.y += a.dy;
        }

        // Niño.mover: arriba manda sobre los lados y queda puesto hasta que se camina.
        let eje = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
        if eje != 0.0 {
            self.izquierda = eje < 0.0;
            self.arriba = false;
        }
        if e.arriba {
            self.arriba = true;
        }
        // Niño.saltar: solo desde el suelo, y soltar B lo corta.
        let mut d = vec2(eje * CAMINAR, 0.0);
        if e.b_pulsado && e.b && self.suelo.is_some() {
            self.salto = Some(SALTO);
            sonar("salto");
        }
        match self.salto {
            Some(v) if e.b => {
                d.y = -v;
                self.salto = Some(v - FRENO).filter(|v| *v >= 0.3);
                self.vy = 0.0;
            }
            _ => {
                self.salto = None;
                d.y = self.vy;
                self.vy = (self.vy + 1.0).min(CAIDA);
            }
        }

        // Niño.usarMagnetismo y Fisica.aplicarMagnetismo.
        let r = self.r;
        self.haz = None;
        self.colgado = None;
        if e.a {
            sostener("iman");
        }
        if e.a && self.arriba {
            // Hacia arriba levanta al niño hasta el ascensor que tenga encima y lo deja colgado.
            let campo = Rect::new(r.x, r.y - HUECO - ALCANCE, r.w, ALCANCE);
            self.haz = Some((campo, true));
            let encima =
                (self.ascensores.iter()).find(|a| choca(&campo, &a.r) && a.r.bottom() < r.y);
            if let Some(a) = encima {
                let hueco = r.y - a.r.bottom();
                self.colgado = Some(a.r);
                self.vy = 0.0;
                if hueco > HUECO {
                    d.y = d.y.min(0.0) - (hueco - 8.0).min(TIRON);
                } else if self.salto.is_none() {
                    d.y = a.dy;
                }
            }
        } else if e.a {
            let x = if self.izquierda {
                r.right() + HUECO
            } else {
                r.x - HUECO - ALCANCE
            };
            self.haz = Some((Rect::new(x, r.y, ALCANCE, r.h), false));
        }

        let (x0, x1) = self.nivel.limites;
        let bloques = self.bloques();
        let pisables: Vec<_> = self.pisables(None).collect();
        let c = mover(&mut self.r, d, &bloques, &pisables, FOOT_INSET);
        self.r.x = self.r.x.clamp(x0, x1 - self.r.w);
        if c.techo {
            self.salto = None;
        }
        self.landing = (self.landing - DT).max(0.);
        self.hanging = if self.colgado.is_some() {
            self.hanging + DT
        } else {
            0.
        };
        let dx = (self.r.x - r.x).abs();
        self.walking = dx > CONTACT_EPSILON;
        if c.suelo.is_some() {
            if self.suelo.is_none() && d.y >= 6. {
                self.landing = 0.085;
            }
            self.stride = if self.walking {
                (self.stride + dx) % STRIDE
            } else {
                0.
            };
            self.vy = 0.0;
        }
        self.suelo = c.suelo;

        // Cajas y barriles: caen, y el imán por la espalda los trae hasta tocar al niño.
        let campo = self.haz.filter(|h| !h.1).map(|h| h.0);
        let nino = self.r;
        for i in 0..self.cajas.len() {
            let pisables: Vec<_> = self.pisables(Some(i)).collect();
            let c = &mut self.cajas[i];
            let mut d = vec2(0.0, c.vy);
            c.vy = (c.vy + 1.0).min(CAIDA);
            if campo.is_some_and(|f| choca(&f, &c.r)) {
                if c.r.x >= nino.right() {
                    d.x = -(c.r.x - nino.right()).min(TIRON);
                } else if c.r.right() <= nino.x {
                    d.x = (nino.x - c.r.right()).min(TIRON);
                }
            }
            // Más de dos pasos cayendo: al tocar suelo suena el golpe.
            let cayendo = c.vy > 2.0;
            if mover(&mut c.r, d, &bloques, &pisables, 0.).suelo.is_some() {
                if cayendo {
                    sonar("metal");
                }
                c.vy = 0.0;
            }
            c.r.x = c.r.x.clamp(x0, x1 - c.r.w);
            // A crate or barrel can drop after the player's collision step.
            if self.suelo == Some(self.ascensores.len() + i) {
                self.r.y = c.r.y - self.r.h;
            }
        }

        let meta = self.nivel.meta;
        if self.r.x >= meta.x && self.r.y < meta.y {
            sonar("salida");
            self.siguiente();
            return;
        }
        self.reloj -= DT;
        self.rendirse = if e.abajo { self.rendirse + DT } else { 0.0 };
        if self.reloj <= 0.0 || self.rendirse > RENDIRSE || self.r.y > self.bordes.bottom() + 400.0
        {
            self.perder();
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        let cam = self.camara();
        let campo = self.numero % 2 == 1;
        l.scenery.valley(cam, !campo);
        let en_vista = |r: Rect| Rect::new(r.x - cam.x, r.y - cam.y, r.w, r.h);
        let (x0, x1) = self.nivel.limites;

        // La meta: un resplandor sobre la zona a la que hay que llegar.
        let meta = self.nivel.meta;
        let linea = meta.y + NINO.y;
        let exit_lift = self.exit_lift();
        if let Some(lift) = exit_lift {
            let x = lift.r.x + RAIL_INSET - cam.x;
            let w = lift.r.w - 2. * RAIL_INSET;
            draw_rectangle(x, linea - cam.y - 5., w, 5., GOLD);
        } else {
            draw_rectangle(
                meta.x - cam.x,
                0.,
                x1 - meta.x,
                linea - cam.y,
                Color::new(1.0, 0.85, 0.2, 0.2),
            );
        }

        // El suelo (los bloques y la repisa más baja) llega hasta abajo y, en los límites, hasta
        // el borde de la pantalla.
        let mas_baja = (self.fijos.iter())
            .filter(|p| p.tipo == Tipo::Repisa)
            .map(|p| p.r.y)
            .fold(f32::MIN, f32::max);
        let (rim, wall) = if campo {
            (Material::Turf, Material::Sandstone)
        } else {
            (Material::Deck, Material::Panel)
        };
        // Extend short stages to the screen edge without rescaling the tiles as the camera moves.
        let extra = ((ANCHO - (x1 - x0)) * 0.5).max(0.);
        for p in &self.fijos {
            let r = en_vista(p.r);
            if p.tipo == Tipo::Bloque || (p.tipo == Tipo::Repisa && p.r.y == mas_baja) {
                let left = if p.r.x <= x0 { r.x - extra } else { r.x };
                let right = if p.r.right() >= x1 {
                    r.right() + extra
                } else {
                    r.right()
                };
                let top = Rect::new(left, r.y, right - left, 24.);
                wall.draw(
                    l,
                    Rect::new(left, top.bottom(), top.w, (ALTO - top.bottom()).max(0.)),
                );
                rim.draw(l, top);
            } else if p.tipo == Tipo::Repisa {
                Material::Deck.draw(l, r);
            } else {
                Material::Beam.draw(l, r);
            }
        }

        // Los ascensores con sus rieles, y la bandera de la meta.
        for a in &self.ascensores {
            let r = en_vista(a.r);
            for dx in [RAIL_INSET, r.w - RAIL_INSET] {
                let (y0, y1) = (a.desde - 40.0 - cam.y, a.hasta + r.h - cam.y);
                let x = r.x + dx;
                draw_rectangle(x - 3., y0, 6., y1 - y0, Color::from_hex(0x243551));
                draw_rectangle(x - 1., y0, 2., y1 - y0, Color::from_hex(0x82b8ca));
            }
        }
        if let Some(lift) = exit_lift {
            let pin = vec2(lift.r.right() - RAIL_INSET, linea) - cam;
            l.sprite(FLAG, pin + vec2(17., -21.), 42.);
            draw_circle(pin.x, pin.y, 5., Color::from_hex(0x243551));
            draw_circle(pin.x, pin.y, 3., GOLD);
        } else {
            let fx = x1 - 90.;
            let base = self
                .fijos
                .iter()
                .filter(|p| {
                    p.r.x <= fx && p.r.right() >= fx && (linea - 40.0..=linea).contains(&p.r.y)
                })
                .map(|p| p.r.y)
                .fold(linea, f32::min);
            let (fx, base) = (fx - cam.x, base - cam.y);
            draw_line(fx, base, fx, base - 80.0, 4.0, Color::from_hex(0x4d5559));
            l.sprite_ex(
                FLAG,
                vec2(fx + 27., base - 57.),
                64.,
                (self.tiempo * 5.).sin() * 0.08,
                false,
                WHITE,
            );
        }
        for lift in &self.ascensores {
            Material::Lift.draw(l, en_vista(lift.r));
        }

        for c in &self.cajas {
            let r = en_vista(c.r);
            if c.r.h > c.r.w {
                // Remove the barrel's four transparent pixels at each end.
                l.prop(8, Rect::new(r.x - 2., r.y - 3., r.w + 4., r.h + 9.));
            } else {
                l.sprite(CAJA, r.center(), r.w + 4.0);
            }
        }

        // El campo del imán: franjas cian que viajan hacia la mochila.
        if let Some(lift) = self.colgado {
            // Once attached, the field spans only the gap to the backpack.
            let lift = en_vista(lift);
            let pack = self.r.center() - cam + vec2(if self.izquierda { 25. } else { -25. }, -39.);
            let pin = vec2(pack.x.clamp(lift.x + 6., lift.right() - 6.), lift.bottom());
            for side in [-1., 1.] {
                let a = pin + vec2(4. * side, 0.);
                let b = pack + vec2(6. * side, 0.);
                draw_line(a.x, a.y, b.x, b.y, 6., Color::new(0., 0.8, 1., 0.5));
                draw_line(a.x, a.y, b.x, b.y, 2., Color::from_hex(0x9bffff));
                let glint = a.lerp(b, (self.hanging * 3.).fract());
                draw_circle(glint.x, glint.y, 2.5, WHITE);
            }
        } else if let Some((h, arriba)) = self.haz {
            let h = en_vista(h);
            draw_rectangle(h.x, h.y, h.w, h.h, Color::new(0.4, 0.7, 1.0, 0.15));
            for k in 0..6 {
                let f = (k as f32 / 6.0 + self.tiempo * 1.5).fract();
                let c = if k % 2 == 0 {
                    Color::new(0.65, 1., 1., 0.95)
                } else {
                    Color::new(0., 0.8, 1., 0.95)
                };
                if arriba {
                    let y = h.y + h.h * f;
                    draw_line(h.x - 6.0, y, h.right() + 6.0, y, 3.0, c);
                } else {
                    let x = if self.izquierda {
                        h.right() - h.w * f
                    } else {
                        h.x + h.w * f
                    };
                    draw_line(x, h.y, x, h.bottom(), 3.0, c);
                }
            }
        }

        let mut centro = self.r.center() - cam;
        let floor = self
            .suelo
            .filter(|_| self.muerto.is_none() && self.colgado.is_none())
            .and_then(|i| self.pisables(None).nth(i))
            .map(en_vista);
        let edge = floor.is_some_and(|r| centro.x < r.x + 6. || centro.x > r.right() - 6.);
        let celda = self.pose(edge);
        // Keep the hands near the lift and let the knees tuck at the apex.
        if self.colgado.is_some() {
            centro.y -= 10.;
        } else if celda == APEX {
            centro.y -= 6.;
        }
        // Grounded poses share the same baseline. Sink the ink outline a couple
        // of pixels into the lip, including on the rounded barrel and on lifts.
        if let Some(floor) = floor {
            centro.y = floor.y - 50.;
            let left = (centro.x - 32.).max(floor.x);
            let right = (centro.x + 32.).min(floor.right());
            draw_ellipse(
                (left + right) * 0.5,
                floor.y + 1.5,
                (right - left) * 0.5,
                2.5,
                0.,
                Color::new(0.08, 0.05, 0.15, 0.45),
            );
        }
        let swing = (self.hanging * 3. * std::f32::consts::PI).sin();
        let giro = self.muerto.map_or(0.085 * swing, |t| t * 8.);
        centro.x -= 3.5 * swing;
        // A quiet breath and a short recoil both pivot at the soles.
        let size = match celda {
            QUIETO => 112. + 1.15 * (self.tiempo * 3.5).sin(),
            LAND => 112. - 4. * self.landing / 0.085,
            _ => 112.,
        };
        centro.y += (112. - size) * 0.47;
        l.sprite_ex(celda, centro, size, giro, self.izquierda, WHITE);

        l.level(self.numero, self.vidas, QUIETO);
        crate::ui::badge(329., 106.);
        let s = self.reloj.max(0.).ceil() as u32;
        l.texto(
            &format!("{}:{:02}", s / 60, s % 60),
            vec2(382., 30.),
            23.,
            if s <= 10 { GOLD } else { WHITE },
        );
        if self.numero >= 5 {
            let walls = self.fijos.iter().filter(|p| p.tipo == Tipo::Bloque).skip(1);
            let total = walls.clone().count();
            let section = (1 + walls.take_while(|p| self.r.x >= p.r.x).count()).min(total);
            crate::ui::badge(444., 168.);
            l.texto(
                &format!("PART {section}/{total}"),
                vec2(528., 30.),
                21.,
                WHITE,
            );
        }
        if self.rendirse > 0. {
            draw_rectangle(338., 46., 88. * (self.rendirse / RENDIRSE).min(1.), 4., RED);
        }
        if self.cartel > 0.0 && self.muerto.is_none() {
            let alfa = (self.cartel / 0.4).min(1.0);
            draw_rectangle(
                0.0,
                200.0,
                ANCHO,
                110.0,
                Color::new(0.0, 0.0, 0.0, 0.45 * alfa),
            );
            let blanco = Color::new(1.0, 1.0, 1.0, alfa);
            l.title(
                &format!("LEVEL {}", self.numero),
                vec2(ANCHO / 2., 238.),
                45.,
                570.,
                blanco,
            );
            l.texto(self.motivo, vec2(ANCHO / 2.0, 284.0), 22.0, blanco);
        }
    }

    fn puntos(&self) -> u32 {
        self.completados
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.2)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hasta(j: &mut Iman, e: Entrada, listo: impl Fn(&Iman) -> bool, max: usize) {
        for _ in 0..max {
            if listo(j) {
                return;
            }
            j.paso(&e);
        }
        assert!(listo(j), "no pasó a tiempo: niño en {:?}", j.r);
    }

    /// Un salto completo con `e` apretado, hasta volver a pisar algo.
    fn saltar(j: &mut Iman, e: Entrada) {
        j.paso(&Entrada {
            b: true,
            b_pulsado: true,
            ..e
        });
        let b = Entrada { b: true, ..e };
        hasta(j, b, |j| j.suelo.is_some(), 120);
    }

    fn contar(n: &Nivel, tipo: Tipo) -> usize {
        n.piezas.iter().filter(|p| p.tipo == tipo).count()
    }

    #[test]
    fn only_the_first_exit_is_on_an_elevator() {
        let mut game = Iman::nuevo();
        let lift = game.exit_lift().unwrap();
        assert_eq!(lift.r.right() - RAIL_INSET, 170.);
        assert_eq!(game.nivel.meta.y + NINO.y, 125.);
        game.siguiente();
        assert!(game.exit_lift().is_none());
        game.siguiente();
        assert!(game.exit_lift().is_none());
    }

    #[test]
    fn fractional_floor_keeps_contact_between_steps() {
        // Subtracting the player's height and adding it back loses one ULP here.
        let floor = Rect::new(0., -151.2, 200., 20.);
        let mut player = Rect::new(30., floor.y - NINO.y, NINO.x, NINO.y);
        assert!(player.bottom() < floor.y);
        for _ in 0..60 {
            let hit = mover(&mut player, Vec2::ZERO, &[], &[floor], FOOT_INSET);
            assert_eq!(hit.suelo, Some(0));
        }
    }

    #[test]
    fn feet_support_the_player_from_either_side_of_a_ledge() {
        let ledge = Rect::new(100., 300., 160., 18.);
        for overlap in [2., 14.] {
            for x in [ledge.x - NINO.x + overlap, ledge.right() - overlap] {
                let mut player = Rect::new(x, ledge.y - NINO.y - 2., NINO.x, NINO.y);
                let hit = mover(&mut player, vec2(0., 4.), &[], &[ledge], FOOT_INSET);
                assert_eq!(hit.suelo.is_some(), overlap == 14.);
                if hit.suelo.is_none() {
                    assert!(player.bottom() > ledge.y);
                }
            }
        }
    }

    #[test]
    fn grazing_a_solid_corner_cannot_drop_the_player_inside_the_wall() {
        let blocks = [Rect::new(100., 300., 160., 200.)];
        for x in [22., 258.] {
            let mut player = Rect::new(x, 194., NINO.x, NINO.y);
            let hit = mover(&mut player, vec2(0., 6.), &blocks, &blocks, FOOT_INSET);
            assert!(hit.suelo.is_none());
            assert!(!choca(&player, &blocks[0]));
            assert_eq!(player.bottom(), 305.);
        }
    }

    #[test]
    fn falling_crate_keeps_the_rider_in_contact_until_landing() {
        let mut j = Iman::nuevo();
        j.cajas[0].r.x = 390.;
        j.r.x = 375.;
        j.r.y = j.cajas[0].r.y - j.r.h;
        for _ in 0..60 {
            j.paso(&Entrada::default());
            assert_eq!(j.suelo, Some(j.ascensores.len()));
            assert_eq!(j.r.bottom(), j.cajas[0].r.y);
        }
        assert_eq!(j.cajas[0].r.bottom(), 510.);
    }

    #[test]
    fn los_dos_escenarios_originales_se_cargan() {
        let o = originales();
        assert_eq!(o.len(), 2);
        let (n1, n2) = (&o[0], &o[1]);
        for (tipo, cuantas) in [
            (Tipo::Repisa, 1),
            (Tipo::Bloque, 1),
            (Tipo::Viga, 2),
            (Tipo::Caja, 1),
            (Tipo::Ascensor, 1),
        ] {
            assert_eq!(contar(n1, tipo), cuantas, "escenario 1: {tipo:?}");
        }
        for (tipo, cuantas) in [
            (Tipo::Repisa, 4),
            (Tipo::Bloque, 1),
            (Tipo::Barril, 1),
            (Tipo::Ascensor, 3),
        ] {
            assert_eq!(contar(n2, tipo), cuantas, "escenario 2: {tipo:?}");
        }
        let a = n1.piezas.iter().find(|p| p.tipo == Tipo::Ascensor).unwrap();
        assert_eq!(
            (a.r, a.recorrido, a.velocidad),
            (Rect::new(40.0, 0.0, 150.0, 20.0), 220.0, 1.0)
        );
        assert_eq!((n1.nino, n1.meta), (vec2(50.0, 390.0), vec2(0.0, 20.0)));
        assert_eq!((n2.nino, n2.meta), (vec2(50.0, 680.0), vec2(660.0, 150.0)));
        assert_eq!((n1.limites, n2.limites), ((0.0, 750.0), (0.0, 750.0)));
    }

    #[test]
    fn el_salto_sube_lo_del_original() {
        let mut j = Iman::nuevo();
        hasta(&mut j, Entrada::default(), |j| j.suelo.is_some(), 60);
        let pie = j.r.bottom();
        j.paso(&Entrada {
            b: true,
            b_pulsado: true,
            ..Default::default()
        });
        let mut alto: f32 = 0.0;
        for _ in 0..60 {
            j.paso(&Entrada {
                b: true,
                ..Default::default()
            });
            alto = alto.max(pie - j.r.bottom());
        }
        assert!((alto - ALTURA_SALTO).abs() < 0.5, "sube {alto}");
    }

    #[test]
    fn el_primer_escenario_se_resuelve_como_en_el_original() {
        let mut j = Iman::nuevo();
        let nada = Entrada::default();
        let (der, izq) = (
            Entrada {
                derecha: true,
                ..nada
            },
            Entrada {
                izquierda: true,
                ..nada
            },
        );
        let iman = Entrada { a: true, ..nada };
        hasta(&mut j, nada, |j| j.suelo.is_some(), 60);
        // Cerca del bloque y mirando a la izquierda: el imán sale por la espalda hacia la caja.
        hasta(&mut j, der, |j| j.r.x >= 415.0, 200);
        j.paso(&izq);
        saltar(&mut j, iman);
        hasta(&mut j, iman, |j| j.cajas[0].r.bottom() == 510.0, 60);
        // La arrastra hasta debajo de la viga baja, se sube a ella y de ahí a las vigas.
        hasta(&mut j, Entrada { a: true, ..izq }, |j| j.r.x <= 120.0, 200);
        assert!(
            (j.cajas[0].r.x - j.r.right()).abs() < 1.0,
            "la caja lo sigue"
        );
        hasta(&mut j, der, |j| j.r.x >= 150.0, 20);
        saltar(&mut j, nada);
        assert_eq!(j.r.bottom(), 460.0, "sobre la caja");
        saltar(&mut j, nada);
        assert_eq!(j.r.bottom(), 370.0, "en la viga baja");
        hasta(&mut j, izq, |j| j.r.x <= 60.0, 40);
        saltar(&mut j, nada);
        assert_eq!(j.r.bottom(), 300.0, "en la viga alta");
        // Salta al ascensor cuando está abajo y sube con él hasta el final del escenario.
        hasta(
            &mut j,
            nada,
            |j| j.ascensores[0].r.y >= 214.0 && j.ascensores[0].v < 0.0,
            600,
        );
        saltar(&mut j, nada);
        hasta(&mut j, nada, |j| j.completados == 1, 300);
        assert_eq!(j.numero, 2);
        assert_eq!(j.nivel.meta, vec2(660.0, 150.0), "sigue el escenario 2");
    }

    #[test]
    fn el_segundo_escenario_se_resuelve_como_en_el_original() {
        let mut j = Iman::nuevo();
        j.numero = 2;
        j.cargar(j.originales[1].clone(), "");
        let nada = Entrada::default();
        let der = Entrada {
            derecha: true,
            ..nada
        };
        let sube = Entrada {
            arriba: true,
            a: true,
            ..nada
        };
        hasta(&mut j, nada, |j| j.suelo.is_some(), 60);
        // Al barril, que cayó justo debajo del ascensor del medio.
        hasta(&mut j, der, |j| j.r.x >= 250.0, 100);
        saltar(&mut j, nada);
        assert_eq!(j.r.bottom(), 685.0, "sobre el barril");
        // Salta con el imán hacia arriba cuando el ascensor empieza a bajar y queda colgado.
        let bajando = |j: &Iman| j.ascensores[1].r.y <= 325.0 && j.ascensores[1].v > 0.0;
        hasta(&mut j, nada, bajando, 100);
        j.paso(&Entrada {
            b: true,
            b_pulsado: true,
            ..sube
        });
        hasta(
            &mut j,
            Entrada { b: true, ..sube },
            |j| j.colgado.is_some(),
            40,
        );
        // Cuando sube lo suelta sobre la repisa de la izquierda.
        hasta(&mut j, sube, |j| j.ascensores[1].r.y <= 330.0, 100);
        hasta(&mut j, nada, |j| j.suelo.is_some(), 60);
        assert_eq!(j.r.bottom(), 520.0, "en la repisa de la izquierda");
        // Lo mismo con el ascensor de la izquierda, que lo deja en la repisa del medio.
        let izq = Entrada {
            izquierda: true,
            ..nada
        };
        hasta(&mut j, izq, |j| j.r.x <= 150.0, 60);
        hasta(&mut j, nada, |j| j.ascensores[2].r.y >= 300.0, 200);
        j.paso(&Entrada {
            b: true,
            b_pulsado: true,
            ..sube
        });
        hasta(
            &mut j,
            Entrada { b: true, ..sube },
            |j| j.colgado.is_some(),
            40,
        );
        hasta(&mut j, sube, |j| j.ascensores[2].r.y <= 140.0, 200);
        hasta(&mut j, nada, |j| j.suelo.is_some(), 60);
        assert_eq!(j.r.bottom(), 305.0, "en la repisa del medio");
        // Un salto largo a la repisa alta y a la derecha está el final.
        hasta(&mut j, der, |j| j.r.x >= 378.0, 100);
        saltar(&mut j, der);
        assert_eq!(j.r.bottom(), 225.0, "en la repisa alta");
        hasta(&mut j, der, |j| j.completados == 1, 100);
        assert_eq!(j.numero, 3);
    }

    #[test]
    fn el_iman_hacia_arriba_lo_cuelga_del_ascensor() {
        let mut j = Iman::nuevo();
        j.numero = 2;
        j.cargar(j.originales[1].clone(), "");
        // Sobre el bloque, debajo del ascensor de la derecha.
        j.r.x = 560.0;
        j.r.y = 600.0 - NINO.y;
        hasta(&mut j, Entrada::default(), |j| j.suelo.is_some(), 10);
        let arriba = Entrada {
            arriba: true,
            a: true,
            ..Default::default()
        };
        j.paso(&Entrada {
            b: true,
            b_pulsado: true,
            ..arriba
        });
        // Salta hasta que el imán lo alcanza; después el imán hace el resto aunque se suelte B.
        hasta(
            &mut j,
            Entrada { b: true, ..arriba },
            |j| j.colgado.is_some(),
            40,
        );
        for _ in 0..60 {
            j.paso(&arriba);
        }
        for _ in 0..200 {
            j.paso(&arriba);
            let hueco = j.r.y - j.ascensores[0].r.bottom();
            assert!(
                j.colgado.is_some() && (4.0..=11.0).contains(&hueco),
                "hueco {hueco}"
            );
        }
    }

    #[test]
    fn sin_tiempo_pierde_vidas_y_al_final_termina() {
        let mut j = Iman::nuevo();
        for vidas in (0..VIDAS).rev() {
            j.r.x = 300.0;
            j.reloj = DT / 2.0;
            j.paso(&Entrada::default());
            assert_eq!(j.vidas, vidas);
        }
        assert_eq!(j.r.x, 300.0, "sin vidas el nivel no vuelve a empezar");
        assert!(!j.terminado());
        for _ in 0..80 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado());
    }

    /// Recorre los muros de un nivel generado y comprueba, con lo que mide el salto y el imán, que
    /// cada uno se sube con lo que hay en su tramo.
    fn resoluble(n: &Nivel) -> Result<(), String> {
        let mut bloques: Vec<Rect> = (n.piezas.iter())
            .filter(|p| p.tipo == Tipo::Bloque)
            .map(|p| p.r)
            .collect();
        bloques.sort_by(|a, b| a.x.total_cmp(&b.x));
        let primero = bloques[0];
        if n.nino.x < primero.x || n.nino.x + NINO.x > primero.right() {
            return Err("el niño no empieza sobre el primer bloque".into());
        }
        for par in bloques.windows(2) {
            let (b, muro, arriba) = (par[0], par[1].x, par[1].y);
            if (b.right() - muro).abs() > 0.5 {
                return Err(format!("hueco entre bloques en x {muro}"));
            }
            // Lo del tramo, incluida la caja al borde del muro siguiente.
            let piezas: Vec<&Pieza> = (n.piezas.iter())
                .filter(|p| p.tipo != Tipo::Bloque && p.r.x >= b.x && p.r.x <= muro)
                .collect();
            // Caras a las que se llega: (y, desde x, hasta x). Una caja o un barril se lleva a
            // cualquier lado del tramo y suma su alto al suelo.
            let caja = (piezas.iter())
                .filter(|p| matches!(p.tipo, Tipo::Caja | Tipo::Barril))
                .map(|p| p.r.h)
                .fold(0.0, f32::max);
            let mut llega = vec![(b.y, b.x, muro), (b.y - caja, b.x, muro)];
            // Vigas, y ascensores a los que se salta en lo más bajo y que dejan en lo más alto.
            let mut faltan: Vec<(Rect, f32)> = (piezas.iter())
                .filter(|p| matches!(p.tipo, Tipo::Viga | Tipo::Ascensor))
                .map(|p| (Rect::new(p.r.x, p.r.y + p.recorrido, p.r.w, p.r.h), p.r.y))
                .collect();
            while let Some(i) = faltan.iter().position(|(r, _)| {
                llega.iter().any(|&(y, a, z)| {
                    let hueco = (r.x - z).max(a - r.right());
                    y > r.y && y - r.y <= SALTO_UTIL && hueco <= 60.0
                })
            }) {
                let (r, salida) = faltan.remove(i);
                llega.push((salida, r.x, r.right()));
            }
            let sube =
                (llega.iter()).any(|&(y, _, z)| y - arriba <= SALTO_UTIL && z >= muro - 60.0);
            // Colgarse con el imán: el ascensor baja hasta donde lo alcanza el campo en un salto y,
            // en lo más alto, deja los pies sobre el muro.
            let cuelga = piezas.iter().any(|p| {
                let (alto, bajo) = (p.r.bottom(), p.r.bottom() + p.recorrido);
                p.tipo == Tipo::Ascensor
                    && bajo > b.y - NINO.y - ALTURA_SALTO - HUECO - ALCANCE + 20.0
                    && alto + HUECO + NINO.y < arriba - 5.0
                    && p.r.right() > muro - NINO.x + 10.0
            });
            if !sube && !cuelga {
                return Err(format!(
                    "no se sube el muro de x {muro} ({} px)",
                    b.y - arriba
                ));
            }
        }
        let ultimo = bloques[bloques.len() - 1];
        if n.meta.x < ultimo.x - 0.5 || ultimo.y - NINO.y >= n.meta.y {
            return Err("la meta no está sobre el último bloque".into());
        }
        Ok(())
    }

    // Give jumps every advantage: full height, no obstacles, both edges of the
    // feet, and boarding a lift at its lowest point then riding it to the top.
    fn check_magnet_required(n: Nivel) {
        let mut j = Iman::nuevo();
        j.cargar(n, "");
        // Let the two original stages' loose items settle before measuring them.
        for _ in 0..60 {
            j.paso(&Entrada::default());
        }
        let mut surfaces: Vec<_> = j.pisables(None).map(|r| (r, r.y)).collect();
        for ((r, lowest), lift) in surfaces.iter_mut().zip(&j.ascensores) {
            r.y = lift.desde;
            *lowest = lift.hasta;
        }
        let mut reachable = vec![surfaces[j.suelo.unwrap()].0];
        while let Some(from) = reachable.pop() {
            assert!(
                from.y - ALTURA_SALTO - NINO.y >= j.nivel.meta.y,
                "can reach exit height by jumping from {from:?}"
            );
            surfaces.retain(|&(to, lowest)| {
                // A full jump returns to takeoff height in under 60 steps.
                let steps = 60. + (lowest - from.y).max(0.) / CAIDA;
                let gap = (to.x - from.right()).max(from.x - to.right());
                let can_jump = from.y - lowest <= ALTURA_SALTO + 3.
                    && gap <= CAMINAR * steps + NINO.x - 2. * FOOT_INSET;
                if can_jump {
                    reachable.push(to);
                }
                !can_jump
            });
        }
    }

    #[test]
    fn jumps_alone_cannot_clear_the_original_or_generated_levels() {
        for level in originales() {
            check_magnet_required(level);
        }
        for g in 0..50 {
            let level = generar(g);
            let walls = contar(&level, Tipo::Bloque) - 1;
            let expected = match g {
                0 => 2,
                1 => 3,
                2..=4 => 9,
                5..=7 => 12,
                _ => 15,
            };
            assert_eq!(walls, expected);
            check_magnet_required(level);
        }
    }

    #[test]
    fn jump_has_a_launch_apex_fall_and_brief_grounded_landing() {
        let mut j = Iman::nuevo();
        let idle = Entrada::default();
        hasta(&mut j, idle, |j| j.suelo.is_some(), 60);
        let held = Entrada { b: true, ..idle };
        j.paso(&Entrada {
            b_pulsado: true,
            ..held
        });
        for frame in [RISE, APEX, FALL, LAND, QUIETO] {
            hasta(&mut j, held, |j| j.pose(false) == frame, 40);
            assert_eq!(j.suelo.is_some(), matches!(frame, LAND | QUIETO));
        }
        j.paso(&Entrada {
            a: true,
            arriba: true,
            ..idle
        });
        assert_eq!(j.pose(false), AIM);
    }

    #[test]
    fn jump_cue_plays_only_once_on_takeoff() {
        let mut j = Iman::nuevo();
        hasta(&mut j, Entrada::default(), |j| j.suelo.is_some(), 60);
        crate::comun::pedidos();
        let jump = Entrada {
            b: true,
            b_pulsado: true,
            ..Default::default()
        };
        j.paso(&jump);
        assert_eq!(crate::comun::pedidos().0, ["salto"]);
        j.paso(&jump);
        assert!(crate::comun::pedidos().0.is_empty());
    }

    #[test]
    fn los_niveles_nuevos_se_pueden_resolver() {
        for g in 0..50 {
            let n = generar(g);
            let (x0, x1) = n.limites;
            let bloques: Vec<Rect> = (n.piezas.iter())
                .filter(|p| p.tipo == Tipo::Bloque)
                .map(|p| p.r)
                .collect();
            for p in &n.piezas {
                assert!(
                    p.r.x >= x0 && p.r.right() <= x1 + 0.01 && p.r.bottom() <= FONDO + 0.01,
                    "nivel {g}: {p:?} fuera de los límites"
                );
                // Ni las cajas ni los ascensores, en todo su recorrido, se meten en un bloque.
                let alcance = Rect::new(p.r.x, p.r.y, p.r.w, p.r.h + p.recorrido);
                assert!(
                    p.tipo == Tipo::Bloque || !bloques.iter().any(|b| choca(b, &alcance)),
                    "nivel {g}: {p:?} dentro de un bloque"
                );
            }
            assert!(n.tiempo >= 40.0, "nivel {g}: {} s", n.tiempo);
            if let Err(e) = resoluble(&n) {
                panic!("nivel {g}: {e}\n{n:?}");
            }
        }
        // Y se ponen más largos.
        assert!(contar(&generar(40), Tipo::Bloque) > contar(&generar(0), Tipo::Bloque));
    }
}
