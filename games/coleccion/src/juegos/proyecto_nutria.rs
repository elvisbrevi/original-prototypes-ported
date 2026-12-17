// Proyecto Nutria (2009): un coipo y un pollo cruzaban un nivel de rocas, recogían cajas con
// pistolas láser y se disparaban; al que recibía un disparo lo lanzaba hacia arriba, girando y en
// rojo. El primer nivel es el Nivel_1 original (niveles/proyecto-nutria.txt): las mismas rocas,
// la roca que sube y baja, la que va y viene, las dos subidas de piedras, las nueve cajas, el
// coipo arriba a la izquierda y el pollo abajo a la derecha. El original no terminaba nunca (era
// para dos jugadores): aquí el pollo lo maneja la máquina y el nivel se supera al derribar a
// todos los pollos. Después vienen niveles armados con tramos del original (recortados, a veces
// dados vuelta) y rocas de apoyo donde hagan falta para que todo se pueda alcanzar: más largos,
// con más pollos y que disparan más seguido. Puntos: pollos derribados más niveles superados.
// Tres vidas, en la barra roja del original.

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{
    ALTO, ANCHO, Azar, DT, Entrada, Ficha, Lienzo, Minijuego, Tile, sonar, support_at,
};

pub const FICHA: Ficha = Ficha {
    slug: "proyecto-nutria",
    titulo: "Project Nutria",
    artwork: (0, 0),
    unit: "pts",
    hint: "Arrows to run    X to jump    Z to shoot",
    touch_hint: "Run with the pad    B to jump    A to shoot",
    anio: 2009,
    ayuda: "Run with arrows, jump with X and shoot with Z.",
    color: Color::new(0.29, 0.47, 0.78, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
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
    outlined: &[PARADO, CORRE_A, CORRE_B, SALTA, BOLA],
    atlas: include_bytes!("../../assets/proyecto-nutria.png"),
    nuevo: || Box::new(ProyectoNutria::nuevo()),
};

// Sprite slots in assets/proyecto-nutria.png.
const PARADO: usize = 0;
const CORRE_A: usize = 1;
const CORRE_B: usize = 2;
const SALTA: usize = 3;
const BOLA: usize = 4;
const POLLO_A: usize = 5;
const FLAP: [usize; 4] = [POLLO_A, 11, 6, 12];
const PISTOLA: usize = 7;
const LASER: usize = 8;
const CAJA_ARMAS: usize = 9;
const HOJA: usize = 10;

/// Nivel_1, extraído de games/proyecto-nutria por tools/niveles/proyecto-nutria.py.
const ORIGINAL: &str = include_str!("../../niveles/proyecto-nutria.txt");

// Medidas del original por 0.7 (y por 60 pasos por segundo).
/// El suelo, la distancia entre pisos de rocas (110 px) y el grueso de una roca.
const SUELO: f32 = 490.0;
const PISO: f32 = 77.0;
const GRUESO: f32 = 21.0;
/// Medio ancho y medio alto de la caja de un personaje; con PIE de su ancho ya pisa una roca.
const MEDIO: Vec2 = vec2(16.0, 26.0);
const PIE: f32 = 14.0;
/// Corre hasta 6 px por paso, acelera 0.1 y resbala 0.2 por paso.
const VMAX: f32 = 252.0;
const ACEL: f32 = 252.0;
const FRENO: f32 = 504.0;
/// El salto sale a 8 px por paso y se frena mientras se mantiene el botón; al soltarlo (o
/// casi parado) cae. Sube unos 84 px: un piso y un poco (el original llegaba justo).
const SALTO: f32 = 336.0;
const FRENO_SALTO: f32 = 650.0;
const SALTO_MIN: f32 = 21.0;
/// La caída suma 1 px por paso en cada paso, hasta 9.
const GRAVEDAD: f32 = 2520.0;
const CAIDA: f32 = 378.0;
/// Un disparo lanza hacia arriba unos 175 px (250 en el original).
const GOLPE: f32 = 940.0;
/// Las balas vuelan a 20 px por paso; las de los pollos, más lentas para poder esquivarlas.
const LASER_COIPO: f32 = 840.0;
const LASER_POLLO: f32 = 520.0;
/// Las rocas móviles van a 3 px por paso.
const VEL_MOVIL: f32 = 126.0;
/// Balas por caja y segundos hasta que la caja vuelve a aparecer.
const BALAS: u32 = 10;
const CAJA_VUELVE: f32 = 6.0;
const VIDAS: u32 = 3;
const INVULNERABLE: f32 = 1.5;
const TINTE_POLLO: Color = WHITE;
const ROJO: Color = Color::new(1.0, 0.3, 0.3, 1.0);

/// Una roca que va y viene entre `desde` y `hasta`, en x (`horizontal`) o en y.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Movil {
    horizontal: bool,
    x: f32,
    y: f32,
    w: f32,
    desde: f32,
    hasta: f32,
    ida: bool,
}

impl Movil {
    /// Un paso de Plataforma.mover; devuelve cuánto se movió (para llevar a quien esté encima).
    fn mover(&mut self) -> Vec2 {
        let eje = if self.horizontal {
            &mut self.x
        } else {
            &mut self.y
        };
        let antes = *eje;
        if self.ida {
            *eje += VEL_MOVIL * DT;
            self.ida = *eje < self.hasta;
        } else {
            *eje -= VEL_MOVIL * DT;
            self.ida = *eje <= self.desde;
        }
        let d = *eje - antes;
        if self.horizontal {
            vec2(d, 0.0)
        } else {
            vec2(0.0, d)
        }
    }
}

/// Un nivel: rocas fijas (de un solo sentido: se atraviesan saltando y se pisan desde arriba),
/// rocas móviles, subidas de piedras, cajas con pistola y dónde empiezan el coipo y los pollos
/// (por el centro de los pies).
#[derive(Clone, Default)]
struct Nivel {
    numero: u32,
    ancho: f32,
    rocas: Vec<Rect>,
    moviles: Vec<Movil>,
    rampas: Vec<(Vec2, Vec2)>,
    cajas: Vec<Vec2>,
    coipo: Vec2,
    pollos: Vec<Vec2>,
}

fn leer_original() -> Nivel {
    let mut n = Nivel {
        numero: 1,
        ..Default::default()
    };
    for linea in ORIGINAL.lines().filter(|l| !l.starts_with('#')) {
        let mut partes = linea.split_whitespace();
        let Some(clave) = partes.next() else { continue };
        let horizontal = clave == "movil" && partes.next() == Some("h");
        let v: Vec<f32> = partes
            .map(|p| p.parse().expect("número en proyecto-nutria.txt"))
            .collect();
        match clave {
            "ancho" => n.ancho = v[0],
            "roca" => n.rocas.push(Rect::new(v[0], v[1], v[2], v[3])),
            "movil" => n.moviles.push(Movil {
                horizontal,
                x: v[0],
                y: v[1],
                w: v[2],
                desde: v[3],
                hasta: v[4],
                ida: true,
            }),
            "rampa" => n.rampas.push((vec2(v[0], v[1]), vec2(v[2], v[3]))),
            "caja" => n.cajas.push(vec2(v[0], v[1])),
            "coipo" => n.coipo = vec2(v[0], v[1]),
            "pollo" => n.pollos.push(vec2(v[0], v[1])),
            _ => panic!("línea desconocida en proyecto-nutria.txt: {linea}"),
        }
    }
    n
}

impl Nivel {
    /// Lo más alto que se puede pisar en `x` entre la altura de los pies antes y después de
    /// un paso (y la roca móvil, si es una).
    fn apoyo(&self, x: f32, antes: f32, despues: f32) -> Option<(f32, Option<usize>)> {
        let mut mejor: Option<(f32, Option<usize>)> = None;
        let mut probar = |y: f32, tolerancia: f32, movil: Option<usize>| {
            if antes - tolerancia <= y && y <= despues && mejor.is_none_or(|(m, _)| y < m) {
                mejor = Some((y, movil));
            }
        };
        for r in &self.rocas {
            if x + PIE > r.x && x - PIE < r.right() {
                probar(r.y, 1.0, None);
            }
        }
        for (i, m) in self.moviles.iter().enumerate() {
            if x + PIE > m.x && x - PIE < m.x + m.w {
                probar(m.y, 3.0, Some(i));
            }
        }
        // Las subidas se pisan en toda su pendiente: al caminar los pies quedan bajo la línea.
        for &(a, b) in &self.rampas {
            let (a, b) = if a.x < b.x { (a, b) } else { (b, a) };
            if (a.x..=b.x).contains(&x) {
                probar(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x), 8.0, None);
            }
        }
        mejor
    }

    /// Use the same horizontal reach as apoyo, but keep the planted paws
    /// on the visible surface even when the body overhangs a moving rock.
    fn footing(&self, c: Cuerpo) -> Option<Rect> {
        if !c.en_suelo {
            return None;
        }
        let moving = self.moviles.iter().map(|m| Rect::new(m.x, m.y, m.w, 28.));
        support_at(
            c.pos,
            vec2(PIE, 0.01),
            self.rocas.iter().copied().chain(moving),
        )
    }

    /// La roca fija bajo un punto (cajas, coipo y pollos están sobre una).
    fn roca_bajo(&self, p: Vec2) -> Option<usize> {
        self.rocas
            .iter()
            .position(|r| (r.y - p.y).abs() < 0.5 && p.x >= r.x - 1.0 && p.x <= r.right() + 1.0)
    }
}

/// Donde se puede estar parado (x0, x1, y): las rocas, las móviles en varios puntos de su
/// recorrido (se las puede esperar) y las subidas en escalones de 8 px.
fn superficies(n: &Nivel) -> Vec<(f32, f32, f32)> {
    let mut s: Vec<_> = n.rocas.iter().map(|r| (r.x, r.right(), r.y)).collect();
    for m in &n.moviles {
        let pasos = ((m.hasta - m.desde) / 10.0).ceil() as usize;
        for k in 0..=pasos {
            let v = (m.desde + k as f32 * 10.0).min(m.hasta);
            s.push(if m.horizontal {
                (v, v + m.w, m.y)
            } else {
                (m.x, m.x + m.w, v)
            });
        }
    }
    for &(a, b) in &n.rampas {
        let pasos = ((b.x - a.x).abs() / 8.0).ceil() as usize;
        for k in 0..=pasos {
            let p = a.lerp(b, k as f32 / pasos as f32);
            s.push((p.x - 4.0, p.x + 4.0, p.y));
        }
    }
    s
}

/// Se puede pasar de la superficie `a` a la `b`: hacia abajo o al mismo piso, si el hueco se
/// salta corriendo; hacia arriba, con un salto recto si están encima (sube 84 px, un piso son 77)
/// o uno en diagonal si el escalón es más bajo.
fn conecta(a: (f32, f32, f32), b: (f32, f32, f32)) -> bool {
    let hueco = (b.0 - a.1).max(a.0 - b.1);
    let alto = a.2 - b.2;
    if alto <= 0.0 {
        hueco <= 110.0
    } else {
        (alto <= 80.0 && hueco <= 20.0) || (alto <= 55.0 && hueco <= 60.0)
    }
}

/// Qué superficies se alcanzan desde el suelo (al suelo se llega desde cualquier roca, cayendo).
fn alcanzables(n: &Nivel) -> Vec<bool> {
    let s = superficies(n);
    let mut ok: Vec<bool> = s.iter().map(|x| x.2 >= SUELO).collect();
    let mut pila: Vec<usize> = (0..s.len()).filter(|&i| ok[i]).collect();
    while let Some(i) = pila.pop() {
        for j in 0..s.len() {
            if !ok[j] && conecta(s[i], s[j]) {
                ok[j] = true;
                pila.push(j);
            }
        }
    }
    ok
}

/// Lo que endurece cada nivel: largo (factor sobre el original), pollos, segundos entre sus
/// disparos y probabilidad de que un pollo empiece armado.
fn dificultad(n: u32) -> (f32, usize, f32, f32) {
    let k = (n - 1) as f32;
    (
        (1.0 + 0.2 * k).min(3.0),
        (1 + n as usize / 2).min(7),
        (2.5 - 0.12 * k).max(0.9),
        (0.12 * k).min(0.7),
    )
}

/// Junta las rocas de un mismo piso que se tocan.
fn unir(rocas: &mut Vec<Rect>) {
    rocas.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    let mut juntas: Vec<Rect> = Vec::new();
    for r in rocas.drain(..) {
        match juntas.last_mut() {
            Some(u) if u.y == r.y && r.x <= u.right() + 1.0 => u.w = u.w.max(r.right() - u.x),
            _ => juntas.push(r),
        }
    }
    *rocas = juntas;
}

/// Copia el tramo [desde, desde + largo) del original (dado vuelta si `espejo`) a partir de x
/// del nivel nuevo. Las rocas se recortan; lo que se mueve y las subidas pasan solo si caben
/// enteras.
fn copiar_tramo(o: &Nivel, desde: f32, largo: f32, espejo: bool, nivel: &mut Nivel) {
    let base = nivel.ancho;
    let hasta = desde + largo;
    let x = |v: f32| {
        if espejo {
            base + hasta - v
        } else {
            base + v - desde
        }
    };
    let dentro = |a: f32, b: f32| a >= desde && b <= hasta;
    for r in o.rocas.iter().filter(|r| r.y < SUELO) {
        let (a, b) = (r.x.max(desde), r.right().min(hasta));
        if b - a >= 90.0 {
            let (a, b) = (x(a).min(x(b)), x(a).max(x(b)));
            nivel.rocas.push(Rect::new(a, r.y, b - a, r.h));
        }
    }
    // El borde izquierdo de una roca móvil de ancho w cuyo borde izquierdo original es v.
    let izq = |v: f32, w: f32| x(v).min(x(v + w));
    for m in &o.moviles {
        let mut m = *m;
        if m.horizontal && dentro(m.desde, m.hasta + m.w) {
            let (a, b) = (izq(m.desde, m.w), izq(m.hasta, m.w));
            (m.desde, m.hasta) = (a.min(b), a.max(b));
        } else if m.horizontal || !dentro(m.x, m.x + m.w) {
            continue;
        }
        m.x = izq(m.x, m.w);
        nivel.moviles.push(m);
    }
    for &(a, b) in &o.rampas {
        if dentro(a.x.min(b.x), a.x.max(b.x)) {
            nivel.rampas.push((vec2(x(a.x), a.y), vec2(x(b.x), b.y)));
        }
    }
    for c in o.cajas.iter().filter(|c| dentro(c.x, c.x)) {
        nivel.cajas.push(vec2(x(c.x), c.y));
    }
}

/// El nivel `n`: el 1 es el original; los demás, tramos del original uno tras otro (el primero
/// siempre su esquina de partida), con rocas de apoyo agregadas hasta que se puede llegar a
/// todas las rocas desde el suelo.
fn generar(o: &Nivel, n: u32, semilla: u64) -> Nivel {
    if n <= 1 {
        return o.clone();
    }
    let mut azar = Azar::nuevo(semilla);
    let (factor, pollos, _, _) = dificultad(n);
    let mut nivel = Nivel {
        numero: n,
        coipo: o.coipo,
        ..Default::default()
    };
    while nivel.ancho < o.ancho * factor {
        let primero = nivel.ancho == 0.0;
        let largo = azar.entre(if primero { 560.0 } else { 400.0 }, 900.0);
        let desde = if primero {
            0.0
        } else {
            azar.entre(0.0, o.ancho - largo)
        };
        copiar_tramo(o, desde, largo, !primero && azar.f() < 0.5, &mut nivel);
        nivel.ancho += largo;
    }
    let ancho = nivel.ancho;
    unir(&mut nivel.rocas);
    // Desde cada roca se tiene que poder caer: ninguna toca las dos paredes.
    for r in &mut nivel.rocas {
        if r.x <= 30.0 && r.right() >= ancho - 30.0 {
            r.w -= 160.0;
        }
    }
    nivel.rocas.push(Rect::new(0.0, SUELO, ancho, GRUESO));
    // Las subidas tienen que llegar a una roca por los dos lados.
    let rocas = nivel.rocas.clone();
    let pisa = |p: Vec2| {
        rocas
            .iter()
            .any(|r| (r.y - p.y).abs() < 0.5 && p.x >= r.x - 12.0 && p.x <= r.right() + 12.0)
    };
    nivel.rampas.retain(|&(a, b)| pisa(a) && pisa(b));
    // Una roca de apoyo (del ancho de las chicas del original) bajo la roca inalcanzable más
    // baja, hasta que no quede ninguna: cada apoyo está un piso más abajo, así que termina.
    for _ in 0..200 {
        let ok = alcanzables(&nivel);
        let Some(r) = (0..nivel.rocas.len())
            .filter(|&i| !ok[i])
            .map(|i| nivel.rocas[i])
            .max_by(|a, b| a.y.total_cmp(&b.y))
        else {
            break;
        };
        let w = azar.entre(175.0, 231.0);
        let centro = (r.center().x + azar.entre(-50.0, 50.0)).clamp(w / 2.0, ancho - w / 2.0);
        nivel
            .rocas
            .push(Rect::new(centro - w / 2.0, r.y + PISO, w, GRUESO));
        unir(&mut nivel.rocas);
    }
    // Cajas solo sobre rocas, y una cerca de la partida para empezar armado.
    let cajas = std::mem::take(&mut nivel.cajas);
    nivel.cajas = cajas
        .into_iter()
        .filter(|&c| nivel.roca_bajo(c).is_some())
        .collect();
    if !nivel.cajas.iter().any(|c| (c.x - o.coipo.x).abs() < 500.0) {
        let r = nivel.rocas[nivel
            .roca_bajo(o.coipo)
            .expect("la partida está sobre una roca")];
        nivel
            .cajas
            .push(vec2((o.coipo.x + 300.0).min(r.right() - 20.0), r.y));
    }
    // Los pollos, lejos de la partida.
    while nivel.pollos.len() < pollos {
        let r = nivel.rocas[(azar.f() * nivel.rocas.len() as f32) as usize];
        if r.w < 100.0 {
            continue;
        }
        let x = azar.entre(r.x + 30.0, r.right() - 30.0);
        if (x - o.coipo.x).abs() > 500.0 {
            nivel.pollos.push(vec2(x, r.y));
        }
    }
    nivel
}

/// Un personaje (coipo o pollo), por el centro de los pies.
#[derive(Clone, Copy)]
struct Cuerpo {
    pos: Vec2,
    vx: f32,
    vy: f32,
    /// 1 si mira a la derecha, -1 a la izquierda.
    mira: f32,
    en_suelo: bool,
    /// Subiendo con el botón de salto apretado.
    subiendo: bool,
    /// La roca móvil que pisa.
    sobre: Option<usize>,
}

impl Cuerpo {
    fn nuevo(pos: Vec2) -> Self {
        Self {
            pos,
            vx: 0.0,
            vy: 0.0,
            mira: 1.0,
            en_suelo: true,
            subiendo: false,
            sobre: None,
        }
    }

    fn caja(&self) -> Rect {
        Rect::new(
            self.pos.x - MEDIO.x,
            self.pos.y - 2.0 * MEDIO.y,
            2.0 * MEDIO.x,
            2.0 * MEDIO.y,
        )
    }

    fn centro(&self) -> Vec2 {
        self.pos - vec2(0.0, MEDIO.y)
    }

    /// Un paso: `dir` en [-1, 1] (su valor absoluto limita la velocidad), `salta` si recién se
    /// apretó el salto y `mantiene` si sigue apretado. `arrastre` es lo que se movió cada roca
    /// móvil en este paso.
    fn paso(&mut self, nivel: &Nivel, arrastre: &[Vec2], dir: f32, salta: bool, mantiene: bool) {
        if let Some(i) = self.sobre.filter(|_| self.en_suelo) {
            self.pos += arrastre[i];
        }
        // Acelera hasta el tope y, al soltar o dar la vuelta, resbala.
        if dir != 0.0 {
            self.mira = dir.signum();
        }
        if dir != 0.0 && self.vx * dir >= 0.0 {
            let tope = VMAX * dir.abs();
            self.vx = (self.vx + dir.signum() * ACEL * DT).clamp(-tope, tope);
        } else {
            self.vx -= self.vx.signum() * (FRENO * DT).min(self.vx.abs());
        }
        self.pos.x += self.vx * DT;
        if self.pos.x < MEDIO.x || self.pos.x > nivel.ancho - MEDIO.x {
            self.pos.x = self.pos.x.clamp(MEDIO.x, nivel.ancho - MEDIO.x);
            self.vx = 0.0;
        }

        if salta && self.en_suelo {
            self.vy = -SALTO;
            self.subiendo = true;
        }
        if self.subiendo {
            if mantiene && self.vy < -SALTO_MIN {
                self.vy += FRENO_SALTO * DT;
            } else {
                self.subiendo = false;
                self.vy = 0.0;
            }
        } else {
            self.vy = (self.vy + GRAVEDAD * DT).min(CAIDA);
        }
        let antes = self.pos.y;
        self.pos.y += self.vy * DT;
        // Quien ya pisaba se pega al suelo unos píxeles (al bajar una subida).
        let pegar = if self.en_suelo { 8.0 } else { 0.0 };
        self.en_suelo = false;
        self.sobre = None;
        if self.vy >= 0.0
            && !self.subiendo
            && let Some((y, sobre)) = nivel.apoyo(self.pos.x, antes, self.pos.y + pegar)
        {
            self.pos.y = y;
            self.vy = 0.0;
            self.en_suelo = true;
            self.sobre = sobre;
        }
    }
}

struct Pollo {
    cuerpo: Cuerpo,
    dir: f32,
    balas: u32,
    recarga: f32,
    /// Segundos desde que le dio un láser: sale despedido girando, en rojo, y cae del nivel.
    golpe: Option<f32>,
}

struct Laser {
    pos: Vec2,
    vx: f32,
    del_pollo: bool,
}

pub struct ProyectoNutria {
    original: Nivel,
    nivel: Nivel,
    coipo: Cuerpo,
    vidas: u32,
    invulnerable: f32,
    balas: u32,
    arriba_antes: bool,
    pollos: Vec<Pollo>,
    lasers: Vec<Laser>,
    /// Cada caja y los segundos que le faltan para volver (0: está).
    cajas: Vec<(Vec2, f32)>,
    hojas: Vec<(Vec2, Vec2, f32)>,
    camara: f32,
    derribados: u32,
    superados: u32,
    /// Segundos desde que cayó el último pollo del nivel.
    superado: Option<f32>,
    tiempo: f32,
    /// Segundos desde que perdió la última vida.
    muerto: Option<f32>,
    azar: Azar,
}

impl ProyectoNutria {
    fn nuevo() -> Self {
        let original = leer_original();
        let mut juego = Self {
            nivel: original.clone(),
            original,
            coipo: Cuerpo::nuevo(Vec2::ZERO),
            vidas: VIDAS,
            invulnerable: 0.0,
            balas: 0,
            arriba_antes: false,
            pollos: Vec::new(),
            lasers: Vec::new(),
            cajas: Vec::new(),
            hojas: Vec::new(),
            camara: 0.0,
            derribados: 0,
            superados: 0,
            superado: None,
            tiempo: 0.0,
            muerto: None,
            azar: Azar::nuevo(rand::rand() as u64 + 1),
        };
        juego.empezar(juego.original.clone());
        juego
    }

    fn empezar(&mut self, nivel: Nivel) {
        let (_, _, _, armado) = dificultad(nivel.numero);
        self.coipo = Cuerpo::nuevo(nivel.coipo);
        self.pollos = nivel
            .pollos
            .iter()
            .map(|&p| Pollo {
                cuerpo: Cuerpo {
                    mira: -1.0,
                    ..Cuerpo::nuevo(p)
                },
                dir: if self.azar.f() < 0.5 { 1.0 } else { -1.0 },
                balas: if self.azar.f() < armado { BALAS } else { 0 },
                recarga: 1.5,
                golpe: None,
            })
            .collect();
        self.cajas = nivel.cajas.iter().map(|&c| (c, 0.0)).collect();
        self.lasers.clear();
        self.superado = None;
        self.camara = 0.0;
        self.nivel = nivel;
    }

    fn herir(&mut self) {
        sonar("dano");
        self.vidas -= 1;
        self.invulnerable = INVULNERABLE;
        self.coipo.vy = -GOLPE;
        self.coipo.subiendo = false;
        if self.vidas == 0 {
            self.muerto = Some(0.0);
        }
    }

    /// Lo que hace la máquina con un pollo: sin pistola va a la caja más cercana de su piso; si
    /// no, camina y se da vuelta en los bordes (a veces se deja caer), salta de vez en cuando y,
    /// armado, le dispara al coipo cuando lo tiene a su altura.
    fn pensar(&mut self, i: usize, recarga: f32) -> (f32, bool) {
        let coipo = self.coipo.pos;
        let vivo = self.muerto.is_none() && self.superado.is_none();
        let p = &mut self.pollos[i];
        let c = p.cuerpo;
        if p.balas == 0
            && let Some(&(caja, _)) = self
                .cajas
                .iter()
                .filter(|(k, t)| *t <= 0.0 && (k.y - c.pos.y).abs() < 4.0)
                .filter(|(k, _)| (k.x - c.pos.x).abs() < 400.0)
                .min_by(|a, b| (a.0.x - c.pos.x).abs().total_cmp(&(b.0.x - c.pos.x).abs()))
        {
            p.dir = (caja.x - c.pos.x).signum();
        }
        let borde = self
            .nivel
            .apoyo(c.pos.x + p.dir * 30.0, c.pos.y - 1.0, c.pos.y + 8.0)
            .is_none();
        if c.en_suelo && borde && self.azar.f() < 0.75 {
            p.dir = -p.dir;
        }
        if c.pos.x <= MEDIO.x + 1.0 || c.pos.x >= self.nivel.ancho - MEDIO.x - 1.0 {
            p.dir = (self.nivel.ancho / 2.0 - c.pos.x).signum();
        }
        let salta = c.en_suelo && self.azar.f() < 0.5 * DT;
        p.recarga -= DT;
        let dx = coipo.x - c.pos.x;
        if vivo
            && p.balas > 0
            && p.recarga <= 0.0
            && (coipo.y - c.pos.y).abs() < 30.0
            && dx.abs() < 560.0
        {
            p.cuerpo.mira = dx.signum();
            p.balas -= 1;
            p.recarga = recarga * self.azar.entre(0.8, 1.2);
            self.lasers.push(Laser {
                pos: c.centro() + vec2(dx.signum() * 40.0, 4.0),
                vx: dx.signum() * LASER_POLLO,
                del_pollo: true,
            });
        }
        (p.dir * 0.55, salta)
    }
}

impl Minijuego for ProyectoNutria {
    fn paso(&mut self, e: &Entrada) {
        self.tiempo += DT;
        for (p, v, t) in &mut self.hojas {
            *p += *v * DT;
            v.y += 120.0 * DT;
            *t += DT;
        }
        self.hojas.retain(|h| h.2 < 0.8);
        if let Some(t) = &mut self.muerto {
            *t += DT;
            self.coipo.vy += GRAVEDAD * DT;
            self.coipo.pos.y += self.coipo.vy * DT;
            return;
        }
        self.invulnerable = (self.invulnerable - DT).max(0.0);
        let arrastre: Vec<Vec2> = self.nivel.moviles.iter_mut().map(Movil::mover).collect();

        let dir = e.derecha as i32 as f32 - e.izquierda as i32 as f32;
        let salta = e.b_pulsado || (e.arriba && !self.arriba_antes);
        self.arriba_antes = e.arriba;
        if salta && self.coipo.en_suelo {
            sonar("salto");
        }
        self.coipo
            .paso(&self.nivel, &arrastre, dir, salta, e.b || e.arriba);
        if self.coipo.en_suelo && dir != 0.0 && rand::gen_range(0, 6) == 0 {
            let v = vec2(
                -dir * rand::gen_range(20.0, 80.0),
                -rand::gen_range(60.0, 140.0),
            );
            self.hojas.push((self.coipo.pos - vec2(0.0, 4.0), v, 0.0));
        }
        if e.a_pulsado && self.balas > 0 {
            self.balas -= 1;
            sonar("disparo");
            self.lasers.push(Laser {
                pos: self.coipo.centro() + vec2(self.coipo.mira * 40.0, 4.0),
                vx: self.coipo.mira * LASER_COIPO,
                del_pollo: false,
            });
        }
        let camara =
            (self.coipo.pos.x - ANCHO * 0.4).clamp(0.0, (self.nivel.ancho - ANCHO).max(0.0));
        self.camara += (camara - self.camara) * 0.15;

        // Tocar una caja da su pistola con 10 balas; la caja vuelve a los 6 s.
        for (c, t) in &mut self.cajas {
            *t = (*t - DT).max(0.0);
            if *t > 0.0 {
                continue;
            }
            let caja = Rect::new(c.x - 20.0, c.y - 40.0, 40.0, 40.0);
            if self.coipo.caja().overlaps(&caja) {
                self.balas = self.balas.max(BALAS);
                *t = CAJA_VUELVE;
            } else if let Some(p) = self
                .pollos
                .iter_mut()
                .find(|p| p.golpe.is_none() && p.cuerpo.caja().overlaps(&caja))
            {
                p.balas = p.balas.max(BALAS);
                *t = CAJA_VUELVE;
            }
        }

        let (_, _, recarga, _) = dificultad(self.nivel.numero);
        for i in 0..self.pollos.len() {
            if let Some(t) = &mut self.pollos[i].golpe {
                *t += DT;
                let c = &mut self.pollos[i].cuerpo;
                c.vy += GRAVEDAD * DT;
                c.pos += vec2(c.vx, c.vy) * DT;
                continue;
            }
            let (dir, salta) = self.pensar(i, recarga);
            self.pollos[i]
                .cuerpo
                .paso(&self.nivel, &arrastre, dir, salta, true);
        }

        let coipo = self.coipo.caja();
        let vulnerable = self.invulnerable <= 0.0;
        let mut herido = false;
        let pollos = &mut self.pollos;
        let derribados = &mut self.derribados;
        let ancho = self.nivel.ancho;
        self.lasers.retain_mut(|l| {
            l.pos.x += l.vx * DT;
            let rayo = Rect::new(l.pos.x - 15.0, l.pos.y - 3.0, 30.0, 6.0);
            if l.del_pollo {
                if vulnerable && rayo.overlaps(&coipo) {
                    herido = true;
                    return false;
                }
            } else if let Some(p) = pollos
                .iter_mut()
                .find(|p| p.golpe.is_none() && p.cuerpo.caja().overlaps(&rayo))
            {
                p.golpe = Some(0.0);
                p.cuerpo.vy = -GOLPE;
                p.cuerpo.vx = l.vx.signum() * 150.0;
                *derribados += 1;
                sonar("gallina");
                return false;
            }
            (-60.0..ancho + 60.0).contains(&l.pos.x)
        });
        if herido {
            self.herir();
        }

        if let Some(t) = &mut self.superado {
            *t += DT;
            if *t > 2.2 {
                self.superados += 1;
                let semilla = (self.azar.f() * 1e6) as u64 + 1;
                let nivel = generar(&self.original, self.nivel.numero + 1, semilla);
                self.empezar(nivel);
            }
        } else if self.pollos.iter().all(|p| p.golpe.is_some()) {
            self.superado = Some(0.0);
        }
    }

    fn dibujar(&self, l: &Lienzo) {
        let cam = self.camara;
        l.landscape(cam);
        draw_rectangle(0., 0., ANCHO, ALTO, Color::new(0.67, 0.86, 0.91, 0.32));
        // Rocas planas: gris pardo con piedras más claras y musgo encima.
        let roca = |r: Rect| {
            if r.right() < cam || r.x > cam + ANCHO {
                return;
            }
            let r = Rect::new(r.x - cam, r.y, r.w, r.h);
            l.surface(r, 0);
            l.tile(Rect::new(r.x, r.y, r.w, r.h.min(10.)), Tile::Moss);
            draw_rectangle(r.x, r.y, r.w, 3., Color::from_hex(0x9ad43d));
            draw_rectangle(r.x, r.bottom() - 3., r.w, 3., Color::from_hex(0x392931));
        };
        for r in &self.nivel.rocas {
            roca(if r.y >= SUELO {
                Rect::new(r.x, r.y, r.w, ALTO - r.y)
            } else {
                *r
            });
        }
        for m in &self.nivel.moviles {
            roca(Rect::new(m.x, m.y, m.w, 28.0));
        }
        // Las subidas: una fila de piedras redondas, como en Plataformas.png.
        for &(a, b) in &self.nivel.rampas {
            let pasos = ((b.x - a.x).abs() / 9.0).ceil() as i32;
            for k in 0..=pasos {
                let p = a.lerp(b, k as f32 / pasos as f32) + vec2(-cam, 5.0);
                l.sprite(13, p, 16.);
            }
        }

        for &(c, t) in &self.cajas {
            // Vuelve con un fundido en su último segundo.
            let alfa = (1.0 - t).clamp(0.0, 1.0);
            if alfa > 0.0 {
                let color = Color::new(1.0, 1.0, 1.0, alfa);
                let p = c + vec2(-cam, -21.);
                l.sprite_ex(CAJA_ARMAS, p, 48.0, 0.0, false, color);
            }
        }
        for p in &self.pollos {
            let c = p.cuerpo;
            let centro = c.centro() - vec2(cam, 4.0);
            let espejo = c.mira < 0.0;
            if let Some(t) = p.golpe {
                l.sprite_ex(POLLO_A, centro, 72.0, t * 12.0, espejo, ROJO);
                continue;
            }
            let floor = self.nivel.footing(c);
            let edge = floor.is_some_and(|r| c.pos.x < r.x + 18. || c.pos.x > r.right() - 18.);
            let paso = if c.vx.abs() > 20.0 && !edge {
                FLAP[(self.tiempo * 11.) as usize % FLAP.len()]
            } else {
                POLLO_A
            };
            let mut centro = centro;
            if let Some(r) = floor {
                centro.x = c.pos.x.clamp(r.x - 6., r.right() + 6.) - cam;
            }
            l.sprite_ex(paso, centro, 72.0, 0.0, espejo, TINTE_POLLO);
            if p.balas > 0 {
                let arma = centro + vec2(c.mira * 26.0, 12.0);
                l.sprite_ex(PISTOLA, arma, 34.0, 0.0, espejo, WHITE);
            }
        }
        for laser in &self.lasers {
            let color = if laser.del_pollo {
                Color::new(1.0, 1.0, 0.4, 1.0)
            } else {
                WHITE
            };
            let p = laser.pos - vec2(cam, 0.0);
            l.sprite_ex(LASER, p, 44.0, 0.0, laser.vx < 0.0, color);
        }

        let c = self.coipo;
        let centro = c.centro() - vec2(cam, 4.0);
        let espejo = c.mira < 0.0;
        let parpadea = self.invulnerable > 0.0 && (self.tiempo * 14.0) as i32 % 2 == 0;
        match self.muerto {
            Some(t) => l.sprite_ex(BOLA, centro, 72.0, t * 10.0, espejo, ROJO),
            // Recién golpeado sale despedido hecho una bola, girando y en rojo.
            None if self.invulnerable > INVULNERABLE - 0.5 => {
                l.sprite_ex(
                    BOLA,
                    centro,
                    72.0,
                    self.tiempo * 12.0 * c.mira,
                    espejo,
                    ROJO,
                );
            }
            None if parpadea => {}
            None => {
                let mut centro = centro;
                let floor = self.nivel.footing(c);
                if let Some(r) = floor {
                    centro.x = c.pos.x.clamp(r.x, r.right()) - cam;
                }
                let cuadro = if !c.en_suelo {
                    SALTA
                } else if floor.is_some_and(|r| c.pos.x < r.x + 4. || c.pos.x > r.right() - 4.) {
                    PARADO
                } else if c.vx.abs() > 30.0 {
                    if (self.tiempo * 10.0) as i32 % 2 == 0 {
                        CORRE_A
                    } else {
                        CORRE_B
                    }
                } else {
                    PARADO
                };
                l.sprite_ex(cuadro, centro, 72.0, 0.0, espejo, WHITE);
                if self.balas > 0 {
                    let arma = centro + vec2(c.mira * 26.0, 12.0);
                    l.sprite_ex(PISTOLA, arma, 34.0, 0.0, espejo, WHITE);
                }
            }
        }
        for (p, _, t) in &self.hojas {
            let color = Color::new(1.0, 1.0, 1.0, 1.0 - t);
            l.sprite_ex(HOJA, *p - vec2(cam, 0.0), 16.0, t * 6.0, false, color);
        }

        // Flechas hacia los pollos que quedan fuera de la pantalla.
        for p in self.pollos.iter().filter(|p| p.golpe.is_none()) {
            let x = p.cuerpo.pos.x - cam;
            let y = p.cuerpo.centro().y;
            let color = Color::from_hex(0xe02020);
            if x < 0.0 {
                draw_triangle(
                    vec2(6.0, y),
                    vec2(22.0, y - 10.0),
                    vec2(22.0, y + 10.0),
                    color,
                );
            } else if x > ANCHO {
                let d = ANCHO - 6.0;
                draw_triangle(
                    vec2(d, y),
                    vec2(d - 16.0, y - 10.0),
                    vec2(d - 16.0, y + 10.0),
                    color,
                );
            }
        }

        crate::ui::badge(124., 321.);
        for i in 0..3 {
            l.sprite_ex(
                14,
                vec2(151. + i as f32 * 22., 30.),
                21.,
                0.,
                false,
                if i < self.vidas { WHITE } else { DARKGRAY },
            );
        }
        l.texto(
            &format!("LV {}", self.nivel.numero),
            vec2(250., 30.),
            20.,
            WHITE,
        );
        let left = self.pollos.iter().filter(|p| p.golpe.is_none()).count();
        l.sprite_ex(POLLO_A, vec2(312., 30.), 32., 0., false, TINTE_POLLO);
        l.texto(&left.to_string(), vec2(340., 30.), 21., WHITE);
        l.sprite(PISTOLA, vec2(378., 30.), 30.);
        l.texto(
            &self.balas.to_string(),
            vec2(416., 30.),
            21.,
            if self.balas == 0 { GOLD } else { WHITE },
        );
        if self.superado.is_some() {
            let texto = format!("LEVEL {} COMPLETE!", self.nivel.numero);
            l.texto(&texto, vec2(ANCHO / 2.0 + 2.0, 202.0), 44.0, BLACK);
            l.texto(&texto, vec2(ANCHO / 2.0, 200.0), 44.0, GOLD);
        }
    }

    fn puntos(&self) -> u32 {
        self.derribados + self.superados
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.2)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pisos() -> Vec<f32> {
        (0..6).map(|k| SUELO - k as f32 * PISO).collect()
    }

    #[test]
    fn el_nivel_original_se_lee_entero() {
        let o = leer_original();
        assert_eq!(o.ancho, 1995.0);
        assert_eq!(o.rocas.len(), 14);
        assert_eq!(o.moviles.len(), 2);
        assert_eq!(o.moviles.iter().filter(|m| m.horizontal).count(), 1);
        assert_eq!(o.rampas.len(), 2);
        assert_eq!(o.cajas.len(), 9);
        assert_eq!(o.pollos.len(), 1);
        assert!(o.rocas.iter().all(|r| pisos().contains(&r.y)));
        // El coipo arriba a la izquierda, sobre una roca; el pollo abajo a la derecha.
        assert!(o.roca_bajo(o.coipo).is_some() && o.coipo.y == pisos()[5]);
        assert!(o.pollos[0].x > 1800.0 && o.pollos[0].y > 460.0);
        assert!(o.cajas.iter().all(|&c| o.roca_bajo(c).is_some()));
        // Todo se alcanza desde el suelo (con las rocas móviles y las subidas).
        assert!(alcanzables(&o).iter().all(|&b| b));
        // El nivel 1 de la partida es este mismo.
        let n = generar(&o, 1, 5);
        assert_eq!((n.rocas, n.moviles, n.cajas), (o.rocas, o.moviles, o.cajas));
    }

    #[test]
    fn el_salto_sube_un_piso() {
        // Debajo de una roca de un piso más arriba, un salto mantenido sube y la pisa: lo que
        // supone `conecta`.
        let nivel = Nivel {
            numero: 1,
            ancho: 1000.0,
            rocas: vec![
                Rect::new(0.0, SUELO, 1000.0, GRUESO),
                Rect::new(400.0, SUELO - PISO, 200.0, GRUESO),
            ],
            ..Default::default()
        };
        for x in [390.0, 500.0, 610.0] {
            let mut c = Cuerpo::nuevo(vec2(x, SUELO));
            let mut alto = 0.0_f32;
            for k in 0..90 {
                c.paso(&nivel, &[], 0.0, k == 0, true);
                alto = alto.max(SUELO - c.pos.y);
            }
            assert!((80.0..92.0).contains(&alto), "sube {alto}");
            assert_eq!(c.pos.y, SUELO - PISO, "desde x = {x}");
        }
        // Corriendo se salta un hueco de 110 px en el mismo piso.
        let nivel = Nivel {
            numero: 1,
            ancho: 1000.0,
            rocas: vec![
                Rect::new(0.0, SUELO, 300.0, GRUESO),
                Rect::new(410.0, SUELO, 590.0, GRUESO),
                Rect::new(0.0, 700.0, 1000.0, GRUESO),
            ],
            ..Default::default()
        };
        let mut c = Cuerpo::nuevo(vec2(100.0, SUELO));
        for _ in 0..200 {
            let borde = c.pos.x > 295.0 - PIE && c.en_suelo && c.pos.x < 300.0;
            c.paso(&nivel, &[], 1.0, borde, true);
        }
        assert_eq!(c.pos.y, SUELO);
    }

    #[test]
    fn footing_tracks_horizontal_and_vertical_rocks_at_the_edge() {
        for i in 0..2 {
            let mut level = leer_original();
            let rock = level.moviles[i];
            let mut c = Cuerpo::nuevo(vec2(rock.x + rock.w + PIE - 1., rock.y));
            c.sobre = Some(i);
            for _ in 0..50 {
                let movement: Vec<_> = level.moviles.iter_mut().map(Movil::mover).collect();
                c.paso(&level, &movement, 0., false, false);
                let floor = level.footing(c).unwrap();
                assert!((floor.y - c.pos.y).abs() < 0.01);
                assert!((floor.right() - c.pos.x).abs() <= PIE);
            }
        }
    }

    #[test]
    fn los_niveles_generados_se_pueden_recorrer() {
        let o = leer_original();
        let mut antes = dificultad(1);
        for n in 2..=51 {
            let d = dificultad(n);
            assert!(d.0 >= antes.0 && d.1 >= antes.1 && d.2 <= antes.2 && d.3 >= antes.3);
            antes = d;
            let nivel = generar(&o, n, 1000 + n as u64);
            assert!(nivel.ancho >= o.ancho * d.0 && nivel.pollos.len() == d.1);
            for r in &nivel.rocas {
                assert!(r.x >= 0.0 && r.right() <= nivel.ancho + 0.01, "nivel {n}");
                assert!(pisos().contains(&r.y) && r.w >= 90.0, "nivel {n}");
                // Desde cada roca se puede caer (no toca las dos paredes).
                assert!(r.y >= SUELO || r.x > 1.0 || r.right() < nivel.ancho - 1.0);
            }
            assert!(alcanzables(&nivel).iter().all(|&b| b), "nivel {n}");
            assert!(nivel.roca_bajo(nivel.coipo).is_some());
            assert!(nivel.pollos.iter().all(|&p| nivel.roca_bajo(p).is_some()));
            assert!(
                nivel
                    .pollos
                    .iter()
                    .all(|p| (p.x - nivel.coipo.x).abs() > 500.0)
            );
            assert!(nivel.cajas.iter().all(|&c| nivel.roca_bajo(c).is_some()));
            assert!(
                nivel
                    .cajas
                    .iter()
                    .any(|c| (c.x - nivel.coipo.x).abs() < 500.0)
            );
            for m in &nivel.moviles {
                let (a, b) = if m.horizontal {
                    (m.desde, m.hasta + m.w)
                } else {
                    (m.x, m.x + m.w)
                };
                assert!(a >= 0.0 && b <= nivel.ancho + 0.01, "nivel {n}");
            }
        }
    }

    #[test]
    fn derribar_a_todos_los_pollos_pasa_al_nivel_siguiente() {
        let mut j = ProyectoNutria::nuevo();
        assert_eq!(j.nivel.numero, 1);
        // Keep this level-transition test independent of random evasive jumps.
        j.azar = Azar::nuevo(12345);
        j.pollos[0].dir = -1.;
        j.balas = BALAS;
        let pollo = j.pollos[0].cuerpo.pos;
        j.coipo = Cuerpo::nuevo(vec2(pollo.x - 300.0, SUELO));
        let dispara = Entrada {
            derecha: true,
            a_pulsado: true,
            ..Default::default()
        };
        j.paso(&dispara);
        for _ in 0..30 {
            j.paso(&Entrada::default());
        }
        assert_eq!(j.puntos(), 1, "el láser no derribó al pollo");
        for _ in 0..(3.0 / DT) as u32 {
            j.paso(&Entrada::default());
        }
        assert_eq!(j.nivel.numero, 2);
        assert_eq!(j.puntos(), 2);
        assert!(!j.terminado());
    }

    #[test]
    fn tres_disparos_terminan_la_partida() {
        let mut j = ProyectoNutria::nuevo();
        j.pollos.clear();
        for _ in 0..VIDAS {
            j.invulnerable = 0.0;
            let c = j.coipo.centro();
            j.lasers.push(Laser {
                pos: c - vec2(30.0, 0.0),
                vx: LASER_POLLO,
                del_pollo: true,
            });
            j.paso(&Entrada::default());
        }
        assert_eq!(j.vidas, 0);
        assert!(!j.terminado());
        for _ in 0..(1.5 / DT) as u32 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado());
    }
}
