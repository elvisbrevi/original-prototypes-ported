// Da Car (2015): un rally Dakar en moto. La primera etapa es la carrera original ("InGame" de
// data.js, en niveles/da-car.txt): la meta a la misma distancia, los mismos cuatro cerros que
// salen al azar delante de la moto con las reglas del grupo "Spawn" y el reloj que sigue corriendo
// aunque te caigas. Si el piloto se golpea la cabeza, pierde una vida y la etapa vuelve a empezar.
// Después vienen las etapas 2, 3... con las mismas reglas: más largas, con los spawns más juntos,
// más marcas de spawn y cerros más grandes o dados vuelta. Un punto por etapa o voltereta hacia
// atrás y dos por voltereta hacia delante.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{
    ANCHO, Azar, DT, Entrada, Ficha, Lienzo, Minijuego, Tile, WIDE, sonar, sostener,
};

pub const FICHA: Ficha = Ficha {
    slug: "da-car",
    titulo: "Da Car",
    artwork: (1, 3),
    unit: "pts",
    hint: "Hold Space for gas    Tilt with the arrow keys",
    touch_hint: "Hold gas to ride    Use arrows to lean",
    anio: 2015,
    ayuda: "Hold Space to accelerate. Use the arrows to tilt.",
    color: Color::new(0.78, 0.5, 0.18, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[Boton {
            letra: "B",
            etiqueta: "GAS",
        }],
        start: None,
        zonas: &[],
    },
    outlined: &[PILOTO, 7, 8],
    atlas: include_bytes!("../../assets/da-car.png"),
    nuevo: || Box::new(DaCar::nuevo()),
};

// Sprite slots in assets/da-car.png.
const MOTO: usize = 0;
const RUEDA: usize = 1;
const PILOTO: usize = 2;
const CAIDO: usize = 3;
const POLVO: usize = 4;
const ARCO: usize = 5;
const HELMET: usize = 6;
const TUCK: usize = 7;
const LEAN_BACK: usize = 8;
const DUST_CLOUD: usize = 9;

/// La carrera original, extraída de data.js por tools/niveles/da-car.py.
const ORIGINAL: &str = include_str!("../../niveles/da-car.txt");

/// Radio de las ruedas y distancia entre ellas (las del original, por 1.2).
const R: f32 = 16.0;
const EJE: f32 = 76.0;
/// Box2D con gravedad 10 y 50 px por metro: 500 px/s², por 1.2.
const GRAVEDAD: f32 = 600.0;
/// Las ruedas giran como mucho a 2805 °/s y suben 15 °/s por tick (y bajan 10 al soltar); con
/// el radio de la rueda eso da la velocidad del borde.
const VMAX: f32 = 2805.0 / 180.0 * PI * R;
const RAMPA: f32 = 15.0 / 180.0 * PI * R * 60.0;
const BAJADA: f32 = 10.0 / 180.0 * PI * R * 60.0;
/// Agarre de la rueda en el suelo (el original tenía fricción 500: casi no resbala).
const AGARRE: f32 = 1500.0;
/// Velocidad de giro de la moto al inclinarla (el original fijaba 200°/s).
const GIRO_MAX: f32 = 200.0 / 180.0 * PI;
/// El terreno se guarda como alturas cada PASO px.
const PASO: f32 = 4.0;
/// La pendiente más parada del terreno (unos 50°).
const PENDIENTE_MAX: f32 = 1.2;
const VIDAS: u32 = 3;
/// Con una rueda en el suelo y sin inclinar, lo que queda del giro de la moto en cada paso.
const AMORTIGUA: f32 = 0.8;
/// Lo que avanza la moto en un tick a toda velocidad, para ubicar los cerros que salen mientras
/// la tirada no da ninguno (el original vuelve a tirar en el tick siguiente).
const AVANCE_TICK: f32 = VMAX / 60.0;

/// La carrera de data.js.
struct Original {
    suelo: f32,
    moto: f32,
    spawns: Vec<f32>,
    distancia: f32,
    fin: f32,
    meta: f32,
    /// Perfil de cada cerro: (x desde su centro, y absoluta), de izquierda a derecha.
    cerros: Vec<Vec<Vec2>>,
}

fn leer_original() -> Original {
    let mut o = Original {
        suelo: 0.0,
        moto: 0.0,
        spawns: Vec::new(),
        distancia: 0.0,
        fin: 0.0,
        meta: 0.0,
        cerros: Vec::new(),
    };
    for linea in ORIGINAL.lines().filter(|l| !l.starts_with('#')) {
        let mut partes = linea.split_whitespace();
        let (Some(clave), Some(valor)) = (partes.next(), partes.next()) else {
            continue;
        };
        let n = || valor.parse::<f32>().expect("número en da-car.txt");
        match clave {
            "suelo" => o.suelo = n(),
            "moto" => o.moto = n(),
            "spawn" => o.spawns.push(n()),
            "distancia" => o.distancia = n(),
            "fin" => o.fin = n(),
            "meta" => o.meta = n(),
            "cerro" => o.cerros.push(
                partes
                    .map(|p| {
                        let (x, y) = p.split_once(',').expect("punto x,y");
                        vec2(x.parse().unwrap(), y.parse().unwrap())
                    })
                    .collect(),
            ),
            _ => panic!("línea desconocida en da-car.txt: {linea}"),
        }
    }
    o
}

/// Un cerro puesto en la pista.
#[derive(Clone, Copy)]
struct Cerro {
    x: f32,
    tipo: usize,
    espejo: bool,
    escala: f32,
}

/// Una etapa: sus cerros, la meta y el terreno ya calculado.
struct Etapa {
    numero: u32,
    cerros: Vec<Cerro>,
    meta: f32,
    alturas: Vec<f32>,
}

/// Lo que endurece cada etapa: largo (factor sobre la carrera original), distancia de spawn,
/// marcas de spawn, escala máxima de los cerros y probabilidad de que salgan dados vuelta.
fn dificultad(n: u32) -> (f32, f32, usize, f32, f32) {
    let k = (n - 1) as f32;
    if n == 1 {
        return (1.0, 1.0, 3, 1.0, 0.0);
    }
    (
        (1.0 + 0.15 * k).min(2.5),
        (1.0 - 0.025 * k).max(0.75),
        (3 + (n as usize - 1) / 2).min(7),
        (1.0 + 0.025 * k).min(1.3),
        0.3,
    )
}

/// Arma la etapa `n` con las reglas del grupo "Spawn": cada marca, cuando la moto la pasa por
/// `distancia`, tira round(random(0, 4)) para cada cerro (sale el que saca su número; si no sale
/// ninguno vuelve a tirar al tick siguiente) y salta a `distancia` delante de la moto, donde
/// nacen los cerros. Pasado `fin` ya no salen más.
fn generar(o: &Original, n: u32, semilla: u64) -> Etapa {
    let mut azar = Azar::nuevo(semilla);
    let (largo, juntos, marcas, escala_max, volteo) = dificultad(n);
    let meta = o.moto + (o.meta - o.moto) * largo;
    let fin = meta - (o.meta - o.fin);
    let distancia = o.distancia * juntos;
    let mut spawns = o.spawns.clone();
    while spawns.len() < marcas {
        // Marcas nuevas: copias corridas de las originales.
        let base = o.spawns[spawns.len() % o.spawns.len()];
        spawns.push(base + azar.entre(120.0, 260.0));
    }
    let mut cerros = Vec::new();
    for s in spawns {
        let mut x = s;
        loop {
            let mut moto = x + distancia + azar.entre(0.0, AVANCE_TICK);
            if moto >= fin {
                break;
            }
            let salen = loop {
                let salen: Vec<usize> = (0..o.cerros.len())
                    .filter(|&k| (azar.f() * 4.0).round() as usize == k)
                    .collect();
                if !salen.is_empty() {
                    break salen;
                }
                moto += AVANCE_TICK;
            };
            x = moto + distancia;
            for tipo in salen {
                cerros.push(Cerro {
                    x,
                    tipo,
                    espejo: azar.f() < volteo,
                    escala: azar.entre(1.0, escala_max),
                });
            }
        }
    }
    let mut etapa = Etapa {
        numero: n,
        cerros,
        meta,
        alturas: Vec::new(),
    };
    let muestras = ((meta + 2.0 * ANCHO) / PASO) as usize;
    etapa.alturas = (0..muestras)
        .map(|i| altura_cerros(o, &etapa.cerros, i as f32 * PASO))
        .collect();
    // Las caras más paradas que PENDIENTE_MAX se rellenan al pie (como el agarre de Box2D, que
    // no deja que la rueda se trabe contra un escalón).
    let paso = PENDIENTE_MAX * PASO;
    for i in 1..muestras {
        etapa.alturas[i] = etapa.alturas[i].min(etapa.alturas[i - 1] + paso);
    }
    for i in (0..muestras - 1).rev() {
        etapa.alturas[i] = etapa.alturas[i].min(etapa.alturas[i + 1] + paso);
    }
    etapa
}

/// La altura del terreno en x: el llano y, encima, el más alto de los cerros que lo cubren.
fn altura_cerros(o: &Original, cerros: &[Cerro], x: f32) -> f32 {
    let mut y = o.suelo;
    for c in cerros {
        let p = &o.cerros[c.tipo];
        let mut u = (x - c.x) / c.escala;
        if c.espejo {
            u = -u;
        }
        let (a, b) = (p[0].x, p[p.len() - 1].x);
        if u <= a || u >= b {
            continue;
        }
        let i = p.windows(2).position(|w| u <= w[1].x).unwrap_or(0);
        let t = (u - p[i].x) / (p[i + 1].x - p[i].x);
        let alto = o.suelo - (p[i].y + (p[i + 1].y - p[i].y) * t);
        y = y.min(o.suelo - alto * c.escala);
    }
    y
}

impl Etapa {
    fn punto(&self, i: isize) -> Vec2 {
        let i = i.clamp(0, self.alturas.len() as isize - 1);
        vec2(i as f32 * PASO, self.alturas[i as usize])
    }

    fn altura(&self, x: f32) -> f32 {
        let i = (x / PASO).floor() as isize;
        let (a, b) = (self.punto(i), self.punto(i + 1));
        a.y + (b.y - a.y) * ((x - a.x) / PASO).clamp(0.0, 1.0)
    }

    /// Saca una rueda del terreno (círculo contra la línea del terreno) y dice hacia dónde la
    /// empuja el suelo.
    fn apoyar(&self, mut p: Vec2) -> Option<(Vec2, Vec2)> {
        // Si el centro quedó bajo tierra, primero vuelve arriba.
        let h = self.altura(p.x);
        if p.y > h {
            p.y = h - R;
        }
        let mut normal = Vec2::ZERO;
        let i0 = ((p.x - R) / PASO).floor() as isize - 1;
        let i1 = ((p.x + R) / PASO).ceil() as isize + 1;
        for i in i0..i1 {
            let (a, b) = (self.punto(i), self.punto(i + 1));
            let ab = b - a;
            let q = a + ab * ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let d = p - q;
            let dist = d.length();
            if dist < R && dist > 1e-4 {
                let n = d / dist;
                p += n * (R - dist);
                normal += n;
            }
        }
        (normal != Vec2::ZERO).then(|| (p, normal.normalize()))
    }
}

pub struct DaCar {
    original: Original,
    etapa: Etapa,
    /// Rueda trasera y delantera (integración de Verlet: la velocidad es `ruedas - antes`).
    ruedas: [Vec2; 2],
    antes: [Vec2; 2],
    /// Hacia dónde empuja el suelo a cada rueda, si la toca.
    apoyo: [Option<Vec2>; 2],
    giro_ruedas: f32,
    /// La velocidad a la que se le ordena girar a las ruedas (velocidadMoto del original).
    objetivo: f32,
    camara: Vec2,
    vidas: u32,
    score: u32,
    /// Signed rotation of the chassis since takeoff, minus completed flips.
    rotation: f32,
    trick: Option<(&'static str, u32, f32)>,
    /// El reloj de la etapa: no vuelve a cero al caerse, sí al llegar a la meta.
    reloj: f32,
    /// Arrancó la etapa (con ↑, como "Presiona UP para comenzar").
    empezo: bool,
    /// Segundos desde la meta (y el tiempo que hizo).
    llegada: Option<(f32, f32)>,
    tiempo: f32,
    /// Segundos desde el choque, y el piloto que sale volando (posición y velocidad).
    muerto: Option<f32>,
    piloto: (Vec2, Vec2),
    polvo: Vec<(Vec2, Vec2, f32)>,
}

impl DaCar {
    fn nuevo() -> Self {
        let original = leer_original();
        let etapa = generar(&original, 1, rand::rand() as u64 + 1);
        let mut juego = Self {
            original,
            etapa,
            ruedas: [Vec2::ZERO; 2],
            antes: [Vec2::ZERO; 2],
            apoyo: [None; 2],
            giro_ruedas: 0.0,
            objetivo: 0.0,
            camara: Vec2::ZERO,
            vidas: VIDAS,
            score: 0,
            rotation: 0.,
            trick: None,
            reloj: 0.0,
            empezo: false,
            llegada: None,
            tiempo: 0.0,
            muerto: None,
            piloto: (Vec2::ZERO, Vec2::ZERO),
            polvo: Vec::new(),
        };
        juego.largar();
        juego
    }

    /// La moto vuelve a la línea de largada de la etapa.
    fn largar(&mut self) {
        let x0 = self.original.moto;
        for (i, x) in [x0 - EJE / 2.0, x0 + EJE / 2.0].into_iter().enumerate() {
            self.ruedas[i] = vec2(x, self.etapa.altura(x) - R);
        }
        self.antes = self.ruedas;
        self.rotation = 0.;
        self.trick = None;
        self.objetivo = 0.0;
        self.muerto = None;
        self.camara = vec2(x0 - 300.0, 0.0);
    }

    /// Centro de la moto, su eje (de la rueda trasera a la delantera) y su "arriba".
    fn cuerpo(&self) -> (Vec2, Vec2, Vec2) {
        let eje = (self.ruedas[1] - self.ruedas[0]).normalize();
        let arriba = vec2(eje.y, -eje.x);
        (
            (self.ruedas[0] + self.ruedas[1]) / 2.0 + arriba * 22.0,
            eje,
            arriba,
        )
    }

    fn cabeza(&self) -> Vec2 {
        let (centro, eje, arriba) = self.cuerpo();
        centro + arriba * 60.0 - eje * 2.0
    }

    /// Un paso de la moto (sin choques ni etapas): lo comparten el juego y las pruebas.
    fn mover(&mut self, gas: bool, inclinar: f32) {
        // Verlet: cada rueda sigue con su velocidad y cae.
        for i in 0..2 {
            let v = self.ruedas[i] - self.antes[i];
            self.antes[i] = self.ruedas[i];
            self.ruedas[i] += v + vec2(0.0, GRAVEDAD * DT * DT);
        }
        // Las ruedas giran a la velocidad ordenada: en el suelo la imponen con mucho agarre.
        self.objetivo = if gas {
            (self.objetivo + RAMPA * DT).min(VMAX)
        } else {
            (self.objetivo - BAJADA * DT).max(0.0)
        };
        for i in 0..2 {
            let Some(n) = self.apoyo[i] else { continue };
            let tangente = vec2(-n.y, n.x);
            let v = (self.ruedas[i] - self.antes[i]) / DT;
            if gas {
                let dv = (self.objetivo - v.dot(tangente)).clamp(-AGARRE * DT, AGARRE * DT);
                self.ruedas[i] += tangente * dv * DT;
            } else {
                // Rueda libre: rueda y se frena de a poco.
                self.antes[i] = self.ruedas[i] - (self.ruedas[i] - self.antes[i]) * 0.997;
            }
        }
        // Inclinar fija la velocidad de giro de la moto en ±200 °/s, como el SetAngularVelocity
        // del original.
        let (_, eje, arriba) = self.cuerpo();
        let vel = [0, 1].map(|i| self.ruedas[i] - self.antes[i]);
        if inclinar != 0.0 {
            let w = (vel[1] - vel[0]).dot(arriba) / (EJE * DT);
            let k = (inclinar * GIRO_MAX - w) * EJE * DT / 2.0;
            self.ruedas[1] += arriba * k;
            self.ruedas[0] -= arriba * k;
        }
        self.giro_ruedas += vel[0].dot(eje) / R;

        self.apoyo = [None; 2];
        for _ in 0..3 {
            let d = self.ruedas[1] - self.ruedas[0];
            let ajuste = d * (0.5 * (d.length() - EJE) / d.length());
            self.ruedas[0] += ajuste;
            self.ruedas[1] -= ajuste;
            for i in 0..2 {
                if let Some((p, n)) = self.etapa.apoyar(self.ruedas[i]) {
                    self.ruedas[i] = p;
                    self.apoyo[i] = Some(n);
                }
            }
        }
        // Con una rueda en el suelo, el chasis absorbe parte del giro (si no, cada aterrizaje
        // con una sola rueda la daría vuelta).
        if inclinar == 0.0 && self.apoyo.iter().any(Option::is_some) {
            let (_, _, arriba) = self.cuerpo();
            let vel = [0, 1].map(|i| self.ruedas[i] - self.antes[i]);
            let resto = (vel[1] - vel[0]).dot(arriba) * (1.0 - AMORTIGUA) / 2.0;
            self.antes[1] += arriba * resto;
            self.antes[0] -= arriba * resto;
        }
    }

    /// La cabeza toca el suelo o un cerro.
    fn golpe(&self) -> bool {
        let c = self.cabeza();
        c.y + 9.0 > self.etapa.altura(c.x)
    }

    fn velocidad(&self) -> Vec2 {
        (self.ruedas[0] + self.ruedas[1] - self.antes[0] - self.antes[1]) / 2.0 / DT
    }

    fn track_flip(&mut self, previous: Vec2, was_airborne: bool) {
        let airborne = self.apoyo == [None; 2];
        if airborne || was_airborne {
            // Screen y increases downwards. Clockwise rotates the front wheel down.
            // The signed angle between axes stays continuous across the ±π seam.
            let axis = self.ruedas[1] - self.ruedas[0];
            self.rotation += previous.perp_dot(axis).atan2(previous.dot(axis));
            if self.rotation.abs() >= TAU - 1e-5 {
                let (name, points) = if self.rotation > 0. {
                    ("FRONT FLIP", 2)
                } else {
                    ("BACKFLIP", 1)
                };
                self.rotation -= self.rotation.signum() * TAU;
                self.score += points;
                self.trick = Some((name, points, self.tiempo));
            }
        }
        if !airborne {
            self.rotation = 0.;
        }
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

        if let Some(t) = &mut self.muerto {
            *t += DT;
            let t = *t;
            // El piloto sale volando y rebota en la arena.
            let (mut p, mut v) = self.piloto;
            v.y += GRAVEDAD * 2.0 * DT;
            p += v * DT;
            let suelo = self.etapa.altura(p.x) - 14.0;
            if p.y > suelo {
                p.y = suelo;
                v *= vec2(0.6, -0.3);
            }
            self.piloto = (p, v);
            self.mover(false, 0.0);
            if t > 1.6 && self.vidas > 0 {
                // Como "Restart layout": la etapa vuelve a empezar y el reloj sigue.
                self.largar();
            }
            return;
        }

        let quiere_gas = e.arriba || e.a || e.b || e.puntero.is_some();
        if quiere_gas && self.llegada.is_none() {
            self.empezo = true;
        }
        if self.empezo && self.llegada.is_none() {
            self.reloj += DT;
        }
        // Pasada la meta la moto sigue sola, con lo que tenía.
        let gas = self.empezo && quiere_gas && self.llegada.is_none();
        let inclinar = if self.empezo && self.llegada.is_none() {
            e.izquierda as i32 as f32 - e.derecha as i32 as f32
        } else {
            0.0
        };
        if gas && self.objetivo < self.velocidad().x {
            self.objetivo = self.velocidad().x;
        }
        let previous = self.ruedas[1] - self.ruedas[0];
        let was_airborne = self.apoyo == [None; 2];
        self.mover(gas, inclinar);
        if self.empezo && self.llegada.is_none() {
            self.track_flip(previous, was_airborne);
            sostener("motor");
        }

        let (centro, _, _) = self.cuerpo();
        if gas && self.apoyo[0].is_some() && rand::gen_range(0, 4) == 0 {
            let v = vec2(rand::gen_range(-90.0, -30.0), rand::gen_range(-50.0, -10.0));
            self.polvo
                .push((self.ruedas[0] + vec2(-6.0, R - 6.0), v, 0.0));
        }
        // La cámara sigue a la moto; sube si la moto salta muy alto.
        let objetivo = vec2(centro.x - 300.0, (centro.y - 160.0).min(0.0));
        self.camara.x = objetivo.x;
        self.camara.y += (objetivo.y - self.camara.y) * 0.1;

        if let Some((t, _)) = &mut self.llegada {
            *t += DT;
            if *t > 2.5 {
                // Siguiente etapa: más larga y más dura, el reloj a cero.
                self.etapa = generar(
                    &self.original,
                    self.etapa.numero + 1,
                    rand::rand() as u64 + 1,
                );
                self.llegada = None;
                self.empezo = false;
                self.reloj = 0.0;
                self.largar();
            }
        } else if centro.x >= self.etapa.meta {
            sonar("meta");
            self.score += 1;
            self.llegada = Some((0.0, self.reloj));
        } else if self.golpe() {
            sonar("choque");
            self.vidas -= 1;
            self.muerto = Some(0.0);
            let (centro, _, arriba) = self.cuerpo();
            self.piloto = (centro + arriba * 30.0, self.velocidad() + vec2(0.0, -350.0));
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        self.race(l, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        self.race(l, view);
    }

    fn puntos(&self) -> u32 {
        self.score
    }

    fn terminado(&self) -> bool {
        self.vidas == 0 && self.muerto.is_some_and(|t| t > 1.5)
    }
}

impl DaCar {
    fn race_camera(&self, view: Rect) -> Vec2 {
        if view == WIDE {
            return self.camara;
        }
        // Keep the wheels clear of both thumbs. Show more of the road ahead
        // without moving the bike's physics or cropping the launch ramps.
        let lead = self.camara.x + 300. - view.w * 0.25;
        vec2(lead, self.camara.y + self.original.suelo - view.h * 0.675)
    }

    fn race(&self, l: &Lienzo, view: Rect) {
        let cam = self.race_camera(view);
        let suelo = self.original.suelo - cam.y;
        l.scenery.rally(self.camara, view, suelo + self.camara.y);
        self.road(l, view, cam, suelo);

        // La meta: el arco con su cartel.
        let meta = vec2(self.etapa.meta - cam.x, suelo);
        if (-200.0..view.w + 200.0).contains(&meta.x) {
            l.sprite(ARCO, meta - vec2(0.0, 135.0), 300.0);
            for sign in [-1., 1.] {
                l.sprite_ex(
                    10,
                    meta + vec2(104. * sign, -258.),
                    76.,
                    0.,
                    sign < 0.,
                    WHITE,
                );
            }
            l.display("FINISH", meta - vec2(0.0, 212.0), 22., 127., crate::ui::INK);
        }

        for (p, _, t) in &self.polvo {
            let c = Color::new(1.0, 1.0, 1.0, 0.8 - t);
            l.sprite_ex(
                if *t < 0.18 { POLVO } else { DUST_CLOUD },
                *p - cam,
                22.0 + t * 50.0,
                *t,
                false,
                c,
            );
        }
        let (centro, eje, arriba) = self.cuerpo();
        let angulo = eje.y.atan2(eje.x);
        for rueda in self.ruedas {
            // Match the tire tread to the collision circle through every rotation.
            let diameter = 2. * R * (127. / 122.);
            l.sprite_ex(RUEDA, rueda - cam, diameter, self.giro_ruedas, false, WHITE);
        }
        l.sprite_ex(MOTO, centro - cam + arriba * 2., 108., angulo, false, WHITE);
        let (pose, offset) = if angulo < -0.36 {
            (LEAN_BACK, -4.)
        } else if self.objetivo > 160. || angulo > 0.3 {
            (TUCK, 0.)
        } else {
            (PILOTO, -6.)
        };
        match self.muerto {
            None => l.sprite_ex(
                pose,
                centro + arriba * 21. + eje * offset - cam,
                89.,
                angulo,
                false,
                WHITE,
            ),
            Some(t) => l.sprite_ex(
                CAIDO,
                self.piloto.0 - cam,
                86.0,
                angulo + t * 9.0,
                false,
                WHITE,
            ),
        }

        self.instruments(l, view, centro.x);
    }

    // Use the suspension's actual ground samples. Both the texture and the
    // illuminated lip share vertices, so they stay joined on steep slopes.
    fn road(&self, l: &Lienzo, view: Rect, cam: Vec2, floor: f32) {
        use macroquad::models::{Mesh, Vertex, draw_mesh};
        let (texture, src) = l.material(Tile::Canyon);
        let first = (cam.x / PASO).floor() as i32;
        let count = (view.w / PASO).ceil() as usize + 2;
        let mut mesh = Mesh {
            texture: Some(texture.clone()),
            vertices: Vec::with_capacity(count * 2),
            indices: Vec::with_capacity((count - 1) * 6),
        };
        let mut lip = Vec::with_capacity(count);
        for i in 0..count {
            let world = (first + i as i32) as f32 * PASO;
            let x = world - cam.x;
            let y = self.etapa.altura(world) - cam.y;
            lip.push(y);
            let u = 1. - (world.rem_euclid(960.) / 480. - 1.).abs();
            for py in [y, floor + 14.] {
                let v = 1. - (floor + 14. - py) / 330.;
                let uv = (src.point() + src.size() * vec2(u, v.max(0.))) / texture.size();
                mesh.vertices.push(Vertex::new2(vec3(x, py, 0.), uv, WHITE));
            }
            if i > 0 {
                let k = i as u16 * 2;
                mesh.indices.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
            }
        }
        draw_mesh(&mesh);
        mesh.texture = None;
        for (top, bottom, color) in [
            (-4., 3., Color::from_hex(0x421e3d)),
            (-2.5, 0.5, Color::from_hex(0xffdc84)),
        ] {
            for (pair, y) in mesh.vertices.as_chunks_mut::<2>().0.iter_mut().zip(&lip) {
                for (vertex, dy) in pair.iter_mut().zip([top, bottom]) {
                    vertex.position.y = y + dy;
                    vertex.color = color.into();
                }
            }
            draw_mesh(&mesh);
        }
        let start = -cam.x.max(0.);
        l.surface_in(
            Rect::new(start, floor + 13., view.w - start, view.h),
            3,
            view,
        );
        if view != WIDE {
            // Fade the strata under the thumb controls.
            let h = (view.h - floor).max(0.) / 32.;
            for i in 1..32 {
                draw_rectangle(
                    0.,
                    floor + i as f32 * h,
                    view.w,
                    h,
                    Color::new(0.12, 0.05, 0.2, i as f32 * 0.021),
                );
            }
        }
    }

    fn instruments(&self, l: &Lienzo, view: Rect, x: f32) {
        use crate::ui::{AMBER, CREAM, INK, badge_at, rounded};
        let phone = view != WIDE;
        let center = if phone {
            vec2(view.w * 0.5, view.h * 0.136)
        } else {
            vec2(354., 30.)
        };
        let w = if phone { view.w.min(680.) - 44. } else { 460. };
        let at = |u: f32| center + vec2(w * (u - 0.5), 0.);
        let size = if phone { 25. } else { 19. };
        if phone {
            let panel = Rect::new(center.x - w * 0.5, center.y - 26., w, 52.);
            rounded(crate::ui::grow(panel, 2.), 28., CREAM);
            rounded(panel, 26., INK);
        } else {
            badge_at(center, w);
        }
        l.display(
            &format!("STAGE {}", self.etapa.numero),
            at(0.14),
            size,
            w * 0.24,
            AMBER,
        );
        for i in 0..self.vidas {
            l.sprite(
                HELMET,
                at(0.337) + vec2((i as f32 - 1.) * 1.33 * size, 0.),
                1.3 * size,
            );
        }
        let elapsed = self.reloj as u32;
        l.display(
            &format!("{:02}:{:02}", elapsed / 60, elapsed % 60),
            at(0.535),
            size,
            w * 0.175,
            CREAM,
        );
        let start = at(0.655);
        let length = w * 0.30;
        let progress =
            ((x - self.original.moto) / (self.etapa.meta - self.original.moto)).clamp(0., 1.);
        rounded(
            Rect::new(start.x, start.y - 4., length, 8.),
            4.,
            Color::from_hex(0x415373),
        );
        draw_rectangle(start.x, start.y - 3., length * progress, 6., AMBER);
        draw_circle(start.x + length * progress, start.y, 6., CREAM);

        if let Some((name, points, when)) = self.trick
            && self.tiempo - when < 1.25
            && self.llegada.is_none()
        {
            let p = if phone {
                center + vec2(0., 67.)
            } else {
                vec2(734., 30.)
            };
            let w = if phone { 306. } else { 236. };
            badge_at(p, w);
            l.display(&format!("{name} +{points}"), p, size, w - 24., AMBER);
        }
        if self.muerto.is_some() || (self.empezo && self.llegada.is_none()) {
            return;
        }
        // The bike can cross the finish high above the track. Keep the
        // result beside its flight path, including on short phone screens.
        let (x, width) = if self.llegada.is_some() {
            (view.w * 0.70, (view.w * 0.54).min(490.))
        } else {
            (view.w * 0.5, if phone { 548. } else { 490. })
        };
        let pos = vec2(x, if phone { view.h * 0.302 } else { 131. });
        let panel = Rect::new(pos.x - width / 2., pos.y - 57., width, 145.);
        rounded(crate::ui::grow(panel, 3.), 20., INK);
        rounded(crate::ui::grow(panel, 1.5), 18.5, CREAM);
        rounded(panel, 17., INK);
        let stage = self.etapa.numero;
        let (title, hint) = if let Some((_, time)) = self.llegada {
            let ticks = (time * 100.).round() as u32;
            (
                format!("STAGE {stage} CLEAR"),
                format!(
                    "Time  {:02}:{:02}.{:02}",
                    ticks / 6000,
                    ticks / 100 % 60,
                    ticks % 100
                ),
            )
        } else {
            (
                format!("STAGE {stage}"),
                if phone {
                    "Hold GAS to ride    Use arrows to lean"
                } else {
                    "Hold to accelerate    Use arrows to lean"
                }
                .to_owned(),
            )
        };
        // Checkered end caps frame the stage title without covering the track.
        for side in [-1., 1.] {
            for row in 0..3 {
                for col in 0..3 {
                    if (row + col) % 2 == 0 {
                        let dx = width * 0.5 - 44. + col as f32 * 9.;
                        draw_rectangle(
                            pos.x + side * dx + row as f32 * 1.5 - 5.,
                            pos.y - 32. + 9. * row as f32,
                            9.,
                            9.,
                            CREAM,
                        );
                    }
                }
            }
        }
        l.display(&title, pos - vec2(0., 18.), 42., width - 122., AMBER);
        l.fit(
            &hint,
            pos + vec2(0., 22.),
            if phone { 28 } else { 23 },
            width - 35.,
            CREAM,
        );
        let rewards = if self.llegada.is_some() {
            format!("Finish +1    Total {}", self.score)
        } else {
            "Finish +1    Backflip +1    Front flip +2".to_owned()
        };
        l.fit(
            &rewards,
            pos + vec2(0., 59.),
            if phone { 24 } else { 20 },
            width - 34.,
            AMBER,
        );
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn full_airborne_turns_score_once_in_the_actual_direction() {
        for (left, reward) in [(true, 1), (false, 2)] {
            let mut j = DaCar::nuevo();
            // Give the real suspension enough airtime to complete two turns.
            for wheel in &mut j.ruedas {
                wheel.y -= 5000.;
            }
            j.antes = j.ruedas;
            let input = Entrada {
                arriba: true,
                izquierda: left,
                derecha: !left,
                ..Default::default()
            };
            for frame in 1..=222 {
                j.paso(&input);
                match frame {
                    100 => assert_eq!(j.puntos(), 0),
                    115 | 205 => assert_eq!(j.puntos(), reward),
                    222 => assert_eq!(j.puntos(), 2 * reward),
                    _ => {}
                }
            }
            j.largar();
            assert_eq!(j.puntos(), 2 * reward);
            assert!(j.trick.is_none() && j.rotation == 0.);
        }
    }

    #[test]
    fn changing_direction_and_separate_partial_jumps_do_not_score() {
        let mut j = DaCar::nuevo();
        let rotate = |j: &mut DaCar, angle: f32| {
            let axis = j.ruedas[1] - j.ruedas[0];
            j.ruedas[1] = j.ruedas[0] + Vec2::from_angle(angle).rotate(axis);
            j.track_flip(axis, true);
        };
        for sign in [1., -1., 1.] {
            for _ in 0..9 {
                rotate(&mut j, sign * PI / 6.);
            }
        }
        j.apoyo[0] = Some(-Vec2::Y);
        rotate(&mut j, 0.);
        j.apoyo = [None; 2];
        for _ in 0..9 {
            rotate(&mut j, PI / 6.);
        }
        assert_eq!(j.puntos(), 0);
    }

    #[test]
    fn crossing_the_finish_adds_one_once_and_carries_points_to_the_next_stage() {
        let mut j = DaCar::nuevo();
        j.score = 2;
        for wheel in &mut j.ruedas {
            wheel.x += j.etapa.meta - j.original.moto + 1.;
        }
        j.antes = j.ruedas;
        for _ in 0..165 {
            j.paso(&Entrada::default());
            assert_eq!(j.puntos(), 3);
        }
        assert_eq!(j.etapa.numero, 2);
        assert!(j.llegada.is_none());
    }

    #[test]
    fn la_carrera_original_se_lee_entera() {
        let o = leer_original();
        assert_eq!(o.spawns.len(), 3);
        assert_eq!(o.cerros.len(), 4);
        assert!(o.cerros.iter().all(|c| c.len() >= 5));
        assert_eq!((o.distancia, o.fin, o.meta), (720.0, 12000.0, 13200.0));
        assert!(o.moto < o.spawns[0] && o.suelo == 470.0);
        // La primera etapa usa esa meta y solo esos cerros, sin escalar ni dar vuelta.
        let e = generar(&o, 1, 7);
        assert_eq!(e.meta, o.meta);
        assert!(!e.cerros.is_empty());
        assert!(e.cerros.iter().all(|c| c.escala == 1.0 && !c.espejo));
        // Los cerros salen detrás de las marcas, por delante de la largada y antes de la meta.
        assert!(
            e.cerros
                .iter()
                .all(|c| c.x > o.spawns[0] + 2.0 * o.distancia - 1.0)
        );
        assert!(e.cerros.iter().all(|c| c.x < o.fin + 2.0 * o.distancia));
    }

    /// Un piloto automático: siempre acelera e inclina la moto hacia la pendiente que tiene
    /// debajo (en el aire, la de donde va a caer). Dice si llegó a la meta.
    fn correr(j: &mut DaCar, segundos: f32) -> bool {
        j.empezo = true;
        for _ in 0..(segundos / DT) as u32 {
            let (centro, eje, _) = j.cuerpo();
            // En el aire mira dónde va a caer; en el suelo, lo que tiene debajo.
            let v = j.velocidad();
            let x = if j.apoyo.iter().any(Option::is_some) {
                centro.x
            } else {
                centro.x + v.x * 0.25
            };
            let pendiente = (j.etapa.altura(x + 30.0) - j.etapa.altura(x - 30.0)) / 60.0;
            let error = eje.y.atan2(eje.x) - pendiente.atan();
            // Cuánto gira la moto hacia arriba (como en DaCar::mover), para no pasarse.
            let arriba = vec2(eje.y, -eje.x);
            let vel = [0, 1].map(|i| j.ruedas[i] - j.antes[i]);
            let w = (vel[1] - vel[0]).dot(arriba) / (EJE * DT);
            let s = error * 3.0 - w * 0.6;
            let inclinar = if s > 0.2 {
                1.0
            } else if s < -0.2 {
                -1.0
            } else {
                0.0
            };
            let e = Entrada {
                arriba: true,
                izquierda: inclinar > 0.0,
                derecha: inclinar < 0.0,
                ..Default::default()
            };
            j.paso(&e);
            if j.muerto.is_some() {
                return false;
            }
            if j.llegada.is_some() {
                return true;
            }
        }
        false
    }

    #[test]
    fn las_etapas_crecen_y_se_pueden_correr() {
        let o = leer_original();
        let mut antes = generar(&o, 1, 1);
        for n in 2..=50 {
            let e = generar(&o, n, n as u64 * 7919);
            let (largo, juntos, marcas, escala, _) = dificultad(n);
            let (l0, j0, m0, e0, _) = dificultad(n - 1);
            assert!(largo >= l0 && juntos <= j0 && marcas >= m0 && escala >= e0);
            assert!(e.meta >= antes.meta);
            // Dentro de la pantalla y nunca más que el cerro más grande, escalado.
            let alto = o.suelo - o.cerros[3].iter().map(|p| p.y).fold(o.suelo, f32::min);
            let mas_alto = e.alturas.iter().map(|y| o.suelo - y).fold(0.0, f32::max);
            assert!(mas_alto <= alto * 1.3 + 0.5, "etapa {n}");
            assert!(e.alturas.iter().all(|y| (200.0..=o.suelo).contains(y)));
            // Ninguna cara más parada de lo que la moto puede subir.
            let pendiente = e.alturas.windows(2).map(|w| (w[1] - w[0]).abs() / PASO);
            assert!(
                pendiente.fold(0.0, f32::max) <= PENDIENTE_MAX + 1e-3,
                "etapa {n}"
            );
            antes = e;
        }
        // Un piloto automático termina casi todas: tres largadas de la carrera original y veinte etapas generadas, de la 4 a la 61.
        let carreras = [(1, 3), (1, 5), (1, 8)]
            .into_iter()
            .chain((1..=20).map(|k| (1 + k * 3, 11 + k as u64 * 7)));
        let (mut ganadas, mut total) = (0, 0);
        for (n, semilla) in carreras {
            let mut j = DaCar::nuevo();
            j.etapa = generar(&o, n, semilla);
            j.largar();
            ganadas += correr(&mut j, 200.0) as u32;
            total += 1;
        }
        assert!(
            ganadas + 2 >= total,
            "el piloto automático solo terminó {ganadas} de {total}"
        );
    }

    #[test]
    fn un_cabezazo_cuesta_una_vida_y_vuelve_a_largar() {
        let mut j = DaCar::nuevo();
        // Inclinada hacia atrás sin parar, la moto termina dándose vuelta.
        let e = Entrada {
            arriba: true,
            izquierda: true,
            ..Default::default()
        };
        for _ in 0..(10.0 / DT) as u32 {
            j.paso(&e);
            if j.muerto.is_some() {
                break;
            }
        }
        assert_eq!(j.vidas, VIDAS - 1);
        let reloj = j.reloj;
        for _ in 0..(2.0 / DT) as u32 {
            j.paso(&Entrada::default());
        }
        assert!(j.muerto.is_none() && j.reloj >= reloj && !j.terminado());
        assert_eq!(j.puntos(), 0);
        assert!((j.cuerpo().0.x - j.original.moto).abs() < 5.0);
    }
}
