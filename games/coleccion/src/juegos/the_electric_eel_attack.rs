// The Electric Eel Attack (2011): Yerko camina, salta y dispara con la energía de las pilas mientras
// lo atacan anguilas eléctricas: los hunters patrullan y cada tanto se electrifican (y con ellos
// algunas plataformas), y los kamikazes suben electrificados desde sus tubos. Se las pisa o se les
// dispara; en cada nivel hay que juntar los tres mapas para que se abra el vórtice de salida.
//
// La partida empieza con los cuatro niveles del original, con su mismo trazado (leído de los mapas
// XML por tools/niveles/the-electric-eel-attack.py) y sus reglas: los portales del subterráneo, el
// bloque que se empuja, la torre de plataformas electrificadas, la máquina que quema los barriles y
// el cañón que sigue a Yerko con la mira. Después vienen niveles nuevos armados con tramos de los
// originales (algunos en espejo), con más anguilas y más rápidas a medida que se avanza. La física
// es la del motor original, por pasos de 1/60 s, así que los saltos alcanzan lo mismo que allá.
// Como en el original, morir reinicia el nivel; aquí hay tres vidas.

use std::collections::VecDeque;
use std::f32::consts::PI;

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{
    ALTO, ANCHO, Azar, DT, Entrada, Ficha, Ledge, Lienzo, Minijuego, Tile, WIDE, planted_step,
    sonar, support_at,
};

pub const FICHA: Ficha = Ficha {
    slug: "the-electric-eel-attack",
    titulo: "The Electric Eel Attack",
    artwork: (0, 2),
    unit: "pts",
    hint: "X to jump    Z to shoot    Find all three maps",
    touch_hint: "B to jump    A to shoot    Find all three maps",
    anio: 2011,
    ayuda: "Jump with X, fire with Z and collect three maps.",
    color: Color::new(0.2, 0.45, 0.75, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Horizontal,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "JUMP",
            },
            Boton {
                letra: "A",
                etiqueta: "SHOOT",
            },
        ],
        start: None,
        zonas: &[],
    },
    outlined: &[0, 1, QUIETO, SALTA, ELECTROCUTADO, PILA, MAPA, 16, 17],
    atlas: include_bytes!("../../assets/the-electric-eel-attack.png"),
    nuevo: || Box::new(ElectricEel::nuevo()),
};

const NIVELES: &str = include_str!("../../niveles/the-electric-eel-attack.txt");

// Sprite slots in assets/the-electric-eel-attack.png.
const RUN: [usize; 4] = [0, 16, 1, 17];
const QUIETO: usize = 2;
const SALTA: usize = 3;
const ELECTROCUTADO: usize = 4;
const SWIM: [usize; 4] = [5, 6, 8, 9];
const CHARGED: [usize; 4] = [7, 18, 19, 20];

fn eel_frame(time: f32, charged: bool) -> usize {
    let cycle = if charged { CHARGED } else { SWIM };
    cycle[(time * 10.) as usize % cycle.len()]
}

const PILA: usize = 10;
const MAPA: usize = 11;
const VORTICE: usize = 12;
const ARBUSTO: usize = 13;
const NUBE: usize = 14;
const PAJARO: usize = 21;
const MACHINE: usize = 24;

/// Los niveles están en píxeles del original (640x480): se ven 480 de alto en los 540 de la colección.
const ESCALA: f32 = ALTO / 480.0;
const VISTA: Vec2 = vec2(ANCHO / ESCALA, 480.0);
const T_HEROE: Vec2 = vec2(40.0, 40.0);
const T_HUNTER: Vec2 = vec2(40.0, 30.0);
const T_KAMIKAZE: Vec2 = vec2(20.0, 40.0);
const T_MAPA: Vec2 = vec2(30.0, 30.0);
const T_PILA: Vec2 = vec2(16.0, 20.0);
const T_BALA: Vec2 = vec2(22.0, 6.0);
const T_PAJARO: Vec2 = vec2(20.0, 9.0);
const ORIGINALES: u32 = 4;
const VIDAS: u32 = 3;
/// Segundos del fundido a negro (Nivel.cortina) y de la muerte entera.
const FUNDIDO: f32 = 0.85;
const MUERTE: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Choque {
    Superior,
    Lateral,
    Total,
    Inferior,
    Ninguno,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Tema {
    #[default]
    Campo,
    Cueva,
    Ciudad,
    Fabrica,
}

#[derive(Clone, Copy, Debug, Default)]
struct Caja {
    empuja: bool,
    fuerza: f32,
    izq: bool,
    der: bool,
}

#[derive(Clone, Debug)]
struct Solido {
    nombre: String,
    r: Rect,
    choque: Choque,
    /// Va y vuelve en X entre x0 y x1 a v px por paso.
    mueve: Option<(f32, f32, f32)>,
    ida: bool,
    /// Se electrifica con este hunter.
    electrica: Option<usize>,
    caja: Option<Caja>,
    barril: bool,
}

fn solido(nombre: &str, r: Rect, choque: Choque) -> Solido {
    Solido {
        nombre: nombre.to_owned(),
        r,
        choque,
        mueve: None,
        ida: true,
        electrica: None,
        caja: None,
        barril: false,
    }
}

#[derive(Clone, Debug)]
struct Hunter {
    pos: Vec2,
    cuerpo: Rect,
    v: f32,
    tramo: (f32, f32),
    ida: bool,
    gravedad: bool,
    espejo: bool,
    fuerza: f32,
    /// El azul del original: baja uno por paso y entre 150 y 100 la anguila está electrificada.
    fase: u8,
    activo: bool,
    muerto: bool,
    /// Dónde y a los cuántos segundos vuelve, y la zona donde se da por caído.
    reaparece: Option<(Vec2, f32, Option<Rect>)>,
    espera: f32,
}

impl Hunter {
    fn electrico(&self) -> bool {
        self.activo && !self.muerto && (101..150).contains(&self.fase)
    }
}

#[derive(Clone, Debug)]
struct Kamikaze {
    pos: Vec2,
    v: f32,
    y0: f32,
    y1: f32,
    /// Baja (inofensivo, de cabeza); al subir está electrificado.
    baja: bool,
    activo: bool,
    muerto: bool,
}

#[derive(Clone, Debug)]
struct Pajaro {
    pos: Vec2,
    v: f32,
    y_destino: f32,
    vuela: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TipoDecor {
    Montana,
    Arbusto,
    Edificio,
}

#[derive(Clone, Debug)]
struct Decor {
    tipo: TipoDecor,
    r: Rect,
    lejos: bool,
    tinte: Color,
}

#[derive(Clone, Debug)]
struct Canon {
    pos: Vec2,
    mira: Vec2,
    artillero: usize,
    bola: Option<Vec2>,
    /// Solo apunta mientras Yerko está aquí (en los niveles generados, la sala del cañón).
    zona: Option<Rect>,
}

#[derive(Clone, Debug, Default)]
struct Nivel {
    numero: u32,
    tema: Tema,
    camara: Rect,
    heroe: Vec2,
    solidos: Vec<Solido>,
    hunters: Vec<Hunter>,
    kamikazes: Vec<Kamikaze>,
    mapas: Vec<Vec2>,
    pilas: Vec<Vec2>,
    vortice: Vec2,
    pajaros: Vec<Pajaro>,
    fachadas: Vec<Rect>,
    decor: Vec<Decor>,
    portales: Vec<(Rect, Vec2)>,
    maquina: Option<Rect>,
    canon: Option<Canon>,
}

/// Un tramo de un nivel original que se cruza por el suelo; `abre` acorta muros por abajo.
#[derive(Clone, Debug)]
struct Pieza {
    nivel: usize,
    x0: f32,
    x1: f32,
    dy: f32,
    abre: Vec<(String, f32)>,
}

fn rect2(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Lee games/coleccion/niveles/the-electric-eel-attack.txt.
fn leer(texto: &str) -> (Vec<Nivel>, Vec<Pieza>) {
    let mut niveles: Vec<Nivel> = Vec::new();
    let mut piezas = Vec::new();
    // Los hunters del nivel en curso, para los enlaces por nombre.
    let mut nombres: Vec<String> = Vec::new();
    for linea in texto.lines().map(str::trim) {
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = linea.split_whitespace().collect();
        let f = |i: usize| -> f32 {
            c[i].parse()
                .unwrap_or_else(|_| panic!("número {i} en {linea:?}"))
        };
        let v2 = |i: usize| vec2(f(i), f(i + 1));
        let r4 = |i: usize| Rect::new(f(i), f(i + 1), f(i + 2), f(i + 3));
        if c[0] == "nivel" {
            let tema = match c[2] {
                "campo" => Tema::Campo,
                "cueva" => Tema::Cueva,
                "ciudad" => Tema::Ciudad,
                _ => Tema::Fabrica,
            };
            nombres.clear();
            niveles.push(Nivel {
                numero: f(1) as u32,
                tema,
                camara: rect2(f(3), f(4), f(5), f(6)),
                ..Default::default()
            });
            continue;
        }
        if c[0] == "pieza" {
            piezas.push(Pieza {
                nivel: f(1) as usize,
                x0: f(2),
                x1: f(3),
                dy: f(4),
                abre: c[5..]
                    .chunks(3)
                    .map(|a| (a[1].to_owned(), a[2].parse().expect("abre")))
                    .collect(),
            });
            continue;
        }
        let n = niveles.last_mut().expect("objeto antes de `nivel`");
        let indice = |nombre: &str| {
            nombres
                .iter()
                .position(|x| x == nombre)
                .unwrap_or_else(|| panic!("no hay {nombre:?} antes de {linea:?}"))
        };
        match c[0] {
            "heroe" => n.heroe = v2(1),
            "solido" | "caja" | "barril" => {
                let choque = match c.get(6).copied() {
                    Some("S") => Choque::Superior,
                    Some("L") => Choque::Lateral,
                    Some("T") => Choque::Total,
                    Some("I") => Choque::Inferior,
                    _ => Choque::Superior,
                };
                let mut s = solido(c[1], r4(2), choque);
                s.barril = c[0] == "barril";
                if c[0] == "caja" {
                    s.caja = Some(Caja {
                        empuja: c.contains(&"empuja"),
                        ..Default::default()
                    });
                }
                if let Some(i) = c.iter().position(|x| *x == "mueve") {
                    s.mueve = Some((f(i + 1), f(i + 2), f(i + 3)));
                }
                if let Some(i) = c.iter().position(|x| *x == "electrica") {
                    s.electrica = Some(indice(c[i + 1]));
                }
                n.solidos.push(s);
            }
            "hunter" => {
                nombres.push(c[1].to_owned());
                let pos = v2(2);
                n.hunters.push(Hunter {
                    pos,
                    cuerpo: cuerpo(pos, T_HUNTER),
                    v: f(4),
                    tramo: (f(5), f(6)),
                    ida: true,
                    gravedad: c[7] == "1",
                    espejo: c[8] == "1",
                    fuerza: 0.0,
                    fase: 255,
                    activo: true,
                    muerto: false,
                    reaparece: None,
                    espera: 0.0,
                });
            }
            "reaparece" => {
                let i = indice(c[1]);
                let zona = (c.len() > 5).then(|| rect2(f(5), f(6), f(7), f(8)));
                n.hunters[i].reaparece = Some((v2(2), f(4), zona));
            }
            "kamikaze" => n.kamikazes.push(Kamikaze {
                pos: v2(2),
                v: f(4),
                y0: f(5),
                y1: f(6),
                baja: true,
                activo: true,
                muerto: false,
            }),
            "mapa" => n.mapas.push(v2(1)),
            "pila" => n.pilas.push(v2(1)),
            "vortice" => n.vortice = v2(1),
            "pajaro" => n.pajaros.push(Pajaro {
                pos: v2(1),
                v: f(3),
                y_destino: f(4),
                vuela: false,
            }),
            "fachada" => n.fachadas.push(r4(1)),
            "decor" => n.decor.push(Decor {
                tipo: match c[1] {
                    "montaña" => TipoDecor::Montana,
                    "edificio" => TipoDecor::Edificio,
                    _ => TipoDecor::Arbusto,
                },
                r: r4(2),
                lejos: f(6) > 0.0,
                tinte: Color::from_hex(u32::from_str_radix(c[7], 16).expect("tinte")),
            }),
            "portal" => n.portales.push((rect2(f(1), f(2), f(3), f(4)), v2(5))),
            "maquina" => n.maquina = Some(r4(1)),
            "canon" => {
                n.canon = Some(Canon {
                    pos: v2(1),
                    mira: v2(3),
                    artillero: indice(c[5]),
                    bola: None,
                    zona: None,
                })
            }
            otro => panic!("objeto desconocido {otro:?}"),
        }
    }
    (niveles, piezas)
}

fn cuerpo(p: Vec2, t: Vec2) -> Rect {
    Rect::new(p.x.trunc(), p.y.trunc(), t.x, t.y)
}

/// Rectangle.Intersects de XNA: los bordes que se tocan no cuentan.
fn cruza(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

fn dentro(z: Rect, p: Vec2) -> bool {
    p.x > z.x && p.x < z.right() && p.y > z.y && p.y < z.bottom()
}

/// MathHelper.Clamp: primero el máximo, después el mínimo.
fn limitar(v: f32, min: f32, max: f32) -> f32 {
    v.min(max).max(min)
}

/// Nivel.angulo.
fn angulo(a: Vec2, b: Vec2) -> f32 {
    (a.y - b.y).atan2(a.x - b.x)
}

/// Objeto.mover: va y vuelve entre `a` y `b`.
fn ir(v: &mut f32, ida: &mut bool, (a, b): (f32, f32), paso: f32) {
    if *ida {
        *v += paso;
        if *v > b {
            *ida = false;
        }
    } else {
        *v -= paso;
        if *v < a {
            *ida = true;
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
struct Toques {
    izq: bool,
    der: bool,
    sobre: bool,
    techo: bool,
}

/// Fisica.aplicarFisicas: gravedad y choques del cuerpo `a` (el del paso anterior) contra los
/// sólidos; corrige `pos`. Como en el original la gravedad empuja siempre y el choque devuelve.
fn fisica(
    pos: &mut Vec2,
    a: Rect,
    fuerza: &mut f32,
    v: f32,
    solidos: &[Solido],
    yo: Option<usize>,
) -> Toques {
    pos.y += *fuerza;
    if *fuerza < 8.0 {
        *fuerza += 0.5;
    }
    let mut t = Toques::default();
    for (j, s) in solidos.iter().enumerate() {
        let b = s.r;
        if Some(j) == yo || s.choque == Choque::Ninguno || !cruza(a, b) {
            continue;
        }
        let lado = a.bottom() > b.top() && a.top() < b.bottom();
        if matches!(s.choque, Choque::Lateral | Choque::Total) {
            if a.left() + v + 1.0 > b.right() && lado {
                pos.x = limitar(pos.x, b.right() - v, a.right() + v);
                t.izq = true;
            }
            if a.right() - (v + 1.0) < b.left() && lado {
                pos.x = limitar(pos.x, a.left() - v, b.left() - (a.w - v));
                t.der = true;
            }
        }
        let encima = a.right() - 5.0 > b.left() && a.left() + 5.0 < b.right();
        if matches!(s.choque, Choque::Superior | Choque::Total)
            && a.bottom() >= b.top()
            && a.top() <= b.top() - (a.h - 9.0)
            && encima
        {
            pos.y = pos.y.min(b.top() - (a.h - 1.0));
            t.sobre = true;
            // Una plataforma que se mueve arrastra lo que lleva encima.
            if let Some((x0, x1, vs)) = s.mueve
                && x0 != x1
            {
                pos.x += if s.ida { vs } else { -vs };
            }
        }
        if matches!(s.choque, Choque::Inferior | Choque::Total)
            && a.top() <= b.bottom()
            && a.bottom() >= b.bottom() + (a.h - 9.0)
            && encima
        {
            pos.y = limitar(pos.y, b.bottom() - 1.0, a.bottom());
            t.techo = true;
        }
    }
    t
}

#[derive(Clone, Default)]
struct Heroe {
    pos: Vec2,
    cuerpo: Rect,
    fuerza: f32,
    saltando: bool,
    distancia: f32,
    izquierda: bool,
    camina: bool,
    t: Toques,
}

/// Nivel.pisar: Yerko cae sobre la anguila y rebota.
fn pisar(h: &mut Heroe, c: Rect) -> bool {
    let pie = h.cuerpo.bottom();
    if pie >= c.top() && pie <= c.top() + 10.0 && !h.saltando {
        h.distancia = h.pos.y - 70.0;
        h.fuerza = -8.0;
        h.saltando = true;
        return true;
    }
    false
}

struct Bala {
    pos: Vec2,
    dir: f32,
    v: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Estado {
    Jugando,
    Muriendo(f32),
    Saliendo(f32),
}

pub struct ElectricEel {
    originales: Vec<Nivel>,
    piezas: Vec<Pieza>,
    /// El nivel como empieza (para reiniciarlo) y como va.
    base: Nivel,
    n: Nivel,
    heroe: Heroe,
    balas: Vec<Bala>,
    bateria: u32,
    ardiendo: bool,
    alfa_fachadas: Vec<f32>,
    mapas_total: usize,
    vidas: u32,
    puntos: u32,
    camara: Vec2,
    estado: Estado,
    t_nivel: f32,
    tiempo: f32,
}

impl ElectricEel {
    fn nuevo() -> Self {
        Self::en_nivel(1)
    }

    fn en_nivel(numero: u32) -> Self {
        let (originales, piezas) = leer(NIVELES);
        let mut j = Self {
            originales,
            piezas,
            base: Nivel::default(),
            n: Nivel::default(),
            heroe: Heroe::default(),
            balas: Vec::new(),
            bateria: 0,
            ardiendo: false,
            alfa_fachadas: Vec::new(),
            mapas_total: 0,
            vidas: VIDAS,
            puntos: 0,
            camara: Vec2::ZERO,
            estado: Estado::Jugando,
            t_nivel: 0.0,
            tiempo: 0.0,
        };
        j.cargar(numero);
        j
    }

    fn cargar(&mut self, numero: u32) {
        self.base = if numero <= ORIGINALES {
            self.originales[numero as usize - 1].clone()
        } else {
            generar(numero, &self.originales, &self.piezas)
        };
        self.reiniciar();
    }

    /// Game1.cambiarNivel al mismo nivel: todo vuelve a como estaba, y la batería a cero.
    fn reiniciar(&mut self) {
        self.n = self.base.clone();
        self.heroe = Heroe {
            pos: self.n.heroe,
            cuerpo: cuerpo(self.n.heroe, T_HEROE),
            ..Default::default()
        };
        self.balas.clear();
        self.bateria = 0;
        self.ardiendo = false;
        self.alfa_fachadas = vec![1.0; self.n.fachadas.len()];
        self.mapas_total = self.n.mapas.len();
        self.estado = Estado::Jugando;
        self.t_nivel = 0.0;
        self.mover_camara();
    }

    fn morir(&mut self) {
        if self.estado == Estado::Jugando {
            sonar("electricidad");
            self.estado = Estado::Muriendo(0.0);
            self.vidas = self.vidas.saturating_sub(1);
        }
    }

    /// Nivel.moverPersonaje.
    fn controlar(&mut self, e: &Entrada) {
        let h = &mut self.heroe;
        if e.a_pulsado && self.bateria > 0 {
            let x = if h.izquierda {
                h.cuerpo.left()
            } else {
                h.cuerpo.right()
            };
            self.balas.push(Bala {
                pos: vec2(x, h.pos.y + 17.0),
                dir: if h.izquierda { -1.0 } else { 1.0 },
                v: 9.0,
            });
            self.bateria -= 10;
            sonar("disparo");
        }
        h.camina = e.izquierda != e.derecha;
        if e.derecha {
            h.pos.x += 4.0;
            h.izquierda = false;
        }
        if e.izquierda {
            h.pos.x -= 4.0;
            h.izquierda = true;
        }
        if !h.saltando && e.b_pulsado && h.t.sobre {
            sonar("salto");
            h.distancia = h.pos.y - 50.0;
            h.fuerza = -6.0;
            h.saltando = true;
        }
        if h.saltando {
            if h.pos.y > h.distancia {
                h.pos.y -= 1.9;
            } else {
                h.saltando = false;
            }
        }
        if h.t.techo {
            h.saltando = false;
        }
    }

    /// Nivel.actualizarObjetos y lo propio de cada nivel.
    fn objetos(&mut self) {
        let n = &mut self.n;
        let yo = self.heroe.cuerpo;
        let mut muere = false;

        for b in &mut self.balas {
            b.v += 2.0 / 60.0;
            b.pos.x += b.dir * b.v;
        }
        self.balas.retain(|b| b.v <= 10.0);
        self.balas.retain(|b| {
            let r = cuerpo(b.pos, T_BALA);
            if let Some(m) = n.maquina
                && cruza(r, m)
            {
                self.ardiendo = true;
            }
            let mut gastada = n
                .solidos
                .iter()
                .any(|s| s.nombre.starts_with("pared") && cruza(r, s.r));
            for h in n.hunters.iter_mut().filter(|h| h.activo) {
                if cruza(r, h.cuerpo) {
                    gastada = true;
                    if !h.muerto {
                        sonar("anguila");
                    }
                    self.puntos += u32::from(!h.muerto);
                    h.muerto = true;
                }
            }
            for k in n.kamikazes.iter_mut().filter(|k| k.activo) {
                if cruza(r, cuerpo(k.pos, T_KAMIKAZE)) {
                    gastada = true;
                    if !k.muerto {
                        sonar("anguila");
                    }
                    self.puntos += u32::from(!k.muerto);
                    k.muerto = true;
                }
            }
            !gastada
        });

        // Con los tres mapas las anguilas desaparecen y se abre el vórtice.
        let abierto = n.mapas.is_empty();
        if abierto {
            n.hunters.iter_mut().for_each(|h| h.activo = false);
            n.kamikazes.iter_mut().for_each(|k| k.activo = false);
            if cruza(yo, Rect::new(n.vortice.x, n.vortice.y, 10.0, 10.0)) {
                sonar("vortice");
                self.estado = Estado::Saliendo(0.0);
                self.puntos += 5;
                return;
            }
        }
        let antes = n.mapas.len();
        n.mapas.retain(|m| !cruza(yo, cuerpo(*m, T_MAPA)));
        if n.mapas.len() < antes {
            sonar("mapa");
        }
        self.puntos += (antes - n.mapas.len()) as u32;
        let antes = n.pilas.len();
        n.pilas.retain(|p| !cruza(yo, cuerpo(*p, T_PILA)));
        if n.pilas.len() < antes {
            self.bateria = 100;
        }
        let t = self.heroe.t;
        for s in &mut n.solidos {
            if let Some(c) = s.caja
                && c.empuja
                && cruza(yo, s.r)
            {
                if t.izq && !c.izq {
                    s.r.x -= 2.0;
                }
                if t.der && !c.der {
                    s.r.x += 2.0;
                }
            }
        }
        for p in &mut n.pajaros {
            if !p.vuela && cruza(yo, cuerpo(p.pos, T_PAJARO)) {
                p.vuela = true;
            }
            if p.vuela {
                p.pos.x += p.v;
                if p.pos.y > p.y_destino {
                    p.pos.y -= p.v;
                }
            }
        }
        let fin = n.camara.right() + 40.0;
        n.pajaros.retain(|p| p.pos.x < fin);
        for (i, f) in n.fachadas.iter().enumerate() {
            let paso = 4.0 * 100.0 / 60.0 / 255.0;
            let a = &mut self.alfa_fachadas[i];
            *a = (*a + if cruza(yo, *f) { -paso } else { paso }).clamp(0.0, 1.0);
        }

        let fondo = self.camara.y + VISTA.y;
        let heroe = &mut self.heroe;
        for h in n.hunters.iter_mut().filter(|h| h.activo) {
            if h.muerto {
                // Cae muerto por delante de todo hasta salir de la pantalla.
                if h.pos.y <= fondo {
                    h.pos.y += 4.0;
                } else {
                    h.activo = false;
                }
                continue;
            }
            h.fase = h.fase.wrapping_sub(1);
            if h.tramo.0 != h.tramo.1 {
                h.espejo = h.ida;
            }
            if cruza(heroe.cuerpo, h.cuerpo) {
                if pisar(heroe, h.cuerpo) && !h.electrico() {
                    h.muerto = true;
                    self.puntos += 1;
                    sonar("anguila");
                } else {
                    muere = true;
                }
            }
        }
        for k in n.kamikazes.iter_mut().filter(|k| k.activo) {
            if k.muerto {
                if k.pos.y <= fondo {
                    k.pos.y += 4.0;
                } else {
                    k.activo = false;
                }
                continue;
            }
            let c = cuerpo(k.pos, T_KAMIKAZE);
            if cruza(heroe.cuerpo, c) {
                if pisar(heroe, c) && k.baja {
                    k.muerto = true;
                    self.puntos += 1;
                    sonar("anguila");
                } else {
                    muere = true;
                }
            }
        }
        for s in &n.solidos {
            if let Some(i) = s.electrica
                && n.hunters[i].electrico()
                && cruza(heroe.cuerpo, s.r)
            {
                muere = true;
            }
        }

        // Nivel4: la máquina en llamas deja caer los barriles, cada uno a su ritmo.
        if self.ardiendo {
            let fondo = n.camara.bottom();
            for (k, s) in n.solidos.iter_mut().filter(|s| s.barril).enumerate() {
                s.choque = Choque::Ninguno;
                s.r.y += 0.5 * (0.5 + [0.25, 0.7, 0.45, 0.9, 0.6][k % 5]);
            }
            n.solidos.retain(|s| !(s.barril && s.r.y > fondo));
        }
        if let Some(c) = &mut n.canon {
            let hp = heroe.pos;
            let vivo = !n.hunters[c.artillero].muerto;
            if vivo && c.zona.is_none_or(|z| z.contains(hp)) {
                // La mira persigue a Yerko; si lo alcanza, el cañón dispara hacia ella.
                c.mira.x -= angulo(c.mira, hp).cos() * 1.5;
                c.mira.y -= angulo(c.mira, hp).sin() * 1.5;
                if cruza(heroe.cuerpo, cuerpo(c.mira, T_MAPA)) && c.bola.is_none() {
                    c.bola = Some(c.pos - vec2(0.0, 5.0));
                }
                if c.bola
                    .is_some_and(|b| cruza(cuerpo(b, vec2(20.0, 20.0)), heroe.cuerpo))
                {
                    muere = true;
                }
            }
            let mira = c.mira;
            if let Some(b) = &mut c.bola {
                if cruza(cuerpo(*b, vec2(20.0, 20.0)), cuerpo(mira, T_MAPA)) {
                    c.bola = None;
                } else {
                    b.x -= angulo(*b, mira).cos() * 2.0;
                    b.y -= angulo(*b, mira).sin() * 2.0;
                }
            }
        }
        // Nivel2: salir por un costado lleva a otro piso.
        if let Some((_, d)) = n.portales.iter().find(|(z, _)| dentro(*z, heroe.pos)) {
            heroe.pos = *d;
            heroe.cuerpo = cuerpo(*d, T_HEROE);
        }
        if !abierto {
            for h in &mut n.hunters {
                let Some((p, t, zona)) = h.reaparece else {
                    continue;
                };
                if zona.is_some_and(|z| dentro(z, h.pos)) || !h.activo {
                    h.activo = false;
                    h.espera += DT;
                    if h.espera >= t {
                        h.pos = p;
                        h.cuerpo = cuerpo(p, T_HUNTER);
                        (h.activo, h.muerto, h.gravedad) = (true, false, true);
                        (h.espera, h.fuerza) = (0.0, 0.0);
                    }
                }
            }
        }
        if heroe.pos.y > n.camara.bottom() + 60.0 {
            muere = true;
        }
        if muere {
            self.morir();
        }
    }

    /// Escenario.actualizar: física de lo que cae y movimiento de lo que patrulla.
    fn fisica(&mut self) {
        let n = &mut self.n;
        for i in 0..n.solidos.len() {
            let Some(mut c) = n.solidos[i].caja else {
                continue;
            };
            let a = n.solidos[i].r;
            let mut p = a.point();
            let t = fisica(&mut p, a, &mut c.fuerza, 2.0, &n.solidos, Some(i));
            (c.izq, c.der) = (t.izq, t.der);
            let s = &mut n.solidos[i];
            s.caja = Some(c);
            s.r.x = p.x.trunc();
            s.r.y = p.y.trunc();
        }
        for h in &mut n.hunters {
            if h.activo && !h.muerto {
                if h.gravedad {
                    fisica(
                        &mut h.pos,
                        h.cuerpo,
                        &mut h.fuerza,
                        h.v.max(1.0),
                        &n.solidos,
                        None,
                    );
                }
                h.cuerpo = cuerpo(h.pos, T_HUNTER);
                if h.tramo.0 != h.tramo.1 {
                    ir(&mut h.pos.x, &mut h.ida, h.tramo, h.v);
                }
            } else {
                h.cuerpo = cuerpo(h.pos, T_HUNTER);
            }
        }
        let h = &mut self.heroe;
        h.t = fisica(&mut h.pos, h.cuerpo, &mut h.fuerza, 4.0, &n.solidos, None);
        h.cuerpo = cuerpo(h.pos, T_HEROE);
        for s in &mut n.solidos {
            if let Some((x0, x1, v)) = s.mueve {
                ir(&mut s.r.x, &mut s.ida, (x0, x1), v);
            }
        }
        for k in n.kamikazes.iter_mut().filter(|k| k.activo && !k.muerto) {
            ir(&mut k.pos.y, &mut k.baja, (k.y0, k.y1), k.v);
        }
    }

    /// Nivel.moverCamara: centrada en Yerko dentro de los límites del nivel (centrada si sobra).
    fn mover_camara(&mut self) {
        let c = self.n.camara;
        let centro = self.heroe.pos + T_HEROE / 2.0 - VISTA / 2.0;
        let eje = |v: f32, a: f32, largo: f32, vista: f32| {
            if largo <= vista {
                a + (largo - vista) / 2.0
            } else {
                v.clamp(a, a + largo - vista)
            }
        };
        self.camara = vec2(
            eje(centro.x, c.x, c.w, VISTA.x),
            eje(centro.y, c.y, c.h, VISTA.y),
        );
    }
}

impl Minijuego for ElectricEel {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        match self.estado {
            Estado::Muriendo(t) => {
                self.estado = Estado::Muriendo(t + DT);
                if t + DT > MUERTE && self.vidas > 0 {
                    self.reiniciar();
                }
                return;
            }
            Estado::Saliendo(t) => {
                self.estado = Estado::Saliendo(t + DT);
                if t + DT > FUNDIDO {
                    self.cargar(self.base.numero + 1);
                }
                return;
            }
            Estado::Jugando => {}
        }
        self.t_nivel += DT;
        self.controlar(e);
        self.objetos();
        if self.estado == Estado::Jugando {
            self.fisica();
        }
        self.mover_camara();
    }

    fn dibujar(&self, l: &Lienzo) {
        let pal = paleta(self.n.tema);
        l.scenery.station(
            self.camara * ESCALA,
            matches!(self.n.tema, Tema::Fabrica | Tema::Cueva),
        );
        if self.n.tema == Tema::Campo {
            draw_rectangle(0., 0., ANCHO, ALTO, Color::new(0.72, 0.94, 1., 0.22));
        } else {
            draw_rectangle(
                0.,
                0.,
                ANCHO,
                ALTO,
                Color {
                    a: 0.55,
                    ..pal.cielo
                },
            );
        }
        self.dibujar_fondo(l, &pal);
        for f in &self.n.fachadas {
            let r = self.en_pantalla(*f);
            l.tile(r, Tile::Brick);
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.05, 0.09, 0.23, 0.56));
        }
        for k in self.n.kamikazes.iter().filter(|k| k.activo) {
            let electrico = !k.baja && !k.muerto;
            let centro = self.punto(k.pos + T_KAMIKAZE / 2.0);
            if electrico && (self.tiempo * 20.0) as i32 % 2 == 0 {
                draw_circle(centro.x, centro.y, 30.0, Color::new(1.0, 1.0, 0.3, 0.3));
            }
            let celda = eel_frame(self.tiempo, electrico);
            let giro = if k.baja || k.muerto {
                PI * 0.5
            } else {
                -PI * 0.5
            };
            let tinte = if k.muerto { GRAY } else { WHITE };
            l.sprite_ex(celda, centro, 56.0 * ESCALA, giro, false, tinte);
        }
        self.dibujar_terreno(l, &pal);
        self.dibujar_objetos(l);
        for (f, a) in self.n.fachadas.iter().zip(&self.alfa_fachadas) {
            let r = self.en_pantalla(*f);
            if *a > 0. && r.overlaps(&WIDE) {
                l.tower(r, *a);
            }
        }
        // Lo que queda fuera de un nivel más angosto que la pantalla.
        let c = self.en_pantalla(self.n.camara);
        let borde = Color::from_hex(0x15151c);
        draw_rectangle(0.0, 0.0, c.x.max(0.0), ALTO, borde);
        draw_rectangle(c.right(), 0.0, ANCHO - c.right().min(ANCHO), ALTO, borde);
        self.dibujar_velos(l);
        self.dibujar_marcador(l);
    }

    fn puntos(&self) -> u32 {
        self.puntos
    }

    fn terminado(&self) -> bool {
        matches!(self.estado, Estado::Muriendo(t) if t > MUERTE && self.vidas == 0)
    }
}

struct Paleta {
    cielo: Color,
    suelo: Color,
    borde: Color,
    muro: Color,
}

fn paleta(t: Tema) -> Paleta {
    let c = Color::from_hex;
    match t {
        Tema::Campo => Paleta {
            cielo: c(0x87ceeb),
            suelo: c(0x924440),
            borde: c(0x30203e),
            muro: c(0x955436),
        },
        Tema::Cueva => Paleta {
            cielo: c(0x302950),
            suelo: c(0x585c93),
            borde: c(0x161a40),
            muro: c(0x484681),
        },
        Tema::Ciudad => Paleta {
            cielo: c(0x9787b4),
            suelo: c(0x49557d),
            borde: c(0x262045),
            muro: c(0x6c4487),
        },
        Tema::Fabrica => Paleta {
            cielo: c(0x476078),
            suelo: c(0x32617b),
            borde: c(0x0c2135),
            muro: c(0x37405b),
        },
    }
}

impl ElectricEel {
    fn footing(&self) -> Option<Rect> {
        let h = &self.heroe;
        if !h.t.sobre || h.saltando || self.estado != Estado::Jugando {
            return None;
        }
        // The original collision uses the previous integer rectangle with
        // one pixel of overlap. The last half-step can leave up to 3.5 px
        // between the standing pose and the support, even on a moving deck.
        let feet = h.pos + vec2(T_HEROE.x * 0.5, T_HEROE.y - 1.);
        support_at(
            feet,
            vec2(T_HEROE.x * 0.5, 3.5),
            self.n
                .solidos
                .iter()
                .filter(|s| matches!(s.choque, Choque::Superior | Choque::Total))
                .map(|s| s.r),
        )
    }

    fn punto(&self, p: Vec2) -> Vec2 {
        (p - self.camara) * ESCALA
    }

    fn en_pantalla(&self, r: Rect) -> Rect {
        let p = self.punto(r.point());
        Rect::new(p.x, p.y, r.w * ESCALA, r.h * ESCALA)
    }

    fn dibujar_fondo(&self, l: &Lienzo, pal: &Paleta) {
        for d in &self.n.decor {
            // Lo lejano se mueve a la mitad del paso de la cámara.
            let mut r = d.r;
            if d.lejos {
                r.x += self.camara.x * 0.5;
                r.y += (self.camara.y - self.n.camara.bottom() + VISTA.y) * 0.5;
            }
            let r = self.en_pantalla(r);
            match d.tipo {
                TipoDecor::Montana => {}
                TipoDecor::Edificio => {
                    draw_rectangle(r.x, r.y, r.w, r.h, mezclar(d.tinte, pal.cielo, 0.25));
                    let ventana = mezclar(d.tinte, BLACK, 0.35);
                    let mut y = r.y + 10.0;
                    while y < r.bottom() - 16.0 {
                        let mut x = r.x + 8.0;
                        while x < r.right() - 14.0 {
                            draw_rectangle(x, y, 10.0, 12.0, ventana);
                            x += 20.0;
                        }
                        y += 24.0;
                    }
                }
                // Los arbustos de un trozo del campo no crecen en la cueva ni en la fábrica.
                TipoDecor::Arbusto if matches!(self.n.tema, Tema::Campo | Tema::Ciudad) => {
                    let size = r.w.max(r.h).min(95.);
                    l.sprite_ex(
                        ARBUSTO,
                        vec2(r.center().x, r.bottom() - size * 0.39),
                        size,
                        0.,
                        false,
                        Color::new(0.46, 0.82, 0.94, 0.72),
                    );
                }
                TipoDecor::Arbusto => {}
            }
        }
        if matches!(self.n.tema, Tema::Campo | Tema::Ciudad) {
            let tinte = if self.n.tema == Tema::Ciudad {
                Color::from_hex(0xff8a6a)
            } else {
                Color::new(1., 1., 1., 0.64)
            };
            for k in 0..3 {
                let x = (k as f32 * 380.0 + self.tiempo * 14.0 - self.camara.x * 0.09)
                    .rem_euclid(ANCHO + 300.0)
                    - 150.0;
                l.sprite_ex(
                    NUBE,
                    vec2(x, 110.0 + k as f32 * 40.0),
                    150.0,
                    0.0,
                    false,
                    tinte,
                );
            }
        }
    }

    fn dibujar_terreno(&self, l: &Lienzo, pal: &Paleta) {
        let fondo = self.n.camara.bottom();
        for s in &self.n.solidos {
            let mut r = s.r;
            // El suelo llega hasta abajo: ahí se esconden los kamikazes.
            if r.bottom() >= fondo - 2.0 && !s.barril {
                r.h = fondo + 120.0 - r.y;
            }
            let r = self.en_pantalla(r);
            if !WIDE.overlaps(&r) {
                continue;
            }
            if s.barril {
                l.prop(22, r);
                if self.ardiendo {
                    let h = 24. + (self.tiempo * 21. + r.x).sin() * 5.;
                    l.sprite(23, vec2(r.center().x, r.y - h * 0.34), h);
                }
                continue;
            }
            if let Some(i) = s.electrica {
                let electrica = self.n.hunters[i].electrico();
                l.ledge(r, Ledge::Conduit, WIDE);
                if electrica {
                    let hot = Color::from_hex(0xffcf30);
                    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1., 0.34, 0.03, 0.52));
                    draw_rectangle(r.x, r.y, r.w, 3., hot);
                    // The jagged conductor is visible throughout the dangerous phase.
                    let mut x = r.x;
                    while x + 16. <= r.right() {
                        let y = r.center().y;
                        let peak = y - 8. - 3. * (self.tiempo * 14. + x).sin();
                        draw_line(x, y, x + 6., peak, 3., hot);
                        draw_line(x + 6., peak, x + 10., y + 4., 3., WHITE);
                        draw_line(x + 10., y + 4., x + 16., y, 3., hot);
                        x += 16.;
                    }
                }
                continue;
            }
            let wall = matches!(s.choque, Choque::Lateral | Choque::Inferior);
            let style = match self.n.tema {
                _ if s.mueve.is_some() || s.caja.is_some() => Ledge::Plank,
                Tema::Campo => Ledge::Bank,
                Tema::Cueva | Tema::Ciudad => Ledge::Inlay,
                Tema::Fabrica => Ledge::Conduit,
            };
            if r.h > r.w * 2. && r.w <= 48. {
                l.post(r);
            } else if wall {
                l.ledge(r, Ledge::Basalt, WIDE);
                draw_rectangle(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    Color {
                        a: 0.28,
                        ..pal.muro
                    },
                );
            } else {
                let lip = r.h.min(28.);
                if r.h > lip {
                    let body = Rect::new(r.x, r.y + lip, r.w, r.h - lip);
                    l.ledge(body, Ledge::Basalt, WIDE);
                    draw_rectangle(
                        body.x,
                        body.y,
                        body.w,
                        body.h,
                        Color {
                            a: 0.28,
                            ..pal.suelo
                        },
                    );
                }
                l.ledge(Rect { h: lip, ..r }, style, WIDE);
            }
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., pal.borde);
        }
        // Los tubos de los kamikazes, donde se esconden.
        for k in &self.n.kamikazes {
            let zona = Rect::new(k.pos.x, k.y1 - 20.0, 20.0, 60.0);
            let Some(tope) = self
                .n
                .solidos
                .iter()
                .filter(|s| cruza(zona, s.r))
                .map(|s| s.r.y)
                .min_by(f32::total_cmp)
            else {
                continue;
            };
            let r = self.en_pantalla(Rect::new(k.pos.x - 4.0, tope - 4.0, 28.0, 14.0));
            l.ledge(r, Ledge::Conduit, WIDE);
            draw_rectangle(r.x, r.y, r.w, 3., Color::from_hex(0xff6e68));
        }
    }

    fn dibujar_objetos(&self, l: &Lienzo) {
        let n = &self.n;
        let vaiven = (self.tiempo * 4.0).sin() * 3.0;
        if let Some(m) = n.maquina {
            let r = self.en_pantalla(m);
            l.prop(MACHINE, r);
            let luz = if self.ardiendo { ORANGE } else { RED };
            draw_circle(r.right() - 12.0, r.bottom() - 12.0, 6.0, luz);
        }
        if let Some(c) = &n.canon {
            let base = self.punto(c.pos);
            let d = (c.mira - c.pos).normalize_or_zero();
            draw_line(
                base.x,
                base.y,
                base.x + d.x * 40.0,
                base.y + d.y * 40.0,
                16.0,
                Color::from_hex(0x2b2b30),
            );
            draw_circle(base.x, base.y, 16.0, Color::from_hex(0x45454d));
            if let Some(b) = c.bola {
                let p = self.punto(b + vec2(10.0, 10.0));
                draw_circle(p.x, p.y, 16.0, Color::new(1.0, 0.5, 0.1, 0.5));
                draw_circle(p.x, p.y, 11.0, Color::from_hex(0x222222));
            }
            if !n.hunters[c.artillero].muerto {
                let p = self.punto(c.mira + vec2(15.0, 15.0));
                draw_circle_lines(p.x, p.y, 16.0, 3.0, RED);
                draw_line(p.x - 22.0, p.y, p.x + 22.0, p.y, 2.0, RED);
                draw_line(p.x, p.y - 22.0, p.x, p.y + 22.0, 2.0, RED);
            }
        }
        for p in &n.pajaros {
            let aleteo = if p.vuela {
                (self.tiempo * 30.0).sin() * 0.3
            } else {
                0.0
            };
            l.sprite_ex(
                PAJARO,
                self.punto(p.pos + T_PAJARO / 2.0),
                30.0,
                aleteo,
                false,
                WHITE,
            );
        }
        for m in &n.mapas {
            l.sprite(
                MAPA,
                self.punto(*m + T_MAPA / 2.0 + vec2(0.0, vaiven)),
                40.0,
            );
        }
        for p in &n.pilas {
            l.sprite(
                PILA,
                self.punto(*p + T_PILA / 2.0 + vec2(0.0, vaiven)),
                34.0,
            );
        }
        if n.mapas.is_empty() {
            let v = self.punto(n.vortice + vec2(5.0, 5.0));
            draw_circle(
                v.x,
                v.y,
                44.0 + vaiven * 2.0,
                Color::new(1.0, 1.0, 1.0, 0.3),
            );
            l.sprite_ex(VORTICE, v, 90.0, self.tiempo * 3.0, false, WHITE);
        }
        for h in n.hunters.iter().filter(|h| h.activo) {
            let centro = self.punto(h.pos + T_HUNTER / 2.0 - vec2(0.0, 3.0));
            let electrico = h.electrico();
            if electrico && (self.tiempo * 20.0) as i32 % 2 == 0 {
                draw_circle(centro.x, centro.y, 34.0, Color::new(1.0, 1.0, 0.3, 0.3));
            }
            let celda = eel_frame(self.tiempo, electrico);
            let (giro, tinte) = if h.muerto { (PI, GRAY) } else { (0.0, WHITE) };
            l.sprite_ex(celda, centro, 54.0 * ESCALA, giro, !h.espejo, tinte);
        }
        for b in &self.balas {
            let r = self.en_pantalla(cuerpo(b.pos, T_BALA));
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(0xffe14a));
        }
        if matches!(self.estado, Estado::Saliendo(_)) {
            return;
        }
        let h = &self.heroe;
        let floor = self.footing();
        let (celda, color, temblor) = match self.estado {
            Estado::Muriendo(t) => (
                ELECTROCUTADO,
                if (self.tiempo * 20.0) as i32 % 2 == 0 {
                    YELLOW
                } else {
                    WHITE
                },
                if t < 0.6 {
                    (self.tiempo * 90.0).sin() * 3.0
                } else {
                    0.0
                },
            ),
            _ if !h.t.sobre || h.saltando => (SALTA, WHITE, 0.0),
            _ if h.camina => {
                let step = (self.tiempo * 13.) as usize % RUN.len();
                let step = floor.map_or(step, |r| {
                    planted_step(h.pos.x + T_HEROE.x * 0.5, h.izquierda, r, step)
                });
                (RUN[step], WHITE, 0.)
            }
            _ => (QUIETO, WHITE, 0.0),
        };
        let mut center = h.pos + T_HEROE / 2.0 - vec2(0., 4.);
        if let Some(r) = floor {
            // Idle shoes are closer together than those in a full stride.
            let reach = if h.camina { 8. } else { 3. };
            center.x = center.x.clamp(r.x - reach, r.right() + reach);
            center.y = r.y - 23.;
        }
        let centro = self.punto(center) + vec2(temblor, 0.);
        l.sprite_ex(celda, centro, 60.0 * ESCALA, 0.0, h.izquierda, color);
    }

    fn dibujar_velos(&self, l: &Lienzo) {
        let negro = |a: f32| draw_rectangle(0.0, 0.0, ANCHO, ALTO, Color::new(0.0, 0.0, 0.0, a));
        match self.estado {
            Estado::Muriendo(t) => {
                draw_rectangle(0.0, 0.0, ANCHO, ALTO, Color::new(0.15, 0.0, 0.35, 0.35));
                negro(((t - 0.7) / (MUERTE - 0.7)).clamp(0.0, 1.0));
            }
            Estado::Saliendo(t) => negro((t / FUNDIDO).min(1.0)),
            Estado::Jugando => {
                if self.n.mapas.is_empty() {
                    let a = 0.08 + 0.05 * (self.tiempo * 6.0).sin();
                    draw_rectangle(0.0, 0.0, ANCHO, ALTO, Color::new(1.0, 1.0, 1.0, a));
                }
                negro((1.0 - self.t_nivel / FUNDIDO).max(0.0));
            }
        }
        if self.t_nivel < 2.2 && self.estado == Estado::Jugando {
            let a = (2.2 - self.t_nivel).min(1.0);
            draw_rectangle(0., 152., ANCHO, 124., Color::new(0.03, 0.08, 0.2, 0.54 * a));
            let numero = self.n.numero;
            let titulo = format!("LEVEL {numero}");
            l.title(
                &titulo,
                vec2(ANCHO / 2., 200.),
                52.,
                580.,
                Color { a, ..WHITE },
            );
            let sub = if numero <= ORIGINALES {
                "original 2011 level"
            } else {
                "new level built from the originals"
            };
            l.texto(
                sub,
                vec2(ANCHO / 2.0, 248.0),
                22.0,
                Color::new(1.0, 0.85, 0.5, a),
            );
        }
    }

    /// Como el marco del original: mapas a la izquierda, energía a la derecha.
    fn dibujar_marcador(&self, l: &Lienzo) {
        crate::ui::badge(124., 476.);
        let juntados = self.mapas_total - self.n.mapas.len();
        for i in 0..self.mapas_total {
            let color = if i < juntados {
                WHITE
            } else {
                Color::new(0.55, 0.76, 1., 0.51)
            };
            l.sprite_ex(
                MAPA,
                vec2(151. + i as f32 * 34., 30.),
                36.0,
                0.0,
                false,
                color,
            );
        }
        let naranja = Color::from_hex(0xff8a5c);
        l.texto(
            &format!("level {}", self.n.numero),
            vec2(283., 30.),
            22.0,
            naranja,
        );
        for i in 0..VIDAS {
            let color = if i < self.vidas {
                WHITE
            } else {
                Color::new(0.0, 0.0, 0.0, 0.45)
            };
            l.sprite_ex(
                QUIETO,
                vec2(348. + i as f32 * 30., 30.),
                40.0,
                0.0,
                false,
                color,
            );
        }
        l.sprite(PILA, vec2(450., 30.), 34.0);
        for i in 0..10 {
            let x = 470. + i as f32 * 11.;
            let color = if self.bateria / 10 > i {
                Color::from_hex(0x4ce06a)
            } else {
                Color::new(1.0, 1.0, 1.0, 0.15)
            };
            draw_rectangle(x, 22., 9., 16., color);
        }
    }
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

// ---------------------------------------------------------------------------------------------
// Niveles generados.

/// Lo que sube con el número de nivel: piezas, anguilas extra y velocidad de las anguilas.
fn dificultad(numero: u32) -> (usize, usize, usize, f32) {
    let d = numero.saturating_sub(ORIGINALES) as usize;
    (
        (2 + d / 3).min(5),
        (d / 2).min(8),
        d.div_ceil(3).min(6),
        (1.0 + 0.05 * d as f32).min(1.6),
    )
}

/// Un nivel nuevo con tramos de los originales; si algo quedara fuera de alcance prueba otra vez,
/// y si ninguna semilla sirve repite el primer nivel original, que siempre se puede completar.
fn generar(numero: u32, originales: &[Nivel], piezas: &[Pieza]) -> Nivel {
    (0..30)
        .map(|intento| armar(numero, intento, originales, piezas))
        .find(valido)
        .unwrap_or_else(|| Nivel {
            numero,
            ..originales[0].clone()
        })
}

/// Se pueden tomar los mapas y llegar al vórtice.
fn valido(n: &Nivel) -> bool {
    let a = Alcance::de(n);
    n.mapas.len() == 3
        && n.mapas.iter().all(|m| a.toca(cuerpo(*m, T_MAPA)))
        && a.toca(Rect::new(n.vortice.x, n.vortice.y, 10.0, 10.0))
}

fn armar(numero: u32, intento: u64, originales: &[Nivel], piezas: &[Pieza]) -> Nivel {
    let mut az = Azar::nuevo(u64::from(numero) * 7919 + intento * 104_729);
    let (cuantas, extra_h, extra_k, mult) = dificultad(numero);
    let temas = [Tema::Campo, Tema::Cueva, Tema::Ciudad, Tema::Fabrica];
    let mut n = Nivel {
        numero,
        tema: temas[(numero.saturating_sub(ORIGINALES + 1) % 4) as usize],
        heroe: vec2(36.0, 540.0),
        ..Default::default()
    };
    n.solidos.push(solido(
        "pared",
        Rect::new(-20.0, 200.0, 20.0, 400.0),
        Choque::Lateral,
    ));
    let (mut x, mut previa, mut fabrica) = (0.0, usize::MAX, false);
    let mut candidatos = Vec::new();
    for k in 0..cuantas {
        // Se empieza por un tramo llano; la sala del cañón va una vez como mucho.
        let i = if k == 0 {
            [0, 2][az.hasta(2)]
        } else {
            loop {
                let i = az.hasta(piezas.len());
                if i != previa && !(fabrica && piezas[i].nivel == 4) {
                    break i;
                }
            }
        };
        fabrica |= piezas[i].nivel == 4;
        let espejo = k > 0 && az.hasta(2) == 0;
        if k > 0 {
            n.solidos.push(solido(
                "suelo",
                Rect::new(x - 20.0, 580.0, 40.0, 20.0),
                Choque::Superior,
            ));
        }
        let p = &piezas[i];
        x += agregar(
            &mut n,
            &originales[p.nivel - 1],
            p,
            x,
            espejo,
            mult,
            k,
            &mut candidatos,
        );
        previa = i;
    }
    // La salida: un tramo de suelo con el vórtice y un muro al final.
    n.solidos.push(solido(
        "suelo",
        Rect::new(x - 20.0, 580.0, 220.0, 20.0),
        Choque::Superior,
    ));
    n.solidos.push(solido(
        "pared",
        Rect::new(x + 200.0, 200.0, 20.0, 400.0),
        Choque::Lateral,
    ));
    n.vortice = vec2(x + 120.0, 530.0);
    let ancho = x + 200.0;
    let arriba = n.solidos.iter().map(|s| s.r.y).fold(600.0, f32::min);
    let abajo = n.solidos.iter().map(|s| s.r.bottom()).fold(600.0, f32::max);
    n.camara = rect2(0.0, (arriba - 150.0).min(0.0), ancho, abajo);
    // El suelo llega al fondo del nivel (para dibujarlo y esconder a los kamikazes).
    for s in &mut n.solidos {
        if s.r.y >= 540.0
            && s.r.bottom() >= 598.0
            && matches!(s.choque, Choque::Superior | Choque::Total)
            && !s.barril
            && s.mueve.is_none()
        {
            s.r.h = abajo - s.r.y;
        }
    }
    decorar(&mut n, &mut az, ancho);

    // Anguilas extra: hunters que patrullan superficies libres y kamikazes que salen del suelo.
    let muros: Vec<Rect> = n
        .solidos
        .iter()
        .filter(|s| s.choque != Choque::Superior)
        .map(|s| s.r)
        .collect();
    let libre = |r: Rect, propio: Rect| !muros.iter().any(|m| *m != propio && cruza(r, *m));
    let superficies: Vec<Rect> = n
        .solidos
        .iter()
        .filter(|s| {
            matches!(s.choque, Choque::Superior | Choque::Total)
                && s.mueve.is_none()
                && s.electrica.is_none()
                && !s.barril
                && s.caja.is_none()
                && s.r.right().min(ancho - 220.0) - s.r.x.max(300.0) >= 140.0
        })
        .map(|s| s.r)
        .collect();
    let objetivo = n.hunters.len() + extra_h;
    for _ in 0..extra_h * 10 {
        if superficies.is_empty() || n.hunters.len() >= objetivo {
            break;
        }
        let s = superficies[az.hasta(superficies.len())];
        let (a, b) = (s.x.max(300.0), s.right().min(ancho - 220.0) - 40.0);
        let largo = az.entre(100.0, 220.0).min(b - a);
        let x0 = az.entre(a, b - largo);
        let zona = Rect::new(x0, s.y - 30.0, largo + 40.0, 30.0);
        if !libre(zona, s)
            || n.hunters.iter().any(|h| {
                cruza(
                    zona,
                    Rect::new(h.tramo.0, h.pos.y, h.tramo.1 - h.tramo.0 + 40.0, 30.0),
                )
            })
        {
            continue;
        }
        let pos = vec2(az.entre(x0, x0 + largo), s.y - 30.0);
        n.hunters.push(Hunter {
            pos,
            cuerpo: cuerpo(pos, T_HUNTER),
            v: 2.0 * mult,
            tramo: (x0, x0 + largo),
            ida: az.hasta(2) == 0,
            gravedad: false,
            espejo: false,
            fuerza: 0.0,
            fase: az.hasta(256) as u8,
            activo: true,
            muerto: false,
            reaparece: None,
            espera: 0.0,
        });
    }
    let suelos: Vec<Rect> = superficies
        .iter()
        .copied()
        .filter(|s| (555.0..=585.0).contains(&s.y))
        .collect();
    let mut puestos = 0;
    for _ in 0..extra_k * 10 {
        if puestos >= extra_k || suelos.is_empty() {
            break;
        }
        let s = suelos[az.hasta(suelos.len())];
        let x = az.entre(s.x.max(300.0), s.right().min(ancho - 220.0) - 20.0);
        let columna = Rect::new(x - 30.0, s.y - 200.0, 80.0, 200.0);
        if !libre(columna, s)
            || n.kamikazes.iter().any(|k| (k.pos.x - x).abs() < 70.0)
            || n.hunters.iter().any(|h| {
                cruza(
                    columna,
                    Rect::new(h.tramo.0, h.pos.y, h.tramo.1 - h.tramo.0 + 40.0, 30.0),
                )
            })
        {
            continue;
        }
        let (y0, y1) = (s.y - 180.0, s.y + 20.0);
        n.kamikazes.push(Kamikaze {
            pos: vec2(x, az.entre(y0, y1)),
            v: 2.0 * mult,
            y0,
            y1,
            baja: az.hasta(2) == 0,
            activo: true,
            muerto: false,
        });
        puestos += 1;
    }

    // Tres mapas en lugares alcanzables, de tramos distintos si se puede.
    let alcance = Alcance::de(&n);
    let mut buenos: Vec<(Vec2, usize)> = candidatos
        .into_iter()
        .filter(|(m, _)| alcance.toca(cuerpo(*m, T_MAPA)))
        .collect();
    az.barajar(&mut buenos);
    let mut tramos = Vec::new();
    for (m, k) in &buenos {
        if n.mapas.len() < 3 && !tramos.contains(k) {
            n.mapas.push(*m);
            tramos.push(*k);
        }
    }
    for (m, _) in &buenos {
        if n.mapas.len() < 3 && !n.mapas.contains(m) {
            n.mapas.push(*m);
        }
    }
    let mut pies: Vec<Vec2> = alcance
        .pies()
        .into_iter()
        .filter(|p| p.x > 300.0 && p.x < ancho - 260.0)
        .collect();
    az.barajar(&mut pies);
    let mut pies = pies.into_iter();
    while n.mapas.len() < 3 {
        let Some(p) = pies.next() else { break };
        n.mapas.push(p + vec2(5.0, 5.0));
    }
    if n.pilas.is_empty()
        && let Some(p) = pies.next()
    {
        n.pilas.push(p + vec2(12.0, 10.0));
    }
    n
}

/// Agrega la pieza `p` (del nivel original `o`) desde x = `off`; devuelve su ancho.
#[allow(clippy::too_many_arguments)]
fn agregar(
    n: &mut Nivel,
    o: &Nivel,
    p: &Pieza,
    off: f32,
    espejo: bool,
    mult: f32,
    k: usize,
    candidatos: &mut Vec<(Vec2, usize)>,
) -> f32 {
    let tx = |x: f32, w: f32| {
        if espejo {
            off + p.x1 - x - w
        } else {
            off + x - p.x0
        }
    };
    let rango = |a: f32, b: f32, w: f32| {
        if espejo {
            (tx(b, w), tx(a, w))
        } else {
            (tx(a, w), tx(b, w))
        }
    };
    let en = |x: f32| x >= p.x0 && x < p.x1;
    let mut indices = vec![None; o.hunters.len()];
    for (i, h) in o.hunters.iter().enumerate() {
        if !en(h.pos.x) {
            continue;
        }
        let mut h = h.clone();
        h.pos = vec2(tx(h.pos.x, T_HUNTER.x), h.pos.y + p.dy);
        h.cuerpo = cuerpo(h.pos, T_HUNTER);
        h.tramo = rango(h.tramo.0, h.tramo.1, T_HUNTER.x);
        h.v *= mult;
        if espejo {
            h.espejo = !h.espejo;
            h.ida = false;
        }
        h.reaparece = h.reaparece.map(|(q, t, z)| {
            let zona = z.map(|z| {
                let (a, b) = rango(z.x, z.right(), 0.0);
                Rect::new(a, z.y + p.dy, b - a, z.h)
            });
            (vec2(tx(q.x, T_HUNTER.x), q.y + p.dy), t, zona)
        });
        indices[i] = Some(n.hunters.len());
        n.hunters.push(h);
    }
    for s in &o.solidos {
        let mut r = s.r;
        if let Some((_, y)) = p.abre.iter().find(|(m, _)| *m == s.nombre) {
            r.h = y - r.y;
        }
        let mut nuevo = s.clone();
        if let Some((a, b, v)) = s.mueve {
            // La plataforma móvil no sale de su pieza.
            let (a, b) = (a.max(p.x0 + 20.0), b.min(p.x1 - 20.0 - r.w));
            let (a, b) = rango(a, b, r.w);
            nuevo.mueve = Some((a, b, v));
            nuevo.r = Rect::new(a, r.y + p.dy, r.w, r.h);
        } else {
            let (x0, x1) = (r.x.max(p.x0), r.right().min(p.x1));
            if x1 <= x0 {
                continue;
            }
            nuevo.r = Rect::new(tx(x0, x1 - x0), r.y + p.dy, x1 - x0, r.h);
        }
        nuevo.electrica = s.electrica.and_then(|i| indices[i]);
        n.solidos.push(nuevo);
    }
    for q in o.kamikazes.iter().filter(|q| en(q.pos.x)) {
        let mut q = q.clone();
        q.pos = vec2(tx(q.pos.x, T_KAMIKAZE.x), q.pos.y + p.dy);
        (q.y0, q.y1, q.v) = (q.y0 + p.dy, q.y1 + p.dy, q.v * mult);
        n.kamikazes.push(q);
    }
    let mover = |q: Vec2, w: f32| vec2(tx(q.x, w), q.y + p.dy);
    for m in o.mapas.iter().filter(|m| en(m.x)) {
        candidatos.push((mover(*m, T_MAPA.x), k));
    }
    for q in o.pilas.iter().filter(|q| en(q.x)) {
        n.pilas.push(mover(*q, T_PILA.x));
    }
    for q in o.pajaros.iter().filter(|q| en(q.pos.x)) {
        n.pajaros.push(Pajaro {
            pos: mover(q.pos, T_PAJARO.x),
            y_destino: q.y_destino + p.dy,
            ..q.clone()
        });
    }
    for f in o.fachadas.iter().filter(|f| en(f.x)) {
        n.fachadas
            .push(Rect::new(tx(f.x, f.w), f.y + p.dy, f.w, f.h));
    }
    for d in o
        .decor
        .iter()
        .filter(|d| d.tipo == TipoDecor::Arbusto && en(d.r.x))
    {
        let mut d = d.clone();
        d.r = Rect::new(tx(d.r.x, d.r.w), d.r.y + p.dy, d.r.w, d.r.h);
        n.decor.push(d);
    }
    if let Some(m) = o.maquina.filter(|m| en(m.x)) {
        n.maquina = Some(Rect::new(tx(m.x, m.w), m.y + p.dy, m.w, m.h));
    }
    if let Some(c) = o.canon.as_ref().filter(|c| en(c.pos.x))
        && let Some(artillero) = indices[c.artillero]
    {
        n.canon = Some(Canon {
            pos: mover(c.pos, 0.0),
            mira: mover(c.mira, T_MAPA.x),
            artillero,
            bola: None,
            zona: Some(Rect::new(off, -1000.0, p.x1 - p.x0, 3000.0)),
        });
    }
    p.x1 - p.x0
}

/// Montañas o edificios de fondo según el tema.
fn decorar(n: &mut Nivel, az: &mut Azar, ancho: f32) {
    let mut x = -40.0;
    while x < ancho {
        match n.tema {
            Tema::Campo => {
                let (w, h) = (az.entre(220.0, 330.0), az.entre(120.0, 190.0));
                n.decor.push(Decor {
                    tipo: TipoDecor::Montana,
                    r: Rect::new(x, 580.0 - h, w, h),
                    lejos: true,
                    tinte: if az.hasta(2) == 0 {
                        WHITE
                    } else {
                        Color::from_hex(0xffdab9)
                    },
                });
                x += w * 0.7;
            }
            Tema::Ciudad => {
                let (w, h) = (az.entre(80.0, 150.0), az.entre(150.0, 300.0));
                let tintes = [0x4169e1, 0xff6347, 0xfffafa, 0x90ee90, 0xffffff];
                n.decor.push(Decor {
                    tipo: TipoDecor::Edificio,
                    r: Rect::new(x, 580.0 - h, w, h),
                    lejos: true,
                    tinte: Color::from_hex(tintes[az.hasta(tintes.len())]),
                });
                x += w + az.entre(10.0, 80.0);
            }
            Tema::Cueva | Tema::Fabrica => return,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Alcance: qué lugares puede tocar Yerko, en una grilla de 20 px y con saltos prudentes.

const CELDA: f32 = 20.0;
const LIBRE: u8 = 0;
const PISABLE: u8 = 1;
const APOYO: u8 = 2;
const MURO: u8 = 3;
const AIRE: u8 = 1;
const PIE: u8 = 2;
const CAIDO: u8 = 4;

struct Alcance {
    x0: f32,
    y0: f32,
    cols: i32,
    filas: i32,
    celdas: Vec<u8>,
    visto: Vec<u8>,
}

impl Alcance {
    /// Las plataformas móviles cuentan en todo su recorrido; los barriles, como ya quemados.
    fn de(n: &Nivel) -> Self {
        let c = n.camara;
        let x0 = ((c.x - 40.0) / CELDA).floor() * CELDA;
        let y0 = ((c.y - 80.0) / CELDA).floor() * CELDA;
        let cols = ((c.right() + 40.0 - x0) / CELDA).ceil() as i32;
        let filas = ((c.bottom() + 80.0 - y0) / CELDA).ceil() as i32;
        let mut a = Self {
            x0,
            y0,
            cols,
            filas,
            celdas: vec![LIBRE; (cols * filas) as usize],
            visto: vec![0; (cols * filas) as usize],
        };
        for s in n.solidos.iter().filter(|s| !s.barril) {
            let r = match s.mueve {
                Some((x0, x1, _)) => rect2(x0, s.r.y, x1 + s.r.w, s.r.bottom()),
                None => s.r,
            };
            let col = |x: f32| ((x - a.x0) / CELDA).floor() as i32;
            let fila = |y: f32| ((y - a.y0) / CELDA).floor() as i32;
            let (c0, c1) = (col(r.x), col(r.right() - 0.01));
            let (f0, f1) = (fila(r.y), fila(r.bottom() - 0.01));
            for cc in c0.max(0)..=c1.min(cols - 1) {
                for ff in f0.max(0)..=f1.min(filas - 1) {
                    let celda = &mut a.celdas[(ff * cols + cc) as usize];
                    *celda = match s.choque {
                        Choque::Superior if ff == f0 => (*celda).max(PISABLE),
                        Choque::Total => (*celda).max(APOYO),
                        Choque::Lateral | Choque::Inferior => MURO,
                        _ => *celda,
                    };
                }
            }
        }
        let inicio = n.heroe;
        let c = ((inicio.x - x0) / CELDA).round() as i32;
        let f = ((inicio.y - y0) / CELDA).round() as i32;
        let mut cola = VecDeque::new();
        a.caer(c, f, &mut cola);
        while let Some((c, f)) = cola.pop_front() {
            for d in [-1, 1] {
                a.caer(c + d, f, &mut cola);
            }
            // Subir k filas y moverse a lo más estas columnas antes de caer (un poco menos de
            // lo que permite el salto del original: 56 px de alto, unos 100 de largo).
            for (k, alcance) in [(1, 5), (2, 4), (3, 2)] {
                if !a.cuerpo_libre(c, f - k) {
                    break;
                }
                a.caer(c, f - k, &mut cola);
                for d in [-1, 1] {
                    for s in 1..=alcance {
                        if !a.cuerpo_libre(c + d * s, f - k) {
                            break;
                        }
                        a.caer(c + d * s, f - k, &mut cola);
                    }
                }
            }
        }
        a
    }

    fn celda(&self, c: i32, f: i32) -> u8 {
        if c < 0 || c >= self.cols {
            MURO
        } else if f < 0 || f >= self.filas {
            LIBRE
        } else {
            self.celdas[(f * self.cols + c) as usize]
        }
    }

    fn cuerpo_libre(&self, c: i32, f: i32) -> bool {
        f >= 0
            && f + 1 < self.filas
            && [(c, f), (c + 1, f), (c, f + 1), (c + 1, f + 1)]
                .iter()
                .all(|(c, f)| self.celda(*c, *f) <= PISABLE)
    }

    fn apoyado(&self, c: i32, f: i32) -> bool {
        [c, c + 1]
            .iter()
            .any(|c| matches!(self.celda(*c, f + 2), PISABLE | APOYO))
    }

    /// Cae desde (c, f), derivando a lo más una columna por fila, hasta pisar algo.
    fn caer(&mut self, c: i32, f: i32, cola: &mut VecDeque<(i32, i32)>) {
        let mut pila = vec![(c, f)];
        while let Some((c, f)) = pila.pop() {
            if !self.cuerpo_libre(c, f) {
                continue;
            }
            let i = (f * self.cols + c) as usize;
            if self.visto[i] & CAIDO != 0 {
                continue;
            }
            self.visto[i] |= CAIDO | AIRE;
            if self.apoyado(c, f) {
                if self.visto[i] & PIE == 0 {
                    self.visto[i] |= PIE;
                    cola.push_back((c, f));
                }
                continue;
            }
            pila.extend([(c - 1, f + 1), (c, f + 1), (c + 1, f + 1)]);
        }
    }

    fn posiciones(&self, bit: u8) -> impl Iterator<Item = Vec2> + '_ {
        self.visto
            .iter()
            .enumerate()
            .filter(move |(_, v)| *v & bit != 0)
            .map(|(i, _)| {
                let (c, f) = (i as i32 % self.cols, i as i32 / self.cols);
                vec2(self.x0 + c as f32 * CELDA, self.y0 + f as f32 * CELDA)
            })
    }

    /// Algún lugar por donde pasa Yerko toca `r`.
    fn toca(&self, r: Rect) -> bool {
        self.posiciones(AIRE)
            .any(|p| cruza(Rect::new(p.x, p.y, T_HEROE.x, T_HEROE.y), r))
    }

    /// Lugares donde Yerko queda parado.
    fn pies(&self) -> Vec<Vec2> {
        self.posiciones(PIE).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn quieto() -> Entrada {
        Entrada::default()
    }

    #[test]
    fn los_niveles_originales_se_leen_completos() {
        let (niveles, piezas) = leer(NIVELES);
        assert_eq!(niveles.len(), 4);
        assert_eq!(piezas.len(), 5);
        let cuenta = |n: &Nivel| (n.hunters.len(), n.kamikazes.len(), n.mapas.len());
        assert_eq!(cuenta(&niveles[0]), (3, 4, 3));
        assert_eq!(cuenta(&niveles[1]), (5, 15, 3));
        assert_eq!(cuenta(&niveles[2]), (9, 0, 3));
        assert_eq!(cuenta(&niveles[3]), (8, 0, 3));
        assert_eq!(niveles[0].vortice, vec2(702.0, 400.0));
        assert_eq!(niveles[1].portales.len(), 4);
        assert_eq!(
            niveles[1]
                .solidos
                .iter()
                .filter(|s| s.caja.is_some())
                .count(),
            5
        );
        assert_eq!(niveles[1].pilas.len(), 2);
        let electricas = |n: &Nivel| n.solidos.iter().filter(|s| s.electrica.is_some()).count();
        assert_eq!((electricas(&niveles[2]), electricas(&niveles[3])), (4, 3));
        assert_eq!(
            niveles[2]
                .hunters
                .iter()
                .filter(|h| h.reaparece.is_some())
                .count(),
            4
        );
        assert_eq!(niveles[2].fachadas.len(), 2);
        let canon = niveles[3].canon.as_ref().expect("cañón");
        assert_eq!(canon.artillero, 7, "el hunter8 maneja el cañón");
        assert!(niveles[3].maquina.is_some());
        assert_eq!(niveles[3].solidos.iter().filter(|s| s.barril).count(), 5);
        // Los niveles que no dependen de empujar bloques ni de los portales se pueden completar.
        for i in [0, 2, 3] {
            assert!(valido(&niveles[i]), "nivel original {}", i + 1);
        }
    }

    #[test]
    fn standing_pose_follows_the_lip_but_jump_is_free() {
        let mut j = ElectricEel::en_nivel(1);
        j.heroe.pos = vec2(252., 477.5);
        j.heroe.t.sobre = true;
        let support = j.footing().unwrap();
        assert_eq!((support.right(), support.y), (260., 520.));
        j.heroe.saltando = true;
        assert!(j.footing().is_none());
    }

    #[test]
    fn el_salto_sube_lo_que_en_el_original() {
        let mut j = ElectricEel::nuevo();
        for _ in 0..30 {
            j.paso(&quieto());
        }
        let suelo = j.heroe.pos.y;
        assert_eq!(suelo, 541.0);
        let salto = Entrada {
            b: true,
            b_pulsado: true,
            ..quieto()
        };
        j.paso(&salto);
        let mut cima = suelo;
        for _ in 0..40 {
            j.paso(&quieto());
            cima = cima.min(j.heroe.pos.y);
        }
        assert!(
            (54.0..60.0).contains(&(suelo - cima)),
            "salto de {}",
            suelo - cima
        );
        assert_eq!(j.heroe.pos.y, suelo);
    }

    #[test]
    fn pisar_un_hunter_lo_mata_y_rebota() {
        let mut j = ElectricEel::nuevo();
        let h = &mut j.n.hunters[0];
        h.pos = vec2(j.heroe.pos.x, j.heroe.pos.y + 41.0);
        h.cuerpo = cuerpo(h.pos, T_HUNTER);
        h.tramo = (h.pos.x, h.pos.x);
        j.heroe.cuerpo.y += 2.0;
        j.paso(&quieto());
        assert!(j.n.hunters[0].muerto && j.heroe.saltando);
        assert_eq!((j.puntos(), j.estado), (1, Estado::Jugando));
    }

    #[test]
    fn tres_mapas_abren_el_vortice_y_llevan_al_siguiente_nivel() {
        let mut j = ElectricEel::nuevo();
        j.n.mapas = vec![j.heroe.pos; 3];
        // Como en el original, las anguilas desaparecen al paso siguiente.
        j.paso(&quieto());
        j.paso(&quieto());
        assert!(j.n.mapas.is_empty() && j.n.hunters.iter().all(|h| !h.activo));
        j.heroe.pos = j.n.vortice;
        j.heroe.cuerpo = cuerpo(j.n.vortice, T_HEROE);
        j.paso(&quieto());
        for _ in 0..60 {
            j.paso(&quieto());
        }
        assert_eq!((j.n.numero, j.puntos(), j.n.mapas.len()), (2, 8, 3));
        // Del cuarto se pasa a los generados.
        let mut j = ElectricEel::en_nivel(4);
        j.estado = Estado::Saliendo(0.0);
        for _ in 0..60 {
            j.paso(&quieto());
        }
        assert_eq!(j.n.numero, 5);
    }

    #[test]
    fn tres_muertes_terminan_la_partida() {
        let mut j = ElectricEel::nuevo();
        for vida in (0..VIDAS).rev() {
            j.morir();
            assert_eq!(j.vidas, vida);
            for _ in 0..(MUERTE / DT) as u32 + 2 {
                j.paso(&quieto());
            }
        }
        assert!(j.terminado());
        assert_eq!(j.n.numero, 1);
    }

    #[test]
    fn los_niveles_generados_se_pueden_completar_y_se_ponen_dificiles() {
        let (originales, piezas) = leer(NIVELES);
        let mut anguilas = Vec::new();
        let mut antes = dificultad(5);
        for numero in 5..55 {
            let d = dificultad(numero);
            assert!(d.0 >= antes.0 && d.1 >= antes.1 && d.2 >= antes.2 && d.3 >= antes.3);
            antes = d;
            let n = generar(numero, &originales, &piezas);
            assert!(valido(&n), "nivel {numero} sin salida");
            assert!(!n.pilas.is_empty(), "nivel {numero} sin pila");
            let c = n.camara;
            let dentro =
                |p: Vec2| p.x >= c.x - 40.0 && p.x <= c.right() && p.y >= c.y && p.y <= c.bottom();
            assert!(dentro(n.heroe) && dentro(n.vortice), "nivel {numero}");
            for p in n
                .mapas
                .iter()
                .chain(&n.pilas)
                .chain(n.hunters.iter().map(|h| &h.pos))
            {
                assert!(dentro(*p), "nivel {numero}: {p} fuera de {c:?}");
            }
            for k in &n.kamikazes {
                assert!(dentro(vec2(k.pos.x, k.y0)), "nivel {numero}");
            }
            anguilas.push(n.hunters.len() + n.kamikazes.len());
        }
        let promedio = |v: &[usize]| v.iter().sum::<usize>() as f32 / v.len() as f32;
        assert!(
            promedio(&anguilas[40..]) > promedio(&anguilas[..10]) + 4.0,
            "{anguilas:?}"
        );
    }
}
