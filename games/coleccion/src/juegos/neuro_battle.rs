// Neuro Battle (2015, GameJam Santo Tomás Concepción): una neurona verde nada en un tejido rojo y
// se une a las neuronas sueltas que toca con sus patas, que desde entonces giran con ella. Los
// enemigos salen de 17 generadores repartidos por el nivel cada 5 s, patrullan hasta un punto y
// persiguen a la neurona cuando está a menos de 15 unidades; si la tocan termina la partida, pero
// si chocan con otra neurona mueren las dos (con todo lo que cuelga de ella), y las neuronas de
// ataque unidas les disparan (cinco balas para matar uno). Se cuentan los segundos. Es el nivel
// del original (tools/niveles/neuro-battle.py): la misma arena, las mismas cuatro neuronas sueltas
// y los mismos generadores. Ya era sin fin y cada vez más difícil, porque los enemigos se van
// acumulando; lo único que cambia es que los generadores siguen clonando aunque muera el enemigo
// de la escena (en el original dejaban de salir). La tecla de soltar la última neurona y el zoom
// no están: la colección no tiene más botones.

use std::f32::consts::{FRAC_PI_2, TAU};

use macroquad::prelude::*;
use museo::{Boton, ConfigTactil, Cruceta};

use crate::comun::{ALTO, DT, Entrada, Ficha, Lienzo, Minijuego, Tile, WIDE, sonar};

pub const FICHA: Ficha = Ficha {
    slug: "neuro-battle",
    titulo: "Neuro Battle",
    artwork: (2, 2),
    unit: "s",
    hint: "Arrows to swim    X to rotate    Z to shoot",
    touch_hint: "Swim with the pad    B to rotate    A to shoot",
    anio: 2015,
    ayuda: "Swim with arrows, rotate with X and shoot with Z.",
    color: Color::new(0.72, 0.27, 0.15, 1.0),
    tactil: ConfigTactil {
        cruceta: Cruceta::Completa,
        botones: &[
            Boton {
                letra: "B",
                etiqueta: "ROTATE",
            },
            Boton {
                letra: "A",
                etiqueta: "SHOOT",
            },
        ],
        start: None,
        zonas: &[],
    },
    outlined: &[BALA],
    atlas: include_bytes!("../../assets/neuro-battle.png"),
    nuevo: || Box::new(NeuroBattle::nuevo()),
};

// Sprite slots in assets/neuro-battle.png.
const PULSE: [usize; 4] = [0, 8, 9, 10];
const BASICA: usize = 1;
const LARGA: usize = 2;
const DEFENSA: usize = 3;
const ATAQUE: usize = 4;
const VIRUS: [usize; 4] = [5, 6, 11, 12];
const BALA: usize = 7;

/// El nivel del original, en unidades de Unity con y hacia arriba.
const NIVEL: &str = include_str!("../../niveles/neuro-battle.txt");
/// Píxeles por unidad: la cámara ortográfica de tamaño 9 muestra 18 unidades de alto.
const PX: f32 = ALTO / 18.0;
// The original arena has positive y upwards.
const SCALE: Vec2 = vec2(PX, -PX);
/// BaseMovimiento, y la sensibilidad y gravedad de los ejes de Unity.
const NADO: f32 = 6.0;
const EJE: f32 = 3.0;
/// BaseRotacion: 100 grados por segundo.
const GIRO: f32 = 100.0 * TAU / 360.0;
/// Media caja de una neurona (1 × 1) y de un enemigo (0,73).
const CAJA: f32 = 0.5;
const CAJA_ENEMIGO: f32 = 0.365;
/// Distancia entre centros a la que se tocan las patas de dos neuronas.
const ALCANCE: f32 = 2.2;
/// La bala avanza una unidad por cuadro; se pierde a los 2 s (en el original seguía de largo).
const VEL_BALA: f32 = 60.0;
const VIDA_BALA: f32 = 2.0;
const CAJA_BALA: f32 = 0.42;
/// IA_Enemy: velocidad en x y en y, a qué distancia persigue, a cuánto del punto deja de
/// patrullar, a cuánto del jugador desaparece y cuánto se queda quieto.
const VEL_ENEMIGO: Vec2 = vec2(3.0, 1.5);
const PERSIGUE: f32 = 15.0;
const LLEGO: f32 = 4.0;
const DESAPARECE: f32 = 1.1;
const QUIETO: f32 = 5.0;
/// Aparicion: una neurona suelta cada 6 s.
const APARICION: f32 = 6.0;

struct Nivel {
    /// Interior de las paredes: x0, y0, x1, y1.
    arena: [f32; 4],
    jugador: Vec2,
    neuronas: Vec<(usize, Vec2)>,
    enemigo: (Vec2, u8),
    generadores: Vec<(Vec2, f32)>,
    aparicion: Vec<usize>,
}

fn celda(tipo: &str) -> usize {
    match tipo {
        "larga" => LARGA,
        "defensa" => DEFENSA,
        "ataque" => ATAQUE,
        _ => BASICA,
    }
}

fn leer_nivel() -> Nivel {
    let mut n = Nivel {
        arena: [0.0; 4],
        jugador: Vec2::ZERO,
        neuronas: Vec::new(),
        enemigo: (Vec2::ZERO, 5),
        generadores: Vec::new(),
        aparicion: Vec::new(),
    };
    for linea in NIVEL.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = linea.split_whitespace().collect();
        let f = |i: usize| c[i].parse::<f32>().expect("número del nivel");
        match c[0] {
            "arena" => n.arena = [f(1), f(2), f(3), f(4)],
            "jugador" => n.jugador = vec2(f(1), f(2)),
            "neurona" => n.neuronas.push((celda(c[1]), vec2(f(2), f(3)))),
            "enemigo" => n.enemigo = (vec2(f(1), f(2)), f(3) as u8),
            "generador" => n.generadores.push((vec2(f(1), f(2)), f(3))),
            "aparicion" => n.aparicion = c[1..].iter().map(|t| celda(t)).collect(),
            _ => panic!("línea del nivel desconocida: {linea}"),
        }
    }
    n
}

/// Un punto al azar en el rectángulo donde aparecen neuronas y puntos de patrulla (enteros, con
/// el máximo fuera, como Random.Range con enteros).
fn al_azar() -> Vec2 {
    vec2(
        rand::gen_range(-66, 19) as f32,
        rand::gen_range(-32, 18) as f32,
    )
}

/// Un paso hacia `objetivo` por separado en x y en y (IA_Enemy.Seguir): con menos de media
/// unidad de diferencia avanza a la derecha o hacia arriba.
fn seguir(p: &mut Vec2, objetivo: Vec2) {
    let signo = |d: f32| if d.round() >= 0.0 { 1.0 } else { -1.0 };
    p.x += signo(objetivo.x - p.x) * VEL_ENEMIGO.x * DT;
    p.y += signo(objetivo.y - p.y) * VEL_ENEMIGO.y * DT;
}

fn tocan(a: Vec2, b: Vec2, medio: f32) -> bool {
    (a.x - b.x).abs() < medio && (a.y - b.y).abs() < medio
}

/// Una neurona unida: cuelga de otra (`padre`, 0 es la del jugador) y gira con la del jugador.
struct Unida {
    id: u32,
    padre: u32,
    celda: usize,
    /// Dónde está respecto del jugador sin girar, y su propio giro.
    off: Vec2,
    giro: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Estado {
    Patrulla,
    Ataca,
    Quieto,
}

struct Enemigo {
    p: Vec2,
    vida: u8,
    punto: Vec2,
    estado: Estado,
    /// Hasta cuándo se queda quieto (tiempoQuietoCheck).
    quieto: f32,
    fase: f32,
}

pub struct NeuroBattle {
    arena: [f32; 4],
    generadores: Vec<(Vec2, f32)>,
    aparicion: Vec<usize>,
    plantilla: (Vec2, u8),
    p: Vec2,
    /// Los ejes Horizontal y Vertical, que aceleran y frenan como en Unity.
    eje: Vec2,
    giro: f32,
    unidas: Vec<Unida>,
    proximo_id: u32,
    sueltas: Vec<(usize, Vec2)>,
    enemigos: Vec<Enemigo>,
    /// El punto de patrulla del enemigo de la escena, que comparten sus clones.
    punto_comun: Vec2,
    /// Cuándo clona cada generador.
    clonan: Vec<f32>,
    /// Posición, velocidad y segundos de cada bala.
    balas: Vec<(Vec2, Vec2, f32)>,
    /// Dónde, hace cuánto y de qué color.
    estallidos: Vec<(Vec2, f32, Color)>,
    camara: Vec2,
    tiempo: f32,
    proxima_neurona: f32,
    /// Segundos desde que un enemigo tocó al jugador.
    muerto: Option<f32>,
}

impl NeuroBattle {
    fn nuevo() -> Self {
        let n = leer_nivel();
        let punto_comun = al_azar();
        let mut j = Self {
            arena: n.arena,
            clonan: vec![0.0; n.generadores.len()],
            generadores: n.generadores,
            aparicion: n.aparicion,
            plantilla: n.enemigo,
            p: n.jugador,
            eje: Vec2::ZERO,
            giro: 0.0,
            unidas: Vec::new(),
            proximo_id: 1,
            sueltas: n.neuronas,
            enemigos: Vec::new(),
            punto_comun,
            balas: Vec::new(),
            estallidos: Vec::new(),
            camara: n.jugador,
            tiempo: 0.0,
            proxima_neurona: APARICION,
            muerto: None,
        };
        j.clonar(n.enemigo.0, punto_comun);
        j
    }

    fn clonar(&mut self, p: Vec2, punto: Vec2) {
        self.enemigos.push(Enemigo {
            p,
            vida: self.plantilla.1,
            punto,
            estado: Estado::Patrulla,
            quieto: 0.0,
            fase: rand::gen_range(0.0, TAU),
        });
    }

    fn en_el_mundo(&self, n: &Unida) -> Vec2 {
        self.p + Vec2::from_angle(self.giro).rotate(n.off)
    }

    /// Saca una neurona unida y todas las que cuelgan de ella.
    fn romper(&mut self, id: u32) {
        let mut rotas = vec![id];
        while let Some(n) = self
            .unidas
            .iter()
            .find(|n| rotas.contains(&n.padre) && !rotas.contains(&n.id))
        {
            rotas.push(n.id);
        }
        for n in self.unidas.iter().filter(|n| rotas.contains(&n.id)) {
            self.estallidos.push((self.en_el_mundo(n), 0.0, SKYBLUE));
        }
        self.unidas.retain(|n| !rotas.contains(&n.id));
    }

    // Clamp the smoothed camera for the current aspect ratio. Leave room for
    // the HUD and thumbs when the player swims all the way into a corner.
    fn camera_offset(&self, view: Rect) -> Vec2 {
        let (top, bottom) = if view == WIDE {
            (84., 30.)
        } else {
            (106., 206.)
        };
        let [x0, y0, x1, y1] = self.arena;
        let min = view.point() + vec2(30., top);
        let max = view.point() + view.size() - vec2(30., bottom);
        let low = max - vec2(x1, y0) * SCALE;
        let high = min - vec2(x0, y1) * SCALE;
        // Center the entire arena if an unusually tall viewport can contain it.
        let middle = (low + high) * 0.5;
        let target = (min + max) * 0.5 - self.camara * SCALE;
        target.clamp(low.min(middle), high.max(middle))
    }
}

/// Una neurona con sus cuatro patas azules en cruz; `giro` en la pantalla.
fn dibujar_neurona(l: &Lienzo, celda: usize, p: Vec2, giro: f32, color: Color) {
    let azul = Color::new(0.18, 0.43, 0.88, color.a);
    let radio = 0.6 * PX;
    let pata = 1.45 * PX;
    for k in 0..4 {
        let d = Vec2::from_angle(giro + k as f32 * FRAC_PI_2);
        let (punta, horquilla) = (p + d * pata, p + d * (pata - 7.0));
        draw_line(p.x, p.y, punta.x, punta.y, 3.0, azul);
        for lado in [-1.0, 1.0] {
            let rama = punta + d.perp() * 6.0 * lado;
            draw_line(horquilla.x, horquilla.y, rama.x, rama.y, 2.0, azul);
        }
    }
    let side = if PULSE.contains(&celda) {
        2.5 * PX
    } else {
        radio * 2.1
    };
    l.sprite_ex(celda, p, side, giro, false, color);
}

impl Minijuego for NeuroBattle {
    fn paso(&mut self, e: &Entrada) {
        self.estallidos.retain_mut(|(_, t, _)| {
            *t += DT;
            *t < 0.4
        });
        if let Some(t) = &mut self.muerto {
            *t += DT;
            return;
        }
        self.tiempo += DT;

        // Los ejes van hacia la tecla a 3 por segundo, y al cambiar de sentido saltan a 0.
        let destino = vec2(
            e.derecha as i32 as f32 - e.izquierda as i32 as f32,
            e.arriba as i32 as f32 - e.abajo as i32 as f32,
        );
        for (eje, d) in [(&mut self.eje.x, destino.x), (&mut self.eje.y, destino.y)] {
            if *eje * d < 0.0 {
                *eje = 0.0;
            }
            *eje += (d - *eje).clamp(-EJE * DT, EJE * DT);
        }
        self.p += self.eje * NADO * DT;
        if e.b {
            self.giro -= GIRO * DT;
        }
        // Las paredes detienen a la neurona y a todas las que lleva unidas.
        let rot = Vec2::from_angle(self.giro);
        let (mut menor, mut mayor) = (Vec2::ZERO, Vec2::ZERO);
        for n in &self.unidas {
            let o = rot.rotate(n.off);
            (menor, mayor) = (menor.min(o), mayor.max(o));
        }
        let [x0, y0, x1, y1] = self.arena;
        let bajo = vec2(x0, y0) + CAJA - menor;
        let alto = vec2(x1, y1) - CAJA - mayor;
        if bajo.cmple(alto).all() {
            self.p = self.p.clamp(bajo, alto);
        }
        self.camara += (self.p - self.camara) * (10.0 * DT).min(1.0);

        // Cada neurona de ataque unida dispara una bala por cada vez que se aprieta.
        if e.a_pulsado {
            for n in self.unidas.iter().filter(|n| n.celda == ATAQUE) {
                let dir = Vec2::from_angle(self.giro + n.giro + FRAC_PI_2);
                self.balas.push((self.en_el_mundo(n), dir * VEL_BALA, 0.0));
                sonar("disparo");
            }
        }

        // Una neurona suelta que toca las patas de la del jugador o de una unida se une a ella.
        let mut i = 0;
        while i < self.sueltas.len() {
            let (celda, p) = self.sueltas[i];
            let padre = if p.distance(self.p) < ALCANCE {
                Some(0)
            } else {
                self.unidas
                    .iter()
                    .find(|n| p.distance(self.en_el_mundo(n)) < ALCANCE)
                    .map(|n| n.id)
            };
            match padre {
                Some(padre) => {
                    sonar("union");
                    self.sueltas.swap_remove(i);
                    self.unidas.push(Unida {
                        id: self.proximo_id,
                        padre,
                        celda,
                        off: Vec2::from_angle(-self.giro).rotate(p - self.p),
                        giro: -self.giro,
                    });
                    self.proximo_id += 1;
                }
                None => i += 1,
            }
        }
        self.proxima_neurona -= DT;
        if self.proxima_neurona <= 0.0 {
            self.proxima_neurona = APARICION;
            // Random.Range(0, 19): la última de la lista nunca sale.
            let celda = self.aparicion[rand::gen_range(0, self.aparicion.len() - 1)];
            self.sueltas.push((celda, al_azar()));
        }

        // Los generadores clonan al enemigo de la escena; los del primer lote todavía no tienen
        // punto de patrulla y se inventan uno, los siguientes comparten el suyo.
        for g in 0..self.generadores.len() {
            if self.tiempo >= self.clonan[g] {
                let (p, cada) = self.generadores[g];
                let punto = if self.tiempo <= DT {
                    al_azar()
                } else {
                    self.punto_comun
                };
                self.clonar(p, punto);
                self.clonan[g] = self.tiempo.floor() + cada;
            }
        }
        let (jugador, tiempo) = (self.p, self.tiempo);
        for z in &mut self.enemigos {
            let d = z.p.distance(jugador);
            if d <= PERSIGUE {
                z.estado = Estado::Ataca;
            }
            match z.estado {
                Estado::Ataca => {
                    seguir(&mut z.p, jugador);
                    if d <= DESAPARECE {
                        z.vida = 0;
                    }
                    if d >= PERSIGUE {
                        z.estado = Estado::Quieto;
                    }
                }
                Estado::Patrulla => {
                    // El punto no se renueva: al llegar, se queda ahí.
                    if z.p.distance(z.punto) > LLEGO {
                        seguir(&mut z.p, z.punto);
                    }
                }
                Estado::Quieto if tiempo >= z.quieto => {
                    z.quieto = tiempo + QUIETO;
                    z.estado = Estado::Patrulla;
                }
                Estado::Quieto => {}
            }
        }

        let enemigos = &mut self.enemigos;
        self.balas.retain_mut(|(p, v, t)| {
            *p += *v * DT;
            *t += DT;
            if let Some(z) = enemigos
                .iter_mut()
                .find(|z| z.vida > 0 && tocan(z.p, *p, CAJA_ENEMIGO + CAJA_BALA))
            {
                z.vida -= 1;
                return false;
            }
            *t < VIDA_BALA
        });
        // Un enemigo que toca una neurona muere con ella; si es la del jugador, se acabó.
        let toque = CAJA + CAJA_ENEMIGO;
        for k in 0..self.enemigos.len() {
            let z = self.enemigos[k].p;
            if self.enemigos[k].vida == 0 {
                continue;
            }
            if tocan(z, self.p, toque) {
                self.muerto = Some(0.0);
                self.estallidos.push((self.p, 0.0, LIME));
            } else if let Some(id) = self
                .unidas
                .iter()
                .find(|n| tocan(z, self.en_el_mundo(n), toque))
                .map(|n| n.id)
            {
                self.romper(id);
            } else if let Some(i) = self.sueltas.iter().position(|s| tocan(z, s.1, toque)) {
                self.estallidos
                    .push((self.sueltas.swap_remove(i).1, 0.0, SKYBLUE));
            } else {
                continue;
            }
            self.enemigos[k].vida = 0;
        }
        let est = &mut self.estallidos;
        self.enemigos.retain(|z| {
            if z.vida == 0 {
                sonar("virus");
                est.push((z.p, 0.0, MAROON));
            }
            z.vida > 0
        });
    }

    fn dibujar(&self, l: &Lienzo) {
        self.dibujar_vertical(l, WIDE);
    }

    fn dibujar_vertical(&self, l: &Lienzo, view: Rect) {
        let offset = self.camera_offset(view);
        let screen = |w: Vec2| w * SCALE + offset;
        l.scenery.cells(view.center() - offset, view);
        draw_rectangle(
            view.x,
            view.y,
            view.w,
            view.h,
            Color::new(0.09, 0.05, 0.27, 0.39),
        );
        let [x0, y0, x1, y1] = self.arena;
        let a = screen(vec2(x0, y1));
        let b = screen(vec2(x1, y0));
        membrane(l, view, a, b, self.tiempo);

        for (celda, p) in &self.sueltas {
            dibujar_neurona(l, *celda, screen(*p), 0.0, WHITE);
        }
        let opaco = Color::new(1.0, 1.0, 1.0, 1.0 - self.muerto.unwrap_or(0.0).min(1.0));
        for n in &self.unidas {
            let p = screen(self.en_el_mundo(n));
            dibujar_neurona(l, n.celda, p, -(self.giro + n.giro), WHITE);
        }
        let core = PULSE[(self.tiempo * 7.) as usize % PULSE.len()];
        dibujar_neurona(l, core, screen(self.p), -self.giro, opaco);

        for z in &self.enemigos {
            let celda = VIRUS[(self.tiempo * 6.0 + z.fase) as usize % VIRUS.len()];
            let color = if z.vida < self.plantilla.1 {
                Color::new(1.0, 0.6, 0.6, 1.0)
            } else {
                WHITE
            };
            let pt = screen(z.p);
            draw_circle(pt.x, pt.y, 0.59 * PX, Color::from_hex(0xffb66b));
            l.sprite_ex(celda, pt, 1.15 * PX, z.fase, false, color);
        }
        for (p, v, _) in &self.balas {
            let giro = -v.y.atan2(v.x) + FRAC_PI_2;
            l.sprite_ex(BALA, screen(*p), 0.8 * PX, giro, false, WHITE);
        }
        for (p, t, c) in &self.estallidos {
            let p = screen(*p);
            draw_circle_lines(
                p.x,
                p.y,
                10.0 + t * 90.0,
                4.0,
                Color {
                    a: 1.0 - t / 0.4,
                    ..*c
                },
            );
        }
    }

    fn puntos(&self) -> u32 {
        self.tiempo as u32
    }

    fn terminado(&self) -> bool {
        self.muerto.is_some_and(|t| t > 1.0)
    }
}

// Tile all the way out to the viewport, with the texture locked to the
// tissue rather than the camera. Top and bottom own the four corners.
fn membrane(l: &Lienzo, view: Rect, a: Vec2, b: Vec2, time: f32) {
    let wall = Rect::new(a.x, a.y, b.x - a.x, b.y - a.y);
    let outer = crate::ui::grow(wall, view.w.max(view.h));
    for strip in [
        Rect::new(outer.x, outer.y, outer.w, a.y - outer.y),
        Rect::new(outer.x, b.y, outer.w, outer.bottom() - b.y),
        Rect::new(outer.x, a.y, a.x - outer.x, wall.h),
        Rect::new(b.x, a.y, outer.right() - b.x, wall.h),
    ] {
        if let Some(r) = strip.intersect(view) {
            l.tile_in(strip, Tile::Tissue, view);
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.11, 0., 0.15, 0.36));
        }
    }
    // A warm, pulsing rim marks the actual collision boundary.
    for (depth, width, color) in [(11., 13., 0x5b1035), (7., 9., 0xdc3457), (3., 4., 0xffb06c)] {
        let r = crate::ui::grow(wall, depth);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, width, Color::from_hex(color));
    }
    for (origin, dir, span) in [
        (a, Vec2::X, wall.w),
        (a, Vec2::Y, wall.h),
        (b, -Vec2::X, wall.w),
        (b, -Vec2::Y, wall.h),
    ] {
        let count = (span / 74.).round() as usize;
        for i in 0..count {
            let p = origin + dir * (i as f32 + 0.5) * (span / count as f32);
            if !crate::ui::grow(view, 12.).contains(p) {
                continue;
            }
            let r = 4. + (time * 2.5 - i as f32 * 0.8).sin();
            draw_circle(p.x, p.y, r + 5., Color::new(1., 0.22, 0.33, 0.20));
            draw_circle(p.x, p.y, r, Color::from_hex(0xffc282));
            draw_circle(p.x - 1., p.y - 1., 1.8, WHITE);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn camera_stops_at_each_wall_and_keeps_the_player_clear_of_the_hud() {
        let mut j = NeuroBattle::nuevo();
        let [x0, y0, x1, y1] = j.arena;
        for view in [
            WIDE,
            Rect::new(0., 0., 540., 1199.),
            Rect::new(0., 0., 720., 960.),
        ] {
            for x in [x0 + CAJA, x1 - CAJA] {
                for y in [y0 + CAJA, y1 - CAJA] {
                    j.camara = vec2(x, y);
                    let offset = j.camera_offset(view);
                    let player = j.camara * SCALE + offset;
                    let side = player.x.min(view.w - player.x);
                    assert!((44.0..=46.0).contains(&side));
                    let (top, bottom) = if view == WIDE { (52., 0.) } else { (72., 171.) };
                    assert!(player.y >= top + 44. && player.y <= view.h - bottom - 44.);
                    // Swimming the last two units into the corner no longer scrolls the wall.
                    j.camara += (vec2(x0 + x1, y0 + y1) * 0.5 - j.camara).signum() * 2.;
                    assert_eq!(j.camera_offset(view), offset);
                }
            }
        }
        let tall = Rect::new(0., 0., 540., 2200.);
        let offset = j.camera_offset(tall);
        assert!((vec2(x0, y1) * SCALE + offset).y >= 0.);
        assert!((vec2(x1, y0) * SCALE + offset).y < tall.h);
    }

    fn quieto(p: Vec2) -> Enemigo {
        Enemigo {
            p,
            vida: 5,
            punto: p,
            estado: Estado::Patrulla,
            quieto: 0.0,
            fase: 0.0,
        }
    }

    #[test]
    fn empieza_en_el_nivel_del_original() {
        let j = NeuroBattle::nuevo();
        assert_eq!(
            (j.generadores.len(), j.sueltas.len(), j.aparicion.len()),
            (17, 4, 20)
        );
        assert_eq!(j.p, vec2(7.4, -24.4));
        // El primer cuadro clona un enemigo en cada generador.
        let mut j = j;
        j.paso(&Entrada::default());
        assert_eq!(j.enemigos.len(), 18);
    }

    #[test]
    fn se_une_dispara_cinco_balas_y_un_enemigo_en_el_jugador_termina() {
        let mut j = NeuroBattle::nuevo();
        (j.enemigos, j.clonan, j.proxima_neurona) = (Vec::new(), vec![1e9; 17], 1e9);
        j.sueltas = vec![
            (ATAQUE, j.p + vec2(0.0, 2.0)),
            (BASICA, j.p + vec2(0.0, 4.0)),
        ];
        j.paso(&Entrada::default());
        assert_eq!(
            j.unidas.len(),
            2,
            "la de ataque se une al jugador y la otra a ella"
        );
        assert_eq!(j.unidas[1].padre, j.unidas[0].id);
        // Lejos (más de 15 unidades) el enemigo se queda en su punto: cinco balas lo matan.
        j.enemigos.push(quieto(j.p + vec2(0.0, 20.0)));
        for k in 0..60 * 2 {
            let a = k % 10 == 0 && k < 50;
            j.paso(&Entrada {
                a_pulsado: a,
                ..Default::default()
            });
        }
        assert!(j.enemigos.is_empty() && j.balas.is_empty());
        // Uno que toca la de ataque se la lleva con la que cuelga de ella.
        j.enemigos.push(quieto(j.p + vec2(0.0, 2.2)));
        j.paso(&Entrada::default());
        assert!(j.unidas.is_empty() && j.enemigos.is_empty() && j.muerto.is_none());
        // Y uno cerca del jugador lo persigue hasta tocarlo.
        j.enemigos.push(quieto(j.p + vec2(3.0, 2.0)));
        for _ in 0..60 * 3 {
            j.paso(&Entrada::default());
        }
        assert!(j.terminado());
    }
}
