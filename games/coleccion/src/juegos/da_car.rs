// Da Car (2015): un rally Dakar en moto. La primera etapa es la carrera original ("InGame" de
// data.js, en niveles/da-car.txt): la meta a la misma distancia, los mismos cuatro cerros que
// salen al azar delante de la moto con las reglas del grupo "Spawn" y el reloj que sigue corriendo
// aunque te caigas. Si el piloto se golpea la cabeza, pierde una vida y la etapa vuelve a empezar.
// Después vienen las etapas 2, 3... con las mismas reglas: más largas, con los spawns más juntos,
// más marcas de spawn y cerros más grandes o dados vuelta. Un punto por etapa terminada.

use std::f32::consts::PI;

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{
    ALTO, ANCHO, Azar, DT, Entrada, Ficha, Lienzo, Minijuego, Tile, sonar, sostener,
};

pub const FICHA: Ficha = Ficha {
    slug: "da-car",
    titulo: "Da Car",
    artwork: (1, 3),
    unit: "stages",
    hint: "Hold Space for gas    Tilt with the arrow keys",
    touch_hint: "Hold B for gas    Tilt with the pad",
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
    terminadas: u32,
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
            terminadas: 0,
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
        self.mover(gas, inclinar);
        if self.empezo && self.muerto.is_none() && self.llegada.is_none() {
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
            self.terminadas += 1;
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
        l.landscape(self.camara.x);
        draw_rectangle(0., 0., ANCHO, ALTO, Color::new(0.65, 0.75, 1., 0.17));
        let cam = self.camara;
        let suelo = self.original.suelo - cam.y;
        let borde = Color::from_hex(0x421e3d);
        let paso = 6.0;
        for k in 0..(ANCHO / paso) as i32 + 1 {
            let x = k as f32 * paso;
            let (y0, y1) = (
                self.etapa.altura(cam.x + x) - cam.y,
                self.etapa.altura(cam.x + x + paso) - cam.y,
            );
            let (a, b) = (vec2(x, y0), vec2(x + paso, y1));
            // Slice the same rock texture along the actual suspension path.
            if y0.min(y1) < suelo {
                let top = y0.min(y1);
                let start = -cam.x.max(0.);
                l.tile_in(
                    Rect::new(start, suelo - ALTO, ANCHO - start, ALTO),
                    Tile::Canyon,
                    Rect::new(x, top, paso, suelo - top),
                );
                draw_line(a.x, a.y, b.x, b.y, 6., borde);
                draw_line(a.x, a.y - 1., b.x, b.y - 1., 3., Color::from_hex(0xffdc84));
            }
        }
        l.tile(
            Rect::new(-cam.x.max(0.), suelo, ANCHO + cam.x.max(0.), 14.),
            Tile::Canyon,
        );
        draw_line(0., suelo, ANCHO, suelo, 3., Color::from_hex(0xffdc84));
        l.surface(
            Rect::new(-cam.x.max(0.), suelo + 12., ANCHO + cam.x.max(0.), ALTO),
            3,
        );

        // La meta: el arco con su cartel.
        let meta = vec2(self.etapa.meta - cam.x, suelo);
        if (-200.0..ANCHO + 200.0).contains(&meta.x) {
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
            l.texto("FINISH", meta - vec2(0.0, 219.0), 26.0, crate::ui::INK);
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

        crate::ui::badge(124., 412.);
        l.texto(
            &format!("STAGE {}", self.etapa.numero),
            vec2(186., 30.),
            19.,
            WHITE,
        );
        for i in 0..self.vidas {
            l.sprite(HELMET, vec2(248. + i as f32 * 25., 30.), 25.);
        }
        l.texto(
            &format!("{}s", self.reloj as u32),
            vec2(346., 30.),
            20.,
            WHITE,
        );
        let (x0, largo) = (397., 115.);
        draw_rectangle(x0, 27.0, largo, 6.0, WHITE);
        let avance = ((centro.x - self.original.moto) / (self.etapa.meta - self.original.moto))
            .clamp(0.0, 1.0);
        draw_rectangle(x0 + avance * largo - 6.0, 24.0, 12.0, 12.0, YELLOW);

        if !self.empezo && self.muerto.is_none() {
            l.texto("Hold to accelerate", vec2(ANCHO / 2.0, 220.0), 30.0, BLACK);
        }
        if let Some((_, t)) = self.llegada {
            l.texto(
                &format!("STAGE {} COMPLETE!", self.etapa.numero),
                vec2(ANCHO / 2.0, 150.0),
                36.0,
                BLACK,
            );
            l.texto(
                &format!("Your time: {} seconds.", t as u32),
                vec2(ANCHO / 2.0, 196.0),
                26.0,
                BLACK,
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.terminadas
    }

    fn terminado(&self) -> bool {
        self.vidas == 0 && self.muerto.is_some_and(|t| t > 1.5)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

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
        assert!((j.cuerpo().0.x - j.original.moto).abs() < 5.0);
    }
}
