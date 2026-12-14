// Museo Infinito: los prototipos del museo reunidos en un solo juego, cada uno convertido en una
// partida sin fin con su mecánica original y arte minimalista nuevo (tools/arte.py).
//
// Uso: coleccion [slug]   (con un slug, por ejemplo `coleccion iman`, empieza en ese juego)

mod comun;
mod juegos;
mod sonido;

use comun::{ALTO, ANCHO, DT, Entrada, Ficha, Lienzo, Minijuego};
use juegos::LISTA;
use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta, Pantalla, PasoFijo, Preferencias, Pulsados, Tactil};
use sonido::Sonido;

/// En el menú no hay controles en pantalla: las tarjetas se tocan.
const MENU: ConfigTactil = ConfigTactil {
    cruceta: Cruceta::Ninguna,
    botones: &[],
    start: None,
    zonas: &[],
};
const COLUMNAS: usize = 4;
/// Segundos que se ve la ayuda al empezar y que hay que esperar para empezar otra partida.
const AYUDA: f32 = 3.0;
const ESPERA_FIN: f32 = 0.6;

fn window_conf() -> Conf {
    Conf {
        window_title: "Museo Infinito".to_owned(),
        window_width: ANCHO as i32,
        window_height: ALTO as i32,
        ..Default::default()
    }
}

struct Partida {
    indice: usize,
    juego: Box<dyn Minijuego>,
    record: u32,
    nuevo_record: bool,
    /// Segundos desde que empezó, y desde que terminó.
    jugado: f32,
    fin: Option<f32>,
}

impl Partida {
    fn nueva(indice: usize, preferencias: &Preferencias) -> Self {
        let ficha = &LISTA[indice];
        Self {
            indice,
            juego: (ficha.nuevo)(),
            record: preferencias.leer_entero(ficha.slug, 0).max(0) as u32,
            nuevo_record: false,
            jugado: 0.0,
            fin: None,
        }
    }
}

/// El ratón o el dedo apretado fuera de los controles, en la pantalla virtual. Con controles
/// táctiles se leen los dedos y no el ratón que el navegador simula con ellos.
fn puntero(pantalla: &Pantalla, tactil: &Tactil) -> Option<Vec2> {
    let arriba = tactil.juego_arriba();
    if tactil.activo {
        touches()
            .into_iter()
            .filter(|t| t.phase != TouchPhase::Cancelled && !tactil.en_control(t.position))
            .map(|t| pantalla.a_virtual(t.position, arriba))
            .next()
    } else {
        is_mouse_button_down(MouseButton::Left)
            .then(|| pantalla.a_virtual(mouse_position().into(), arriba))
    }
}

fn leer_entrada(p: &Pulsados, puntero: Option<Vec2>, antes: &Entrada) -> Entrada {
    let teclas = |ks: &[KeyCode]| ks.iter().any(|k| is_key_down(*k));
    let a = teclas(&[
        KeyCode::Z,
        KeyCode::J,
        KeyCode::LeftShift,
        KeyCode::RightShift,
    ]) || p.botones[1];
    let b = teclas(&[KeyCode::X, KeyCode::K, KeyCode::Space]) || p.botones[0];
    Entrada {
        izquierda: teclas(&[KeyCode::Left, KeyCode::A]) || p.izquierda,
        derecha: teclas(&[KeyCode::Right, KeyCode::D]) || p.derecha,
        arriba: teclas(&[KeyCode::Up, KeyCode::W]) || p.arriba,
        abajo: teclas(&[KeyCode::Down, KeyCode::S]) || p.abajo,
        a,
        b,
        a_pulsado: a && !antes.a,
        b_pulsado: b && !antes.b,
        puntero,
        toque: puntero.is_some() && antes.puntero.is_none(),
    }
}

/// La tarjeta `i` del menú.
fn tarjeta(i: usize) -> Rect {
    let (w, h, hueco) = (210.0, 118.0, 16.0);
    let x0 = (ANCHO - COLUMNAS as f32 * w - (COLUMNAS - 1) as f32 * hueco) / 2.0;
    let (col, fila) = ((i % COLUMNAS) as f32, (i / COLUMNAS) as f32);
    Rect::new(x0 + col * (w + hueco), 96.0 + fila * (h + 12.0), w, h)
}

fn dibujar_menu(lienzos: &[Lienzo], preferencias: &Preferencias, elegido: usize, con_sonido: bool) {
    clear_background(Color::from_hex(0x1d1b26));
    let l = &lienzos[0];
    l.texto("MUSEO INFINITO", vec2(ANCHO / 2.0, 42.0), 40.0, WHITE);
    l.texto(
        if con_sonido {
            "prototipos 2009-2015, ahora sin final · M: silenciar"
        } else {
            "prototipos 2009-2015, ahora sin final · M: activar el sonido"
        },
        vec2(ANCHO / 2.0, 74.0),
        18.0,
        GRAY,
    );
    for (i, ficha) in LISTA.iter().enumerate() {
        let r = tarjeta(i);
        draw_rectangle(r.x, r.y, r.w, r.h, ficha.color);
        if i == elegido {
            draw_rectangle_lines(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 4.0, WHITE);
        }
        lienzos[i].sprite(0, vec2(r.center().x, r.y + 44.0), 72.0);
        lienzos[i].texto(
            ficha.titulo,
            vec2(r.center().x, r.y + r.h - 18.0),
            16.0,
            WHITE,
        );
        let record = preferencias.leer_entero(ficha.slug, 0);
        if record > 0 {
            l.texto(
                &format!("récord {record}"),
                vec2(r.x + r.w - 44.0, r.y + 14.0),
                14.0,
                WHITE,
            );
        }
    }
    let ficha = &LISTA[elegido];
    l.texto(
        &format!("{} ({}) · {}", ficha.titulo, ficha.anio, ficha.ayuda),
        vec2(ANCHO / 2.0, 512.0),
        16.0,
        LIGHTGRAY,
    );
}

fn dibujar_partida(partida: &Partida, ficha: &Ficha, l: &Lienzo) {
    clear_background(BLACK);
    partida.juego.dibujar(l);
    let puntos = partida.juego.puntos().to_string();
    l.texto(
        &puntos,
        vec2(ANCHO / 2.0 + 2.0, 40.0),
        44.0,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    l.texto(&puntos, vec2(ANCHO / 2.0, 38.0), 44.0, WHITE);
    let banda = |y: f32, h: f32, alfa: f32| {
        draw_rectangle(0.0, y, ANCHO, h, Color::new(0.0, 0.0, 0.0, alfa))
    };
    if partida.jugado < AYUDA && partida.fin.is_none() {
        banda(ALTO - 44.0, 44.0, 0.5);
        l.texto(ficha.ayuda, vec2(ANCHO / 2.0, ALTO - 22.0), 18.0, WHITE);
    }
    if partida.fin.is_some() {
        banda(0.0, ALTO, 0.55);
        l.texto("FIN", vec2(ANCHO / 2.0, 170.0), 64.0, WHITE);
        l.texto(
            &format!("{} puntos", partida.juego.puntos()),
            vec2(ANCHO / 2.0, 240.0),
            36.0,
            WHITE,
        );
        let record = if partida.nuevo_record {
            "¡nuevo récord!".to_owned()
        } else {
            format!("récord: {}", partida.record)
        };
        l.texto(&record, vec2(ANCHO / 2.0, 286.0), 24.0, GOLD);
        l.texto(
            "toca o pulsa Espacio para jugar otra vez · Esc o MENÚ para volver",
            vec2(ANCHO / 2.0, 380.0),
            18.0,
            LIGHTGRAY,
        );
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
    let pantalla = Pantalla::nueva(ANCHO, ALTO);
    let fuente = load_ttf_font_from_bytes(include_bytes!(
        "../../../crates/construct2/fuentes/LiberationSans-Bold.ttf"
    ))
    .expect("la fuente viene en el ejecutable");
    let lienzos: Vec<Lienzo> = LISTA
        .iter()
        .map(|f| Lienzo::nuevo(f.atlas, fuente.clone()))
        .collect();
    let preferencias = Preferencias::de("coleccion");
    let mut tactil = Tactil::nuevo(MENU);
    let mut paso = PasoFijo::nuevo(DT as f64);
    let mut elegido = 0;
    let mut antes = Entrada::default();
    // Lo pulsado en frames sin pasos de lógica, para el paso siguiente.
    let mut pendiente = Entrada::default();
    let mut partida = std::env::args()
        .nth(1)
        .and_then(|slug| LISTA.iter().position(|f| f.slug == slug))
        .map(|i| Partida::nueva(i, &preferencias));
    // De qué juego son los controles en pantalla (None: los del menú).
    let mut controles_de = None;
    let mut sonido = Sonido::nuevo(&preferencias).await;

    loop {
        let jugando = partida.as_ref().map(|p| p.indice);
        if jugando != controles_de {
            let activo = tactil.activo;
            tactil = Tactil::nuevo(jugando.map_or(MENU, |i| LISTA[i].tactil));
            tactil.activo = activo;
            controles_de = jugando;
            sonido.cambiar(jugando.map(|i| LISTA[i].slug)).await;
        }
        if is_key_pressed(KeyCode::M) {
            sonido.alternar(&preferencias);
        }
        let pulsados = tactil.actualizar(&pantalla);
        let mut e = leer_entrada(&pulsados, puntero(&pantalla, &tactil), &antes);
        antes = e;
        let enter = is_key_pressed(KeyCode::Enter);

        match &mut partida {
            None => {
                let tecla = |ks: [KeyCode; 2]| ks.iter().any(|k| is_key_pressed(*k));
                let columnas = COLUMNAS as isize;
                let d = [
                    (tecla([KeyCode::Right, KeyCode::D]), 1),
                    (tecla([KeyCode::Left, KeyCode::A]), -1),
                    (tecla([KeyCode::Down, KeyCode::S]), columnas),
                    (tecla([KeyCode::Up, KeyCode::W]), -columnas),
                ]
                .iter()
                .filter(|(si, _)| *si)
                .map(|(_, d)| d)
                .sum::<isize>();
                elegido = (elegido as isize + d).rem_euclid(LISTA.len() as isize) as usize;
                if d != 0 {
                    sonido.efecto("elegir");
                }
                let tocada = e
                    .puntero
                    .filter(|_| e.toque)
                    .and_then(|p| (0..LISTA.len()).find(|&i| tarjeta(i).contains(p)));
                if let Some(i) = tocada {
                    elegido = i;
                }
                if tocada.is_some() || enter || e.a_pulsado || e.b_pulsado {
                    sonido.efecto("elegir");
                    partida = Some(Partida::nueva(elegido, &preferencias));
                    // Que el toque que eligió el juego no cuente como el primero de la partida.
                    pendiente = Entrada::default();
                    paso = PasoFijo::nuevo(DT as f64);
                }
                pantalla.vista(Vec2::ZERO);
                dibujar_menu(&lienzos, &preferencias, elegido, sonido.activo());
            }
            Some(p) => {
                let ficha = &LISTA[p.indice];
                if is_key_pressed(KeyCode::Escape) || pulsados.start {
                    elegido = p.indice;
                    partida = None;
                    next_frame().await;
                    continue;
                }
                let dt = get_frame_time();
                p.jugado += dt;
                if let Some(fin) = &mut p.fin {
                    *fin += dt;
                    if *fin > ESPERA_FIN && (e.accion() || enter) {
                        *p = Partida::nueva(p.indice, &preferencias);
                        p.jugado = AYUDA;
                    }
                } else {
                    e.a_pulsado |= pendiente.a_pulsado;
                    e.b_pulsado |= pendiente.b_pulsado;
                    e.toque |= pendiente.toque;
                    let pasos = paso.pasos();
                    pendiente = if pasos == 0 { e } else { Entrada::default() };
                    for _ in 0..pasos {
                        p.juego.paso(&e);
                        (e.a_pulsado, e.b_pulsado, e.toque) = (false, false, false);
                        if p.juego.terminado() {
                            break;
                        }
                    }
                    sonido.tocar_pedidos(pasos > 0);
                    if p.juego.terminado() {
                        p.fin = Some(0.0);
                        let puntos = p.juego.puntos();
                        if puntos > p.record {
                            preferencias.guardar_entero(ficha.slug, puntos as i32);
                            p.nuevo_record = true;
                        }
                        sonido.callar_continuos();
                        sonido.efecto(if p.nuevo_record { "record" } else { "fin" });
                    }
                }
                pantalla.vista(Vec2::ZERO);
                dibujar_partida(p, ficha, &lienzos[p.indice]);
            }
        }
        museo::presentar(&pantalla, &tactil, &pulsados);
        next_frame().await
    }
}
