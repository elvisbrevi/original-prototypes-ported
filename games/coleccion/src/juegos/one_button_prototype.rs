// One Button Prototype (2015): el robot corre solo, se da vuelta al chocar con una pared y el único
// control es saltar. Los pinchos reinician el nivel, los dragones caminan de pared a pared y solo
// se vencen cayéndoles encima (y el robot rebota en ellos), y la estrella cierra cada nivel. La
// partida empieza con los tres niveles originales (extraídos de sus escenas de Unity por
// tools/niveles/one-button-prototype.py) y sigue con niveles generados con las mismas piezas:
// pinchos, acantilados, plataformas flotantes, escalones con pared, corrales con dragones y torres
// que se suben dando la vuelta. Cada nivel superado es un punto; hay tres vidas.

use std::collections::{HashSet, VecDeque};

use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta};

use crate::comun::{
    ALTO, ANCHO, Azar, DT, Entrada, Ficha, Ledge, Lienzo, Minijuego, WIDE, planted_step, sonar,
    support_at,
};

pub const FICHA: Ficha = Ficha {
    slug: "one-button-prototype",
    titulo: "One Button Prototype",
    artwork: (2, 1),
    unit: "levels",
    hint: "Press Space to jump    Reach the star",
    touch_hint: "Tap to jump    Reach the star",
    anio: 2015,
    ayuda: "Jump with Space. The robot turns at walls.",
    color: Color::new(0.45, 0.33, 0.5, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Ninguna,
        botones: &[],
        start: None,
        zonas: &[],
    },
    outlined: &[0, 1, SALTA, CAE, 11, 12, ESTRELLA],
    atlas: include_bytes!("../../assets/one-button-prototype.png"),
    nuevo: || Box::new(OneButton::nuevo()),
};

const NIVELES: &str = include_str!("../../niveles/one-button-prototype.txt");

// Sprite slots in assets/one-button-prototype.png.
const RUN: [usize; 4] = [0, 11, 1, 12];
const SALTA: usize = 2;
const CAE: usize = 3;
const DRAGON_RUN: [usize; 4] = [4, 13, 5, 14];
const ESTRELLA: usize = 6;
const PINCHOS: usize = 7;
const HIERBA: usize = 8;
const FLOR: usize = 9;
const HOJAS: usize = 10;

// La física del original en píxeles (30 px por unidad de Unity): corre a 10 u/s, la gravedad es
// 9.81 x 3 y el salto (AddForce de 700 en un paso de 0.02 s) sale a 14 u/s: sube 3.33 unidades.
// Run the robot, dragons and level solver on the same slower motion clock.
// Interface timers, input buffering and the camera still tick in real time.
const MOTION_DT: f32 = DT * (2. / 3.);
const VELOCIDAD: f32 = 300.0;
const GRAVEDAD: f32 = 883.0;
const SALTO: f32 = 420.0;
/// Medio ancho y alto de la caja del robot (de los pies a la cabeza).
const HEROE: Vec2 = vec2(8.0, 50.0);
/// Medio ancho y alto de la caja de un dragón.
const DRAGON: Vec2 = vec2(36.0, 30.0);
// Allow a near miss by a quarter of the robot's width on either wing.
const STOMP_MARGIN: f32 = HEROE.x * 0.5;
const EDGE_LIFT: f32 = 0.04;
/// Lo que baja la tierra maciza bajo su borde de arriba.
const HONDO: f32 = 2000.0;
/// Un toque poco antes de aterrizar también salta.
const MEMORIA_SALTO: f32 = 0.15;
const MUERTE: f32 = 1.2;
const VICTORIA: f32 = 1.0;
const VIDAS: u32 = 3;
/// Alto de los pinchos generados (el sprite original mide 1.59 unidades).
const PINCHO: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    /// Tierra maciza hasta el fondo.
    Suelo,
    /// Floating deck. Only supports feet crossing its top from above.
    Piso,
    Bloque,
    /// ParedRight: quien la toca sigue hacia la izquierda.
    ParedDer,
    /// ParedLeft: quien la toca sigue hacia la derecha.
    ParedIzq,
}

impl Tipo {
    fn giro(self) -> Option<f32> {
        match self {
            Tipo::ParedDer => Some(-1.0),
            Tipo::ParedIzq => Some(1.0),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Solido {
    r: Rect,
    tipo: Tipo,
}

#[derive(Clone, Copy, PartialEq)]
enum Punta {
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
}

#[derive(Clone, Copy)]
struct Pinchos {
    r: Rect,
    punta: Punta,
}

impl Pinchos {
    /// Lo que mata: el campo sin la punta más fina de los pinchos.
    fn danio(&self) -> Rect {
        let (r, m) = (self.r, 3.0);
        match self.punta {
            Punta::Arriba => Rect::new(r.x + m, r.y + r.h * 0.3, r.w - 2.0 * m, r.h * 0.7),
            Punta::Abajo => Rect::new(r.x + m, r.y, r.w - 2.0 * m, r.h * 0.7),
            Punta::Derecha => Rect::new(r.x, r.y + m, r.w * 0.7, r.h - 2.0 * m),
            Punta::Izquierda => Rect::new(r.x + r.w * 0.3, r.y + m, r.w * 0.7, r.h - 2.0 * m),
        }
    }
}

#[derive(Clone, Default)]
struct Nivel {
    noche: bool,
    solidos: Vec<Solido>,
    pinchos: Vec<Pinchos>,
    /// Los pies del robot al empezar.
    heroe: Vec2,
    /// Pies y velocidad de cada dragón.
    dragones: Vec<(Vec2, f32)>,
    estrella: Vec2,
    /// Sprite slot, root on the supporting surface, and size.
    adornos: Vec<(usize, Vec2, f32)>,
}

impl Nivel {
    fn caja_estrella(&self) -> Rect {
        Rect::new(self.estrella.x - 15.0, self.estrella.y - 15.0, 30.0, 30.0)
    }

    /// Lo más bajo del suelo: más abajo se cae al vacío.
    fn base(&self) -> f32 {
        self.solidos
            .iter()
            .filter(|s| s.tipo == Tipo::Suelo)
            .map(|s| s.r.y)
            .fold(self.heroe.y, f32::max)
    }

    fn fondo(&self) -> f32 {
        self.base() + 200.0
    }

    /// Los límites de la cámara: (izquierda, derecha, arriba, abajo).
    fn limites(&self) -> (f32, f32, f32, f32) {
        let izq = self.solidos.iter().map(|s| s.r.x).fold(f32::MAX, f32::min);
        let der = self
            .solidos
            .iter()
            .map(|s| s.r.right())
            .fold(f32::MIN, f32::max);
        let arriba = self
            .solidos
            .iter()
            .filter(|s| matches!(s.tipo, Tipo::Suelo | Tipo::Piso))
            .map(|s| s.r.y - 150.0)
            .fold(self.estrella.y - 130.0, f32::min);
        (izq, der, arriba, self.base() + 60.0)
    }
}

/// Los niveles originales de niveles/one-button-prototype.txt.
fn originales() -> Vec<Nivel> {
    let mut niveles: Vec<Nivel> = Vec::new();
    for linea in NIVELES.lines().map(str::trim) {
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let partes: Vec<&str> = linea.split_whitespace().collect();
        let v: Vec<f32> = partes[1..].iter().filter_map(|s| s.parse().ok()).collect();
        if partes[0] == "nivel" {
            niveles.push(Nivel {
                noche: partes.last() == Some(&"noche"),
                ..Default::default()
            });
            continue;
        }
        let n = niveles.last_mut().expect("falta la línea «nivel»");
        let rect = || Rect::new(v[0], v[1], v[2], v[3]);
        let mut solido = |tipo, r| n.solidos.push(Solido { r, tipo });
        match partes[0] {
            "suelo" => solido(Tipo::Suelo, Rect::new(v[0], v[1], v[2], HONDO)),
            "piso" => solido(Tipo::Piso, rect()),
            "bloque" => solido(Tipo::Bloque, rect()),
            "pared_der" => solido(Tipo::ParedDer, rect()),
            "pared_izq" => solido(Tipo::ParedIzq, rect()),
            "pinchos" => n.pinchos.push(Pinchos {
                r: rect(),
                punta: match partes[5] {
                    "arriba" => Punta::Arriba,
                    "abajo" => Punta::Abajo,
                    "izquierda" => Punta::Izquierda,
                    _ => Punta::Derecha,
                },
            }),
            "heroe" => n.heroe = vec2(v[0], v[1]),
            "dragon" => n.dragones.push((vec2(v[0], v[1]), v[2])),
            "estrella" => n.estrella = vec2(v[0], v[1]),
            "hierba" => n.adornos.push((HIERBA, vec2(v[0], v[1]), v[2])),
            "flor" => n.adornos.push((FLOR, vec2(v[0], v[1]), v[2])),
            "hojas" => n.adornos.push((HOJAS, vec2(v[0], v[1]), v[2])),
            otro => panic!("objeto desconocido en el nivel: {otro}"),
        }
    }
    for level in &mut niveles {
        // Original decoration positions were centers of differently padded art.
        let support = |p: Vec2| {
            level
                .solidos
                .iter()
                .filter(|s| {
                    matches!(s.tipo, Tipo::Suelo | Tipo::Piso) && s.r.x <= p.x && p.x <= s.r.right()
                })
                .map(|s| s.r.y)
                .min_by(|a, b| (a - p.y).abs().total_cmp(&(b - p.y).abs()))
        };
        level.adornos.retain_mut(|(_, p, _)| {
            let Some(y) = support(*p) else { return false };
            p.y = y;
            !level.pinchos.iter().any(|k| k.r.contains(*p))
        });
        // Unity's dragon spawns can start a fraction of a pixel inside the deck.
        for (p, _) in &mut level.dragones {
            if let Some(y) = support(*p).filter(|y| (y - p.y).abs() < 1.) {
                p.y = y;
            }
        }
    }
    niveles
}

/// Opaque bottom edges in the 128 px cells. Bury the roots two pixels in the
/// terrain so subpixel camera positions cannot open a gap below a plant.
fn plant_center(slot: usize, root: Vec2, size: f32) -> Vec2 {
    let bottom = match slot {
        HIERBA => 101.,
        FLOR => 125.,
        HOJAS => 108.,
        _ => unreachable!(),
    };
    root + vec2(0., 2. - size * (bottom - 64.) / 128.)
}

/// El nivel `n` (desde 1): los originales y después los generados.
fn nivel(n: u32) -> Nivel {
    let originales = originales();
    match originales.into_iter().nth(n as usize - 1) {
        Some(nivel) => nivel,
        None => generar(n).unwrap_or_else(|| construir(n, 0, true)),
    }
}

/// Solapan, sin contar los bordes que apenas se tocan.
fn toca(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// El robot o un dragón: caja con los pies en `pos`, corre en `dir` y cae.
#[derive(Clone, Copy)]
struct Cuerpo {
    pos: Vec2,
    vy: f32,
    /// 1 a la derecha, -1 a la izquierda; 0 es un dragón que perdió el control.
    dir: f32,
    velocidad: f32,
    medida: Vec2,
    en_suelo: bool,
}

impl Cuerpo {
    fn nuevo(pos: Vec2, velocidad: f32, medida: Vec2) -> Self {
        Self {
            pos,
            vy: 0.0,
            dir: 1.0,
            velocidad,
            medida,
            en_suelo: false,
        }
    }

    fn caja(&self) -> Rect {
        let m = self.medida;
        Rect::new(self.pos.x - m.x, self.pos.y - m.y, 2.0 * m.x, m.y)
    }

    /// Only hitting a wall from the side can turn a runner around.
    fn mover(&mut self, solidos: &[Solido]) {
        let mut giro = None;
        if self.dir != 0.0 {
            self.pos.x += self.dir * self.velocidad * MOTION_DT;
            let caja = self.caja();
            let mut tope: Option<f32> = None;
            for s in solidos
                .iter()
                .filter(|s| s.tipo != Tipo::Piso && toca(&caja, &s.r))
            {
                let borde = if self.dir > 0.0 { s.r.x } else { s.r.right() };
                tope = Some(tope.map_or(borde, |t| {
                    if self.dir > 0.0 {
                        t.min(borde)
                    } else {
                        t.max(borde)
                    }
                }));
                giro = s.tipo.giro().or(giro);
            }
            if let Some(t) = tope {
                self.pos.x = t - self.dir * self.medida.x;
            }
        }
        let previous_feet = self.pos.y;
        self.vy += GRAVEDAD * MOTION_DT;
        self.pos.y += self.vy * MOTION_DT;
        let caja = self.caja();
        let mut tope: Option<f32> = None;
        for s in solidos.iter().filter(|s| toca(&caja, &s.r)) {
            // Entering from a side must never snap the runner up onto the deck.
            if s.tipo == Tipo::Piso && (self.vy <= 0. || previous_feet > s.r.y) {
                continue;
            }
            let borde = if self.vy > 0.0 { s.r.y } else { s.r.bottom() };
            tope = Some(tope.map_or(borde, |t| {
                if self.vy > 0.0 {
                    t.min(borde)
                } else {
                    t.max(borde)
                }
            }));
        }
        self.en_suelo = tope.is_some() && self.vy > 0.;
        if let Some(t) = tope {
            self.pos.y = if self.vy > 0.0 { t } else { t + self.medida.y };
            self.vy = 0.0;
        }
        if self.dir != 0.0 {
            self.dir = giro.unwrap_or(self.dir);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Evento {
    Nada,
    Muere,
    Gana,
}

/// Un paso del robot en el nivel, sin los dragones (lo comparten el juego y la búsqueda de
/// [`resoluble`]).
fn paso_heroe(h: &mut Cuerpo, saltar: bool, n: &Nivel) -> Evento {
    if saltar && h.en_suelo {
        h.vy = -SALTO;
        h.en_suelo = false;
    }
    h.mover(&n.solidos);
    let caja = h.caja();
    if toca(&caja, &n.caja_estrella()) {
        Evento::Gana
    } else if h.pos.y > n.fondo() || n.pinchos.iter().any(|p| toca(&caja, &p.danio())) {
        Evento::Muere
    } else {
        Evento::Nada
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Destino {
    Muere,
    Gana,
    Aterriza(Cuerpo),
}

/// Sigue al robot en el aire (saltando o no en el primer paso) hasta que vuelve a pisar.
fn volar(mut h: Cuerpo, saltar: bool, n: &Nivel) -> Destino {
    for i in 0..900 {
        match paso_heroe(&mut h, saltar && i == 0, n) {
            Evento::Muere => return Destino::Muere,
            Evento::Gana => return Destino::Gana,
            Evento::Nada if h.en_suelo => return Destino::Aterriza(h),
            Evento::Nada => {}
        }
    }
    Destino::Muere
}

impl PartialEq for Cuerpo {
    fn eq(&self, o: &Self) -> bool {
        self.pos == o.pos && self.dir == o.dir
    }
}

/// ¿Se puede llegar a la estrella sin contar los dragones? Busca entre todos los momentos de saltar
/// (en cada paso con los pies en el suelo) y solo acepta un salto si saltar un paso antes y uno
/// después tampoco mata: ningún salto pide precisión de un solo fotograma.
fn resoluble(n: &Nivel) -> bool {
    let clave = |h: &Cuerpo| (h.pos.x.round() as i32, h.pos.y.round() as i32, h.dir as i8);
    let inicio = Cuerpo::nuevo(n.heroe, VELOCIDAD, HEROE);
    let mut cola = VecDeque::new();
    match volar(inicio, false, n) {
        Destino::Aterriza(h) => cola.push_back(h),
        Destino::Gana => return true,
        Destino::Muere => return false,
    }
    let mut vistos = HashSet::new();
    while let Some(h) = cola.pop_front() {
        // Camina hasta caer, morir o volver a un sitio ya visto.
        let mut camino = Vec::new();
        let mut s = h;
        while vistos.insert(clave(&s)) {
            camino.push(s);
            let mut t = s;
            match paso_heroe(&mut t, false, n) {
                Evento::Gana => return true,
                Evento::Muere => break,
                Evento::Nada if t.en_suelo => s = t,
                Evento::Nada => {
                    match volar(t, false, n) {
                        Destino::Gana => return true,
                        Destino::Aterriza(c) => cola.push_back(c),
                        Destino::Muere => {}
                    }
                    break;
                }
            }
        }
        let saltos: Vec<Destino> = camino.iter().map(|s| volar(*s, true, n)).collect();
        for (i, d) in saltos.iter().enumerate() {
            let vecino_muere = |j: usize| saltos.get(j) == Some(&Destino::Muere);
            if vecino_muere(i + 1) || (i > 0 && vecino_muere(i - 1)) {
                continue;
            }
            match d {
                Destino::Gana => return true,
                Destino::Aterriza(c) => cola.push_back(*c),
                Destino::Muere => {}
            }
        }
    }
    false
}

// --- Niveles generados ---------------------------------------------------------------------------

/// La dificultad de un nivel generado, de 0 (el primero) a 1 (desde el nivel 24).
fn dificultad(n: u32) -> f32 {
    (n.saturating_sub(4) as f32 / 20.0).min(1.0)
}

/// El suelo no sube más que esto ni baja más que la base.
const CIMA: f32 = 200.0;
const BASE: f32 = 480.0;

struct Generador {
    n: Nivel,
    a: Azar,
    /// Hasta dónde llega lo construido y la altura del suelo ahí.
    x: f32,
    g: f32,
    dif: f32,
}

impl Generador {
    fn solido(&mut self, tipo: Tipo, r: Rect) {
        self.n.solidos.push(Solido { r, tipo });
    }

    fn suelo(&mut self, x0: f32, x1: f32, y: f32) {
        self.solido(Tipo::Suelo, Rect::new(x0, y, x1 - x0, HONDO));
    }

    fn pinchos(&mut self, r: Rect, punta: Punta) {
        self.n.pinchos.push(Pinchos { r, punta });
    }

    fn plataforma(&mut self, x: f32, y: f32, largo: f32) {
        self.solido(Tipo::Piso, Rect::new(x, y, largo, 12.0));
    }

    /// Pinchos en el suelo que hay que saltar (nivel 1).
    fn pinchos_suelo(&mut self) {
        let (r, w) = (
            self.a.entre(100.0, 160.0),
            self.a.entre(60.0, 90.0 + 70.0 * self.dif),
        );
        let x = self.x;
        self.suelo(x, x + r + w + 120.0, self.g);
        self.pinchos(Rect::new(x + r, self.g - PINCHO, w, PINCHO), Punta::Arriba);
        self.x += r + w + 120.0;
    }

    /// Pinchos al borde de un acantilado con pinchos en la cara y un suelo más bajo (nivel 1).
    fn acantilado(&mut self) {
        let d = self.a.entre(60.0, 110.0).min(BASE - self.g);
        let (r, w) = (
            self.a.entre(100.0, 160.0),
            self.a.entre(60.0, 80.0 + 60.0 * self.dif),
        );
        let borde = self.x + r + w;
        self.suelo(self.x, borde, self.g);
        self.pinchos(
            Rect::new(self.x + r, self.g - PINCHO, w, PINCHO),
            Punta::Arriba,
        );
        self.pinchos(
            Rect::new(borde, self.g + 2.0, PINCHO, d - 2.0),
            Punta::Derecha,
        );
        self.g += d;
        self.suelo(borde, borde + 210.0, self.g);
        self.x = borde + 210.0;
    }

    /// Un foso con pinchos en el fondo; el otro lado puede estar más alto o más bajo.
    fn foso(&mut self) {
        let (r, w) = (
            self.a.entre(100.0, 150.0),
            self.a.entre(70.0, 100.0 + 60.0 * self.dif),
        );
        let g2 = (self.g + self.a.entre(-45.0, 45.0)).clamp(CIMA, BASE);
        let borde = self.x + r;
        let fondo = self.g.max(g2) + 90.0;
        self.suelo(self.x, borde, self.g);
        self.suelo(borde, borde + w, fondo);
        self.pinchos(Rect::new(borde, fondo - PINCHO, w, PINCHO), Punta::Arriba);
        self.suelo(borde + w, borde + w + 140.0, g2);
        self.x = borde + w + 140.0;
        self.g = g2;
    }

    /// Un escalón: su cara es una pared que devuelve al robot (el bloque del nivel 1).
    fn escalon(&mut self) {
        let borde = self.x + self.a.entre(120.0, 180.0);
        self.suelo(self.x, borde, self.g);
        let subir = self.g - 80.0 >= CIMA && (self.g > 400.0 || self.a.f() < 0.5);
        if subir || self.g + 40.0 > BASE {
            let h = self.a.entre(30.0, 45.0 + 30.0 * self.dif);
            self.g -= h;
            self.solido(
                Tipo::ParedDer,
                Rect::new(borde - 2.0, self.g + 2.0, 6.0, h - 2.0),
            );
        } else {
            let h = self.a.entre(40.0, 110.0).min(BASE - self.g);
            self.solido(
                Tipo::ParedIzq,
                Rect::new(borde - 4.0, self.g + 2.0, 6.0, h - 2.0),
            );
            self.g += h;
        }
        self.suelo(borde, borde + 150.0, self.g);
        self.x = borde + 150.0;
    }

    /// Plataformas flotantes sobre un campo de pinchos (el nivel 1 y el 2).
    fn plataformas(&mut self) {
        let inicio = self.x + self.a.entre(110.0, 160.0);
        let cuantas = 1 + self.a.hasta(1 + (self.dif * 2.0) as usize);
        let (mut x, mut alto) = (inicio + self.a.entre(10.0, 40.0), self.a.entre(66.0, 84.0));
        let mut fin = x;
        for i in 0..cuantas {
            let largo = self.a.entre(110.0, 190.0 - 50.0 * self.dif);
            self.plataforma(x, self.g - alto, largo);
            fin = x + largo;
            if i + 1 < cuantas {
                x = fin + self.a.entre(50.0, 70.0 + 60.0 * self.dif);
                alto = (alto + self.a.entre(-30.0, 30.0)).clamp(62.0, 92.0);
            }
        }
        let fin = fin + self.a.entre(30.0, 60.0 + 40.0 * self.dif);
        self.suelo(self.x, fin + 140.0, self.g);
        self.pinchos(
            Rect::new(inicio, self.g - PINCHO, fin - inicio, PINCHO),
            Punta::Arriba,
        );
        self.x = fin + 140.0;
    }

    /// Un corral hundido entre dos paredes con dragones que van y vienen (nivel 3).
    fn corral(&mut self) {
        let d = self.a.entre(45.0, 70.0);
        if self.g + d > BASE {
            return self.escalon();
        }
        let e1 = self.x + self.a.entre(100.0, 150.0);
        let largo = self.a.entre(360.0, 480.0);
        let e2 = e1 + largo;
        let abajo = self.g + d;
        let g2 = abajo - self.a.entre(45.0, 72.0);
        self.suelo(self.x, e1, self.g);
        self.solido(
            Tipo::ParedIzq,
            Rect::new(e1 - 4.0, self.g + 2.0, 6.0, d - 2.0),
        );
        self.suelo(e1, e2, abajo);
        self.suelo(e2, e2 + 150.0, g2);
        self.solido(
            Tipo::ParedDer,
            Rect::new(e2 - 2.0, g2 + 2.0, 6.0, abajo - g2 - 2.0),
        );
        let cuantos = 1 + usize::from(self.dif > 0.5 && largo > 420.0);
        for i in 0..cuantos {
            let x = e1 + largo * (i + 1) as f32 / (cuantos + 1) as f32;
            self.n
                .dragones
                .push((vec2(x, abajo), 75.0 + 90.0 * self.dif));
        }
        self.x = e2 + 150.0;
        self.g = g2;
    }

    /// Una pared alta que no se salta: hay que darse vuelta, subir a una plataforma con un poste
    /// que lo devuelve y desde ahí subir a lo alto de la pared (el nivel 2).
    fn torre(&mut self) {
        let alto = self.a.entre(66.0, 78.0);
        let pared = alto + self.a.entre(45.0, 68.0);
        let x_pared = self.x + self.a.entre(100.0, 150.0) + self.a.entre(300.0, 360.0);
        let este = x_pared - self.a.entre(110.0, 140.0);
        let oeste = este - self.a.entre(130.0, 170.0);
        self.suelo(self.x, x_pared, self.g);
        self.plataforma(oeste, self.g - alto, este - oeste);
        self.solido(
            Tipo::ParedIzq,
            Rect::new(oeste, self.g - alto - 40.0, 8.0, 40.0),
        );
        self.g -= pared;
        self.solido(
            Tipo::ParedDer,
            Rect::new(x_pared - 2.0, self.g + 3.0, 6.0, pared - 3.0),
        );
        self.suelo(x_pared, x_pared + 160.0, self.g);
        self.x = x_pared + 160.0;
    }

    /// La estrella, en uno de los tres sitios de los originales, y la pared del final.
    fn meta(&mut self) {
        let x = self.x;
        let fin = match self.a.hasta(3) {
            // Sobre una cornisa (nivel 1).
            0 => {
                let r = self.a.entre(150.0, 220.0);
                self.n.estrella = vec2(x + r, self.g - 40.0);
                x + r + 100.0
            }
            // Sobre pinchos (nivel 2).
            1 => {
                let w = self.a.entre(90.0, 142.0);
                self.pinchos(
                    Rect::new(x + 120.0, self.g - PINCHO, w, PINCHO),
                    Punta::Arriba,
                );
                self.n.estrella = vec2(x + 120.0 + w / 2.0, self.g - 58.0);
                x + 250.0 + w
            }
            // En el aire, más allá del borde, sobre un foso de pinchos (nivel 3).
            _ => {
                let borde = x + self.a.entre(150.0, 200.0);
                self.suelo(x, borde, self.g);
                self.n.estrella = vec2(
                    borde + self.a.entre(80.0, 120.0),
                    self.g - self.a.entre(70.0, 90.0),
                );
                let fondo = self.g + 100.0;
                self.suelo(borde, borde + 320.0, fondo);
                self.pinchos(
                    Rect::new(borde, fondo - PINCHO, 320.0, PINCHO),
                    Punta::Arriba,
                );
                self.x = borde + 320.0;
                self.g = fondo;
                borde + 320.0
            }
        };
        self.suelo(self.x, fin + 20.0, self.g);
        self.solido(Tipo::ParedDer, Rect::new(fin, self.g - 300.0, 20.0, 300.0));
    }
}

/// Construye el nivel `n` con la semilla `intento`; `facil` deja solo el camino a la estrella.
fn construir(n: u32, intento: u32, facil: bool) -> Nivel {
    let k = n.saturating_sub(4);
    let mut g = Generador {
        n: Nivel {
            noche: n % 2 == 1,
            heroe: vec2(60.0, BASE),
            ..Default::default()
        },
        a: Azar::nuevo(u64::from(n) * 1000 + u64::from(intento)),
        // Un tramo llano al empezar, para ver venir el primer obstáculo.
        x: 420.0,
        g: BASE,
        dif: dificultad(n),
    };
    g.solido(Tipo::ParedIzq, Rect::new(-20.0, BASE - 300.0, 20.0, 300.0));
    g.suelo(-20.0, 420.0, BASE);
    let tramos = if facil { 0 } else { 3 + (k / 3).min(5) };
    for _ in 0..tramos {
        let mut opciones: Vec<fn(&mut Generador)> = vec![
            Generador::pinchos_suelo,
            Generador::foso,
            Generador::escalon,
            Generador::plataformas,
        ];
        if g.g + 60.0 <= BASE {
            opciones.push(Generador::acantilado);
        }
        if k >= 1 {
            opciones.push(Generador::corral);
        }
        if k >= 2 && g.g - 146.0 >= CIMA {
            opciones.push(Generador::torre);
        }
        let i = g.a.hasta(opciones.len());
        opciones[i](&mut g);
    }
    g.meta();
    // Hierba y flores sobre el suelo, donde no hay pinchos.
    let suelos: Vec<Rect> =
        g.n.solidos
            .iter()
            .filter(|s| s.tipo == Tipo::Suelo && s.r.w > 100.0)
            .map(|s| s.r)
            .collect();
    for r in suelos {
        let x = g.a.entre(r.x + 30.0, r.right() - 30.0);
        let p = vec2(x, r.y);
        if g.n
            .pinchos
            .iter()
            .all(|k| (k.r.center().x - x).abs() > k.r.w / 2.0 + 30.0)
        {
            let (celda, lado) = if g.a.f() < 0.7 {
                (HIERBA, 52.0)
            } else {
                (FLOR, 44.0)
            };
            g.n.adornos.push((celda, p, lado));
        }
    }
    g.n
}

/// Un nivel generado que se puede pasar: prueba semillas hasta que [`resoluble`] lo acepta.
fn generar(n: u32) -> Option<Nivel> {
    (0..40).map(|i| construir(n, i, false)).find(resoluble)
}

// --- La partida ----------------------------------------------------------------------------------

struct Dragon {
    c: Cuerpo,
    /// Segundos desde que lo aplastaron.
    aplastado: Option<f32>,
}

impl Dragon {
    /// Extend the landing area only for a downward approach from above.
    /// A glancing hit needs a little more airtime to clear the next ledge.
    fn stomp(&mut self, hero: &mut Cuerpo) -> bool {
        let bounds = self.c.caja();
        let overhang = (hero.pos.x - self.c.pos.x).abs() - self.c.medida.x;
        let reach = hero.medida.x + if hero.vy > 0. { STOMP_MARGIN } else { 0. };
        if hero.pos.y <= bounds.y || hero.pos.y >= bounds.center().y || overhang >= reach {
            return false;
        }
        if hero.vy > 0. {
            let edge = overhang.max(0.) / reach;
            hero.vy *= -(1. + EDGE_LIFT * edge);
        }
        self.aplastado = Some(0.);
        true
    }
}

/// A single world-space focus shared by both aspect ratios. Looking ahead
/// relative to a clamped widescreen view used to hide obstacles near walls.
#[derive(Default)]
struct FollowCamera {
    focus: Vec2,
    lead: f32,
    ground: f32,
}

impl FollowCamera {
    const LEAD: f32 = 102.;

    fn reset(&mut self, hero: &Cuerpo) {
        self.lead = hero.dir * Self::LEAD;
        self.focus = hero.pos + vec2(self.lead, 0.);
        self.ground = hero.pos.y;
    }

    fn follow(&mut self, hero: &Cuerpo) {
        // Ease the lead through a reversal and bound the pan speed at a wall.
        self.lead += ((Self::LEAD * hero.dir - self.lead) * 5.).clamp(-180., 180.) * DT;
        let dx = hero.pos.x + self.lead - self.focus.x;
        self.focus.x += (dx * 9.).clamp(-270., 270.) * DT;

        // A normal jump rises about 100 px. Hold the horizon until landing,
        // but follow longer falls and high bounces before the robot leaves view.
        self.ground = if hero.en_suelo {
            hero.pos.y
        } else {
            self.ground.clamp(hero.pos.y - 55., hero.pos.y + 110.)
        };
        self.focus.y += ((self.ground - self.focus.y) * 7.).clamp(-260., 260.) * DT;
    }

    fn origin(&self, level: &Nivel, width: f32) -> Vec2 {
        let (left, right, top, bottom) = level.limites();
        let x = if right - left < width {
            (left + right - width) * 0.5
        } else {
            (self.focus.x - width * 0.5).clamp(left - 20., right + 20. - width)
        };
        let floor = bottom - ALTO;
        let y = (self.focus.y - ALTO * 0.6).clamp(top.min(floor), floor);
        vec2(x, y)
    }
}

pub struct OneButton {
    numero: u32,
    nivel: Nivel,
    heroe: Cuerpo,
    dragones: Vec<Dragon>,
    camara: FollowCamera,
    vidas: u32,
    puntos: u32,
    salto_pendiente: f32,
    tiempo: f32,
    /// Segundos en el nivel actual.
    en_nivel: f32,
    muerto: Option<f32>,
    ganado: Option<f32>,
}

impl OneButton {
    fn nuevo() -> Self {
        let mut juego = Self {
            numero: 1,
            nivel: Nivel::default(),
            heroe: Cuerpo::nuevo(Vec2::ZERO, VELOCIDAD, HEROE),
            dragones: Vec::new(),
            camara: FollowCamera::default(),
            vidas: VIDAS,
            puntos: 0,
            salto_pendiente: 0.0,
            tiempo: 0.0,
            en_nivel: 0.0,
            muerto: None,
            ganado: None,
        };
        juego.cargar(1);
        juego
    }

    /// Empieza (o reinicia, como Application.LoadLevel) el nivel `n`.
    fn cargar(&mut self, n: u32) {
        if n != self.numero || self.nivel.solidos.is_empty() {
            self.nivel = nivel(n);
        }
        self.numero = n;
        self.heroe = Cuerpo::nuevo(self.nivel.heroe, VELOCIDAD, HEROE);
        self.dragones = self
            .nivel
            .dragones
            .iter()
            .map(|&(p, v)| Dragon {
                c: Cuerpo::nuevo(p, v, DRAGON),
                aplastado: None,
            })
            .collect();
        self.muerto = None;
        self.ganado = None;
        self.salto_pendiente = 0.0;
        self.en_nivel = 0.0;
        self.camara.reset(&self.heroe);
    }

    fn morir(&mut self) {
        sonar("muerte");
        self.muerto = Some(0.0);
        self.vidas -= 1;
        self.heroe.vy = -350.0;
    }
}

impl Minijuego for OneButton {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += MOTION_DT;
        self.en_nivel += DT;
        for d in &mut self.dragones {
            if let Some(t) = &mut d.aplastado {
                *t += DT;
            }
        }
        self.dragones
            .retain(|d| d.aplastado.is_none_or(|t| t < 0.6));
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.heroe.vy += GRAVEDAD * DT;
            self.heroe.pos.y += self.heroe.vy * DT;
            if *t > MUERTE && self.vidas > 0 {
                self.cargar(self.numero);
            }
            return;
        }
        if let Some(t) = &mut self.ganado {
            *t += DT;
            if *t > VICTORIA {
                self.cargar(self.numero + 1);
            }
            return;
        }

        self.salto_pendiente = if e.accion() {
            MEMORIA_SALTO
        } else {
            (self.salto_pendiente - DT).max(0.0)
        };
        let saltar = self.salto_pendiente > 0.0 && self.heroe.en_suelo;
        if saltar {
            self.salto_pendiente = 0.0;
            sonar("salto");
        }
        let evento = paso_heroe(&mut self.heroe, saltar, &self.nivel);

        // Los dragones caminan de pared a pared; al tocar pinchos pierden el control (como
        // Platformer2DDragonControl, que se destruye) y si caen al vacío desaparecen.
        let fondo = self.nivel.fondo();
        let robot = self.heroe.caja();
        let mut choca = false;
        for d in self.dragones.iter_mut().filter(|d| d.aplastado.is_none()) {
            d.c.mover(&self.nivel.solidos);
            let caja = d.c.caja();
            if self.nivel.pinchos.iter().any(|p| toca(&caja, &p.r)) {
                d.c.dir = 0.0;
            }
            if d.c.pos.y > fondo {
                d.aplastado = Some(0.6);
            } else if d.stomp(&mut self.heroe) {
                sonar("salto");
            } else if toca(&caja, &robot) {
                choca = true;
            }
        }

        match evento {
            Evento::Gana => {
                sonar("estrella");
                self.ganado = Some(0.0);
                self.puntos += 1;
            }
            Evento::Muere => self.morir(),
            Evento::Nada if choca => self.morir(),
            Evento::Nada => {}
        }
        self.camara.follow(&self.heroe);
    }

    fn portrait_view(&self, aspect: f32) -> Option<(usize, Rect)> {
        let w = (680. * aspect).max(480.);
        let h = w / aspect;
        let origin = self.camara.origin(&self.nivel, w);
        let x = origin.x;
        let y = origin.y + (ALTO - h) * 0.72;
        Some((3, Rect::new(x, y, w, h)))
    }

    fn dibujar(&self, l: &Lienzo) {
        let cam = self.camara.origin(&self.nivel, ANCHO);
        l.scenery.runner(cam, WIDE, false);
        self.draw_world(l, cam, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        l.scenery.runner(view.point(), view, false);
        self.draw_world(l, Vec2::ZERO, view);
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        self.vidas == 0 && self.muerto.is_some_and(|t| t > MUERTE)
    }
}

impl OneButton {
    fn draw_world(&self, l: &Lienzo, cam: Vec2, view: Rect) {
        if self.nivel.noche {
            draw_rectangle(
                view.x,
                view.y,
                view.w,
                view.h,
                Color::new(0., 0.15, 0.32, 0.48),
            );
        }

        let ink = Color::from_hex(0x171734);
        for &(slot, root, size) in &self.nivel.adornos {
            l.sprite_ex(
                slot,
                plant_center(slot, root, size) - cam,
                size,
                0.,
                false,
                Color::from_hex(0x9afcde),
            );
        }
        for s in &self.nivel.solidos {
            let r = Rect::new(s.r.x - cam.x, s.r.y - cam.y, s.r.w, s.r.h);
            if !view.overlaps(&r) {
                continue;
            }
            match s.tipo {
                Tipo::Suelo | Tipo::Bloque => {
                    let mut cliff = r;
                    if s.tipo == Tipo::Suelo {
                        cliff.h = view.bottom() - cliff.y;
                    }
                    let lip = cliff.h.min(25.);
                    let base = Rect::new(cliff.x, cliff.y + lip, cliff.w, cliff.h - lip);
                    if base.h > 0. {
                        l.ledge(base, Ledge::Basalt, view);
                        draw_rectangle(
                            base.x,
                            base.y,
                            base.w,
                            base.h,
                            Color::new(0.08, 0.05, 0.22, 0.5),
                        );
                    }
                    l.ledge(Rect { h: lip, ..cliff }, Ledge::Clover, view);
                    draw_rectangle_lines(cliff.x, cliff.y, cliff.w, cliff.h, 3., ink);
                }
                Tipo::Piso => l.ledge(r, Ledge::Plank, view),
                Tipo::ParedDer | Tipo::ParedIzq => l.post(r),
            }
        }
        for p in &self.nivel.pinchos {
            let (largo, hondo, giro) = match p.punta {
                Punta::Arriba => (p.r.w, p.r.h, 0.0),
                Punta::Abajo => (p.r.w, p.r.h, std::f32::consts::PI),
                Punta::Derecha => (p.r.h, p.r.w, std::f32::consts::FRAC_PI_2),
                Punta::Izquierda => (p.r.h, p.r.w, -std::f32::consts::FRAC_PI_2),
            };
            let cuantos = (largo / (hondo * 0.75)).ceil().max(1.0);
            let lateral = matches!(p.punta, Punta::Derecha | Punta::Izquierda);
            for i in 0..cuantos as usize {
                let t = (i as f32 + 0.5) / cuantos;
                let c = if lateral {
                    vec2(p.r.center().x, p.r.y + t * p.r.h)
                } else {
                    vec2(p.r.x + t * p.r.w, p.r.center().y)
                };
                l.sprite_ex(PINCHOS, c - cam, hondo * 1.05, giro, false, WHITE);
            }
        }

        let brillo = (self.tiempo * 3.0).sin();
        let estrella = self.nivel.estrella - cam + vec2(0.0, brillo * 3.0);
        match self.ganado {
            Some(t) => {
                l.sprite_ex(ESTRELLA, estrella, 42.0 + t * 60.0, t * 6.0, false, WHITE);
                draw_circle_lines(
                    estrella.x,
                    estrella.y,
                    20.0 + t * 160.0,
                    4.0,
                    Color::new(1.0, 0.9, 0.3, 1.0 - t / VICTORIA),
                );
            }
            None => l.sprite_ex(ESTRELLA, estrella, 42.0, brillo * 0.2, false, WHITE),
        }

        for d in &self.dragones {
            let centro = d.c.pos - cam - vec2(0.0, 29.0);
            match d.aplastado {
                Some(t) => l.sprite_ex(
                    DRAGON_RUN[0],
                    centro + vec2(0.0, t * 40.0),
                    78.0,
                    std::f32::consts::PI,
                    d.c.dir > 0.0,
                    Color::new(1.0, 1.0, 1.0, 1.0 - t / 0.6),
                ),
                None => {
                    let paso = if d.c.dir == 0. {
                        DRAGON_RUN[0]
                    } else {
                        DRAGON_RUN[(self.tiempo * 13.) as usize % DRAGON_RUN.len()]
                    };
                    l.sprite_ex(paso, centro, 78.0, 0.0, d.c.dir < 0.0, WHITE);
                }
            }
        }

        let centro = self.heroe.pos - cam - vec2(0.0, 30.0);
        let espejo = self.heroe.dir < 0.0;
        match self.muerto {
            Some(t) => l.sprite_ex(CAE, centro, 66.0, t * 8.0, espejo, WHITE),
            None if !self.heroe.en_suelo => l.sprite_ex(SALTA, centro, 66.0, 0.0, espejo, WHITE),
            None => {
                let feet = self.heroe.pos;
                let step = (self.tiempo * 16.) as usize % RUN.len();
                let floor = support_at(
                    feet,
                    vec2(HEROE.x, 0.01),
                    self.nivel.solidos.iter().map(|s| s.r),
                );
                let step = floor.map_or(step, |r| planted_step(feet.x, espejo, r, step));
                // The 66 px robot's soles are 30 px below the sprite centre.
                l.sprite_ex(RUN[step], centro + vec2(0., 2.), 66., 0., espejo, WHITE);
            }
        }

        let banner = if view == WIDE {
            l.level(self.numero, self.vidas, RUN[0]);
            vec2(ANCHO / 2., 200.)
        } else {
            let status = vec2(view.x + 112., view.y + view.h * 0.14);
            l.level_at(self.numero, self.vidas, RUN[0], status);
            vec2(view.center().x, view.y + view.h * 0.36)
        };
        let nombre = format!("Level {}", self.numero);
        if self.en_nivel < 1.5 && self.ganado.is_none() {
            let alfa = (1.5 - self.en_nivel).min(1.0);
            let origen = if self.numero <= 3 {
                "original level"
            } else {
                "new level"
            };
            l.title(
                &nombre,
                banner,
                50.,
                view.w * 0.85,
                Color { a: alfa, ..WHITE },
            );
            l.title(
                origen,
                banner + vec2(0., 46.),
                19.,
                view.w * 0.82,
                Color {
                    a: alfa,
                    ..crate::ui::AMBER
                },
            );
        }
        if self.ganado.is_some() {
            l.title("Level complete!", banner, 48., view.w * 0.85, GOLD);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crossing_either_end_of_a_deck_does_not_turn_lift_or_ground_the_robot() {
        let level = nivel(1);
        let deck = level
            .solidos
            .iter()
            .find(|s| s.tipo == Tipo::Piso)
            .unwrap()
            .r;
        for (edge, dir) in [(deck.x, 1.), (deck.right(), -1.)] {
            for vy in [-90., 90.] {
                let feet = vec2(edge - dir * HEROE.x, deck.y + 6.);
                let mut hero = Cuerpo::nuevo(feet, VELOCIDAD, HEROE);
                hero.dir = dir;
                hero.vy = vy;
                let mut free = hero;
                for _ in 0..5 {
                    hero.mover(&level.solidos);
                    free.mover(&[]);
                    assert_eq!(hero.pos, free.pos);
                    assert_eq!(hero.dir, dir);
                    assert!(!hero.en_suelo);
                }
            }
        }
    }

    #[test]
    fn jump_through_a_deck_land_and_turn_at_the_wall() {
        let level = nivel(2);
        let mut hero = Cuerpo::nuevo(vec2(100., 480.), VELOCIDAD, HEROE);
        hero.en_suelo = true;
        let Destino::Aterriza(mut hero) = volar(hero, true, &level) else {
            panic!("missed the first deck");
        };
        assert_eq!(hero.pos.y, 396.3);
        assert_eq!(hero.dir, 1.);
        let deck = level.solidos.iter().find(|s| s.tipo == Tipo::Piso).unwrap();
        hero.pos.x = deck.r.right() + HEROE.x;
        hero.mover(&level.solidos);
        assert!(!hero.en_suelo);
        for (x, dir) in [(1060. - HEROE.x, 1.), (19.1 + HEROE.x, -1.)] {
            hero.pos = vec2(x, 480.);
            hero.dir = dir;
            hero.mover(&level.solidos);
            assert_eq!(hero.dir, -dir);
        }
    }

    #[test]
    fn a_boot_touches_the_deck_at_both_ends_of_a_stride() {
        let sheet = Image::from_file_with_format(FICHA.atlas, Some(ImageFormat::Png)).unwrap();
        let deck = Rect::new(0., 100., 160., 18.);
        for x in [-7., 0., 80., 160., 167.] {
            let floor =
                support_at(vec2(x, deck.y), vec2(HEROE.x, 0.01), [deck].into_iter()).unwrap();
            for left in [false, true] {
                for step in 0..RUN.len() {
                    let slot = RUN[planted_step(x, left, floor, step)];
                    let scale = 66. / 127.;
                    let row = (64. + 28. / scale) as usize;
                    let first = (slot / 4 * 128 + row) * 512 + slot % 4 * 128;
                    assert!(
                        (0..128).any(|u| {
                            let dx = (u as f32 - 63.5) * scale;
                            let sole = if left { x - dx } else { x + dx };
                            (deck.x..=deck.right()).contains(&sole)
                                && sheet.get_image_data()[first + u][3] > 150
                        }),
                        "x={x} left={left} slot={slot}"
                    );
                }
            }
        }
    }

    #[test]
    fn plants_touch_the_surface_even_with_transparent_sprite_margins() {
        let sheet = Image::from_file_with_format(FICHA.atlas, Some(ImageFormat::Png)).unwrap();
        for level in originales()
            .into_iter()
            .chain((4..14).map(|n| construir(n, 0, false)))
        {
            for &(slot, root, size) in &level.adornos {
                assert!(level.solidos.iter().any(|s| {
                    matches!(s.tipo, Tipo::Suelo | Tipo::Piso)
                        && s.r.y == root.y
                        && s.r.x <= root.x
                        && root.x <= s.r.right()
                }));
                let center = plant_center(slot, root, size);
                let last = (0..128)
                    .rev()
                    .find(|y| {
                        let start = (slot / 4 * 128 + y) * 512 + slot % 4 * 128;
                        sheet.get_image_data()[start..start + 128]
                            .iter()
                            .any(|p| p[3] > 150)
                    })
                    .unwrap();
                let base = center.y + (last as f32 + 1. - 64.) * size / 128.;
                assert!((0.0..=3.0).contains(&(base - root.y)));
            }
        }
    }

    #[test]
    fn portrait_camera_follows_the_robot_in_both_directions() {
        let mut game = OneButton::nuevo();
        for aspect in [0.42, 0.56, 0.75] {
            game.cargar(1);
            let mut prev = game.portrait_view(aspect).unwrap().1;
            for dir in [1., -1.] {
                for x in (70..2200).step_by(4) {
                    game.heroe.pos.x = if dir > 0. { x as f32 } else { 2270. - x as f32 };
                    game.heroe.dir = dir;
                    game.camara.follow(&game.heroe);
                    let (_, view) = game.portrait_view(aspect).unwrap();
                    let feet = game.heroe.pos;
                    assert!(view.contains(feet));
                    assert!(view.contains(feet - vec2(0., 66.)));
                    assert!((view.x - prev.x).abs() <= 270. * DT + 0.001);
                    prev = view;
                }
            }
        }
    }

    #[test]
    fn slower_robot_keeps_jump_range_and_a_steady_horizon() {
        let mut game = OneButton::nuevo();
        let idle = Entrada::default();
        let start = game.heroe.pos.x;
        for _ in 0..60 {
            game.paso(&idle);
        }
        assert!((game.heroe.pos.x - start - 200.).abs() < 0.1);
        let launch = game.heroe.pos;
        let y = game.camara.focus.y;
        game.paso(&Entrada {
            toque: true,
            ..idle
        });
        for _ in 0..100 {
            game.paso(&idle);
            assert!((game.camara.focus.y - y).abs() < 0.1);
            if game.heroe.en_suelo {
                break;
            }
        }
        assert!(game.heroe.en_suelo);
        assert!((280.0..=290.0).contains(&(game.heroe.pos.x - launch.x)));
    }

    #[test]
    fn los_tres_niveles_originales() {
        let niveles = originales();
        assert_eq!(niveles.len(), 3);
        let cuenta = |n: &Nivel, t: Tipo| n.solidos.iter().filter(|s| s.tipo == t).count();
        for n in &niveles {
            assert!(cuenta(n, Tipo::Suelo) >= 1 && cuenta(n, Tipo::ParedDer) >= 1);
            assert!(cuenta(n, Tipo::ParedIzq) >= 1 && !n.pinchos.is_empty());
            assert!(n.estrella != Vec2::ZERO && n.heroe != Vec2::ZERO);
        }
        assert_eq!(niveles[0].pinchos.len(), 2);
        assert_eq!(niveles[1].pinchos.len(), 4);
        assert_eq!(niveles[2].dragones.len(), 2);
        assert!(niveles[0].dragones.is_empty() && niveles[1].dragones.is_empty());
        assert!(niveles[2].noche && !niveles[0].noche);
        // Los dos primeros se pasan solo saltando; el tercero pide rebotar en un dragón.
        assert!(resoluble(&niveles[0]));
        assert!(resoluble(&niveles[1]));
    }

    #[test]
    fn dragon_margin_only_helps_landings_from_above() {
        let mut dragon = Dragon {
            c: Cuerpo::nuevo(vec2(0., 480.), 150., DRAGON),
            aplastado: None,
        };
        let mut hero = Cuerpo::nuevo(vec2(DRAGON.x + HEROE.x + 3., 452.), VELOCIDAD, HEROE);
        hero.vy = -300.;
        assert!(!dragon.stomp(&mut hero)); // Rising alongside a wing.
        hero.vy = 300.;
        hero.pos.x += 2.;
        assert!(!dragon.stomp(&mut hero)); // Outside the extra margin.
        hero.pos = vec2(0., 480.);
        assert!(!dragon.stomp(&mut hero)); // A side collision still hurts.
        assert!(dragon.aplastado.is_none());
        hero.pos.y = 452.;
        assert!(dragon.stomp(&mut hero));
        assert_eq!(hero.vy, -300.); // A centered hit keeps its original arc.
    }

    #[test]
    fn level_three_can_be_cleared_by_bouncing_on_both_dragons() {
        // Sweep the takeoff for the lower dragon while holding the other taps fixed.
        for takeoff in 323..=338 {
            replay_dragon_route(takeoff);
        }
    }

    fn replay_dragon_route(takeoff: usize) {
        // Fixed 60 Hz input frames from a playthrough, relative to level 3.
        // Jump to the right deck, turn at the wall, launch onto the lower
        // dragon, then jump onto the upper one. Jump for the star on return.
        let taps = [174, takeoff, 488, 929];
        let mut game = OneButton::nuevo();
        game.cargar(3);
        let mut bounces = 0;
        for frame in 0..18 * 60 {
            let falling = game.heroe.vy > 0.;
            game.paso(&Entrada {
                toque: taps.contains(&frame),
                ..Default::default()
            });
            assert_eq!(
                game.vidas, VIDAS,
                "takeoff {takeoff}, lost a life on frame {frame}"
            );
            if game.dragones.iter().any(|d| d.aplastado == Some(0.)) {
                assert!(falling && game.heroe.vy < 0., "no rebound on frame {frame}");
                bounces += 1;
            }
            if game.ganado.is_some() {
                break;
            }
        }
        assert_eq!(bounces, 2, "takeoff {takeoff}");
        assert!(game.ganado.is_some());
        assert_eq!(game.puntos(), 1);
    }

    #[test]
    fn clear_generated_levels_with_live_dragons_and_platforms() {
        // Zero-based tap frames at 60 Hz, relative to each level's start.
        // These playthroughs exercise the full update loop, including enemies
        // that the terrain-only reachability check does not simulate.
        let routes: &[(u32, &[usize])] = &[
            (4, &[1, 98, 179, 255, 340, 425, 516]),
            (5, &[1, 98, 183, 277, 380]),
            (6, &[1, 86, 174, 250, 335, 497, 652, 726]),
            (7, &[1, 86, 170, 281, 409, 494]),
            (8, &[1, 86, 151, 249, 330, 435, 498, 597]),
            (9, &[1, 86, 171, 278, 364, 439, 524]),
            (
                10,
                &[1, 92, 177, 262, 306, 397, 461, 530, 610, 727, 868, 953],
            ),
        ];
        let mut game = OneButton::nuevo();
        game.cargar(4);
        for &(level, taps) in routes {
            let mut bounced = false;
            let mut landed_on_deck = false;
            for frame in 0..30 * 60 {
                let before = game.heroe;
                game.paso(&Entrada {
                    toque: taps.contains(&frame),
                    ..Default::default()
                });
                assert_eq!(game.vidas, VIDAS, "level {level}, frame {frame}");
                if game.numero != level {
                    break;
                }
                bounced |= before.vy > 0.
                    && game.heroe.vy < 0.
                    && game.dragones.iter().any(|d| d.aplastado == Some(0.));
                landed_on_deck |= !before.en_suelo
                    && game.heroe.en_suelo
                    && game.nivel.solidos.iter().any(|s| {
                        s.tipo == Tipo::Piso
                            && s.r.y == game.heroe.pos.y
                            && s.r.right() > game.heroe.caja().x
                            && s.r.x < game.heroe.caja().right()
                    });
            }
            assert_eq!(
                game.numero,
                level + 1,
                "failed to advance from level {level}"
            );
            assert_eq!(game.puntos(), level - 3);
            if matches!(level, 6 | 10) {
                assert!(bounced, "missed the dragon in level {level}");
            }
            if matches!(level, 8 | 10) {
                assert!(landed_on_deck, "missed the platform in level {level}");
            }
        }
    }

    #[test]
    fn los_niveles_generados_se_pueden_pasar() {
        let peligros = |n: &Nivel| n.pinchos.len() + 2 * n.dragones.len() + n.solidos.len() / 3;
        let mut temprano = 0;
        let mut tarde = 0;
        for numero in 4..54 {
            // generar solo devuelve niveles que resoluble acepta.
            let n = generar(numero).expect("ninguna semilla dio un nivel que se pueda pasar");
            let (a, b) = (construir(numero, 0, false), construir(numero, 0, false));
            assert_eq!(
                a.solidos.len(),
                b.solidos.len(),
                "la semilla no reproduce el nivel"
            );
            for s in &n.solidos {
                assert!(s.r.w > 0.0 && s.r.h > 0.0);
                if s.tipo == Tipo::Suelo {
                    assert!((CIMA - 1.0..=BASE + 101.0).contains(&s.r.y), "{}", s.r.y);
                }
            }
            assert!(n.estrella.y > 0.0 && n.estrella.x > n.heroe.x);
            assert!(dificultad(numero + 1) >= dificultad(numero));
            if numero < 14 {
                temprano += peligros(&n);
            } else if numero >= 44 {
                tarde += peligros(&n);
            }
        }
        assert!(tarde > temprano, "{temprano} -> {tarde}");
    }

    #[test]
    fn tres_vidas_y_despues_termina() {
        let mut j = OneButton::nuevo();
        let nada = Entrada::default();
        for _ in 0..3 {
            j.morir();
            for _ in 0..100 {
                j.paso(&nada);
            }
        }
        assert!(j.terminado() && j.puntos() == 0);
    }

    #[test]
    fn la_estrella_pasa_al_nivel_siguiente() {
        let mut j = OneButton::nuevo();
        j.heroe.pos = j.nivel.estrella + vec2(0.0, 20.0);
        j.heroe.vy = -1000.0;
        let nada = Entrada::default();
        j.paso(&nada);
        assert_eq!(j.puntos(), 1);
        for _ in 0..80 {
            j.paso(&nada);
        }
        assert_eq!(j.numero, 2);
        assert_eq!(j.vidas, VIDAS);
    }
}
