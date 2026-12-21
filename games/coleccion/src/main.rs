//! Brevi Museum. Pass a game slug to start directly in that exhibit.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod comun;
mod juegos;
mod sonido;
mod ui;

use comun::{ALTO, ANCHO, DT, Entrada, Minijuego};
use juegos::LISTA;
use macroquad::prelude::*;
use museo::{ConfigTactil, Cruceta, Pantalla, PasoFijo, Preferencias, Pulsados, Tactil};
use sonido::Sonido;
use ui::feedback::{Action, Button, Feedback};

/// En el menú no hay controles en pantalla: las tarjetas se tocan.
const MENU: ConfigTactil = ConfigTactil {
    cruceta: Cruceta::Ninguna,
    botones: &[],
    start: None,
    zonas: &[],
};
const ESPERA_FIN: f32 = 0.6;

fn window_conf() -> Conf {
    Conf {
        window_title: "Brevi Museum".to_owned(),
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
        (is_mouse_button_down(MouseButton::Left) || is_mouse_button_pressed(MouseButton::Left))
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

#[derive(Clone, Copy, PartialEq)]
enum Overlay {
    None,
    Pause,
    Audio,
}

fn cycle(index: usize, delta: i32, count: usize) -> usize {
    (index as i32 + delta).rem_euclid(count as i32) as usize
}

fn direction(
    positive: KeyCode,
    alt_positive: KeyCode,
    negative: KeyCode,
    alt_negative: KeyCode,
) -> i32 {
    i32::from(is_key_pressed(positive) || is_key_pressed(alt_positive))
        - i32::from(is_key_pressed(negative) || is_key_pressed(alt_negative))
}

impl Partida {
    fn update(
        &mut self,
        mut e: Entrada,
        pending: &mut Entrada,
        clock: &mut PasoFijo,
        sound: &mut Sonido,
        prefs: &Preferencias,
    ) {
        e.a_pulsado |= pending.a_pulsado;
        e.b_pulsado |= pending.b_pulsado;
        if pending.toque && e.puntero.is_none() {
            e.puntero = pending.puntero;
        }
        e.toque |= pending.toque;
        let steps = clock.pasos();
        *pending = if steps == 0 { e } else { Entrada::default() };
        for _ in 0..steps {
            self.juego.paso(&e);
            (e.a_pulsado, e.b_pulsado, e.toque) = (false, false, false);
            if self.juego.terminado() {
                break;
            }
        }
        sound.tocar_pedidos(steps > 0);
        if self.juego.terminado() {
            self.fin = Some(0.);
            let score = self.juego.puntos();
            if score > self.record {
                prefs.guardar_entero(LISTA[self.indice].slug, score as i32);
                self.nuevo_record = true;
            }
            sound.pause(true);
            sound.efecto(if self.nuevo_record { "record" } else { "fin" });
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand((macroquad::miniquad::date::now() * 1000.) as u64);
    let screen = Pantalla::nueva(ANCHO, ALTO);
    let gallery = ui::Gallery::load();
    let prefs = Preferencias::de("coleccion");
    let mut sound = Sonido::nuevo(&prefs).await;
    let mut touch = Tactil::nuevo(MENU);
    let mut clock = PasoFijo::nuevo(DT as f64);
    let mut previous = Entrada::default();
    let mut pending = Entrada::default();
    let mut current = std::env::args()
        .nth(1)
        .and_then(|slug| LISTA.iter().position(|f| f.slug == slug))
        .map(|i| Partida::nueva(i, &prefs));
    let mut selected = current.as_ref().map_or(0, |p| p.indice);
    let mut best = prefs.leer_entero(LISTA[selected].slug, 0).max(0) as u32;
    let mut overlay = Overlay::None;
    let mut focus = 0;
    let mut music_for = None;
    let mut controls_for = None;
    let mut feedback = Feedback::default();
    let mut swipe: Option<Vec2> = None;
    let mut drag = None;
    let mut wait_release = false;
    let mut was_vertical = None;
    loop {
        let game = current.as_ref().map(|p| p.indice);
        let playing = overlay == Overlay::None && current.as_ref().is_some_and(|p| p.fin.is_none());
        let controls = game.filter(|_| playing);
        if controls_for != controls {
            let active = touch.activo;
            touch = Tactil::nuevo(controls.map_or(MENU, |i| LISTA[i].tactil));
            touch.activo = active;
            controls_for = controls;
            pending = Entrada::default();
            clock = PasoFijo::nuevo(DT as f64);
        }
        if music_for != game {
            sound.cambiar(game.map(|i| LISTA[i].slug)).await;
            music_for = game;
        }
        let buttons = touch.actualizar(&screen);
        let vertical = touch.activo && screen_height() > screen_width() && screen_width() > 0.;
        let portrait = vertical.then(|| ui::portrait::Layout::new(screen_width(), screen_height()));
        if was_vertical
            .replace(vertical)
            .is_some_and(|v| v != vertical)
        {
            swipe = None;
            drag = None;
            pending = Entrada::default();
            wait_release = true;
        }
        let (buttons, pointer) = if let Some(layout) = portrait {
            layout.input(
                game,
                overlay != Overlay::None || current.as_ref().is_some_and(|p| p.fin.is_some()),
            )
        } else {
            (buttons, puntero(&screen, &touch))
        };
        let mut e = leer_entrada(&buttons, pointer, &previous);
        let hover = (!touch.activo).then(|| screen.a_virtual(mouse_position().into(), false));
        let moved = mouse_delta_position().length_squared() > 0. && !touch.activo;
        let released = previous.puntero.filter(|_| e.puntero.is_none());
        previous = e;
        if wait_release {
            wait_release = e.puntero.is_some() || e.a || e.b;
            e.puntero = None;
            e.toque = false;
            e.a = false;
            e.b = false;
            e.a_pulsado = false;
            e.b_pulsado = false;
        }
        let click = e.puntero.filter(|_| e.toque);
        let hit = |r: Rect| click.is_some_and(|p| r.contains(p));
        let confirm = is_key_pressed(KeyCode::Enter) || e.a_pulsado || e.b_pulsado;
        let esc = is_key_pressed(KeyCode::Escape);
        let dx = direction(KeyCode::Right, KeyCode::D, KeyCode::Left, KeyCode::A);
        let dy = direction(KeyCode::Down, KeyCode::S, KeyCode::Up, KeyCode::W);
        let dt = get_frame_time();
        let held =
            e.puntero.is_some() || e.a || e.b || buttons.start || is_key_down(KeyCode::Enter);
        let command = feedback.advance(dt, held);
        let mut navigate = None;
        let pad = if playing && !ui::portrait::direct(&LISTA[selected]) {
            buttons
        } else {
            Pulsados::default()
        };
        if feedback.pad(dt, &pad) {
            sound.efecto("tecla");
        }
        let mute = is_key_pressed(KeyCode::M);
        if mute && !feedback.waiting() {
            feedback.press(if overlay == Overlay::Audio {
                Button::Audio(2)
            } else {
                Button::Mute
            });
            sound.alternar(&prefs);
            sound.efecto("elegir");
        }
        if let Some(action) = command {
            match action {
                Action::Play | Action::Retry => {
                    current = Some(Partida::nueva(selected, &prefs));
                    overlay = Overlay::None;
                    sound.pause(false);
                }
                Action::Settings => overlay = Overlay::Audio,
                Action::CloseAudio => {
                    overlay = if current.is_some() {
                        Overlay::Pause
                    } else {
                        Overlay::None
                    }
                }
                Action::Pause => overlay = Overlay::Pause,
                Action::Resume => {
                    sound.pause(false);
                    overlay = Overlay::None;
                }
                Action::Leave => {
                    best = prefs.leer_entero(LISTA[selected].slug, 0).max(0) as u32;
                    current = None;
                    overlay = Overlay::None;
                }
            }
            drag = None;
            swipe = None;
            focus = 0;
            wait_release = held;
        } else if feedback.waiting() {
            // Keep drawing the pressed button without processing the tap twice.
        } else if overlay == Overlay::Audio {
            if dy != 0 {
                sound.efecto("elegir");
            }
            focus = cycle(focus, dy, 4);
            if e.puntero.is_none() {
                drag = None;
            }
            for i in 0..2 {
                if hit(ui::slider(i)) {
                    drag = Some(i);
                    feedback.press(Button::Audio(i));
                    if i == 0 {
                        sound.efecto("tecla");
                    }
                    focus = i;
                }
                if let Some(p) = e.puntero.filter(|_| drag == Some(i)) {
                    sound.adjust(i, ui::tick(p.x), &prefs);
                    if i == 1 && e.toque {
                        sound.efecto("elegir");
                    }
                } else if focus == i && dx != 0 {
                    feedback.press(Button::Audio(i));
                    sound.adjust(i, sound.level(i) + dx * 5, &prefs);
                    if i == 1 {
                        sound.efecto("elegir");
                    }
                }
            }
            if hit(ui::slider(2)) || (focus == 2 && confirm) {
                focus = 2;
                feedback.press(Button::Audio(2));
                sound.alternar(&prefs);
                sound.efecto("elegir");
            }
            if esc || hit(ui::BACK) || (focus == 3 && confirm) {
                navigate = Some((Button::Back, Action::CloseAudio));
            }
        } else if let Some(p) = &mut current {
            if overlay == Overlay::Pause || p.fin.is_some() {
                let ended = p.fin.is_some();
                let count = if ended { 2 } else { 3 };
                let old = focus;
                focus = cycle(focus, dy, count);
                let mut activate = confirm;
                for i in 0..count {
                    let rect = ui::option(i + usize::from(ended));
                    if moved && hover.is_some_and(|pos| rect.contains(pos)) {
                        focus = i;
                    }
                    if hit(rect) {
                        focus = i;
                        activate = true;
                    }
                }
                if old != focus && dy != 0 && !activate {
                    sound.efecto("elegir");
                }
                if let Some(t) = &mut p.fin {
                    *t += dt;
                    if esc || (*t >= ESPERA_FIN && activate) {
                        focus = if esc { 1 } else { focus };
                        let action = if focus == 1 {
                            Action::Leave
                        } else {
                            Action::Retry
                        };
                        navigate = Some((Button::Option(focus + 1), action));
                    }
                } else if esc || activate {
                    if esc {
                        focus = 0;
                    }
                    let action = [Action::Resume, Action::Settings, Action::Leave][focus];
                    navigate = Some((Button::Option(focus), action));
                }
            } else if esc
                || (portrait.is_none() && hit(ui::PAUSE))
                || buttons.start
                || is_key_pressed(KeyCode::P)
            {
                sound.pause(true);
                navigate = Some((Button::Pause, Action::Pause));
            } else {
                if portrait.is_none() && touch.activo && ui::portrait::gift_board(&LISTA[p.indice])
                {
                    e.puntero = e
                        .puntero
                        .and_then(|pos| ui::portrait::board_point(ui::portrait::UPRIGHT, pos));
                }
                p.update(e, &mut pending, &mut clock, &mut sound, &prefs);
                if p.fin.is_some() {
                    focus = 0;
                }
            }
        } else {
            let old = selected;
            let mut delta = dx + dy;
            if hit(ui::PREV) {
                delta = -1;
            }
            if hit(ui::NEXT) {
                delta = 1;
            }
            if let Some(start) = click.filter(|p| Rect::new(214., 76., 530., 265.).contains(*p)) {
                swipe = Some(start);
            }
            if let Some(end) = released
                && let Some(start) = swipe.take()
            {
                let travel = end - start;
                if travel.x.abs() > 48. && travel.x.abs() > travel.y.abs() {
                    delta = if travel.x < 0. { 1 } else { -1 };
                }
            }
            if delta != 0 {
                feedback.press(if delta < 0 {
                    Button::Prev
                } else {
                    Button::Next
                });
            }
            selected = cycle(selected, delta, LISTA.len());
            for i in 0..LISTA.len() {
                if hit(ui::tile(i)) {
                    feedback.press(Button::Exhibit(i));
                    if i == old {
                        sound.efecto("elegir");
                    }
                    selected = i;
                }
            }
            if selected != old {
                best = prefs.leer_entero(LISTA[selected].slug, 0).max(0) as u32;
                feedback.select(if delta < 0 || (delta == 0 && selected < old) {
                    -1.
                } else {
                    1.
                });
                sound.efecto("elegir");
            }
            if hit(ui::MUTE) && !mute {
                feedback.press(Button::Mute);
                sound.alternar(&prefs);
                sound.efecto("elegir");
            } else if hit(ui::SETTINGS) || is_key_pressed(KeyCode::Tab) {
                navigate = Some((Button::Settings, Action::Settings));
            } else if confirm || hit(ui::PLAY) {
                navigate = Some((Button::Play, Action::Play));
            }
        }
        if let Some((button, action)) = navigate {
            sound.efecto(action.sound());
            feedback.queue(button, action);
        }
        sound.mix(
            dt,
            feedback.switching_track() || current.as_ref().map(|p| p.indice) != game,
        );
        let l = &gallery.canvases[selected];
        let f = &LISTA[selected];
        screen.vista(Vec2::ZERO);
        clear_background(BLACK);
        if let Some(p) = &current {
            if touch.activo && portrait.is_none() && ui::portrait::direct(f) {
                ui::portrait::landscape(&gallery, &screen, p);
            } else if portrait.is_none() || !ui::portrait::fullscreen(f) {
                p.juego.dibujar(l);
            }
            if let Some(layout) = portrait {
                layout.game(&gallery, &screen, p, &feedback);
            }
            if p.fin.is_some() {
                ui::dim(portrait);
                ui::results(l, f, p, focus, &feedback);
            } else if overlay == Overlay::Pause {
                ui::dim(portrait);
                ui::pause_menu(l, f, focus, touch.activo, &feedback);
            } else if portrait.is_none() && overlay == Overlay::None {
                ui::hud(l, f, p.juego.puntos(), &feedback);
            }
        } else {
            if let Some(layout) = portrait {
                layout.menu(&gallery, selected, best, &feedback, sound.activo());
            } else {
                gallery.menu(
                    selected,
                    best,
                    touch.activo,
                    &feedback,
                    hover,
                    sound.activo(),
                );
            }
        }
        if overlay == Overlay::Audio {
            ui::dim(portrait);
            ui::audio(l, &sound, focus, &feedback);
        }
        if portrait.is_some() {
            set_default_camera();
        } else if playing
            && overlay == Overlay::None
            && current.as_ref().is_some_and(|p| p.fin.is_none())
        {
            screen.presentar(false);
            if touch.activo && !ui::portrait::direct(f) {
                ui::portrait::landscape_controls(l, f, touch.disposicion(), &feedback);
            }
        } else {
            screen.presentar(false);
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprite_sheets_have_every_game_frame_and_selector_icon() {
        for game in LISTA {
            let last = match game.slug {
                "que-no-caiga" => 8,
                "da-car" => 10,
                "super-happy-jump" => 13,
                "go-ball" | "retro-penal" | "the-meaning-of-christmas" => 11,
                "neuro-battle" => 12,
                "one-button-prototype" | "proyecto-nutria" | "iman" => 14,
                "the-electric-eel-attack" => 24,
                slug => panic!("Missing sprite layout for {slug}"),
            };
            let sheet = Image::from_file_with_format(game.atlas, Some(ImageFormat::Png)).unwrap();
            assert_eq!(sheet.width, 512, "{}", game.slug);
            assert_eq!(sheet.height % 128, 0);
            let pixels = sheet.get_image_data();
            let extra = if game.slug == "iman" { 28..32 } else { 0..0 };
            for slot in (0..=last).chain([15]).chain(extra) {
                let start = (slot / 4 * 512 + slot % 4) * 128;
                let visible = (0..128).any(|row| {
                    let x = start + row * 512;
                    pixels
                        .get(x..x + 128)
                        .is_some_and(|line| line.iter().any(|p| p[3] > 0))
                });
                assert!(visible, "{} missing sprite {slot}", game.slug);
            }
        }
    }

    #[test]
    fn character_outlines_stay_in_the_selected_cells() {
        for game in LISTA.iter().filter(|game| !game.outlined.is_empty()) {
            let source = Image::from_file_with_format(game.atlas, Some(ImageFormat::Png)).unwrap();
            let painted = game.sprites();
            let mut changed = std::collections::HashSet::new();
            for (i, (before, after)) in source
                .get_image_data()
                .iter()
                .zip(painted.get_image_data())
                .enumerate()
            {
                if before != after {
                    assert!(before[3] < 128 && after[3] > before[3], "{}", game.slug);
                    changed.insert((i / 512 / 128) * 4 + (i % 512 / 128));
                }
            }
            assert!(!changed.contains(&15));
            assert_eq!(
                changed,
                game.outlined.iter().copied().collect(),
                "{}",
                game.slug
            );
        }
    }

    #[test]
    fn gallery_matches_games_and_wraps() {
        let count = LISTA.len();
        assert_eq!(cycle(0, -1, count), count - 1);
        assert_eq!(cycle(count - 1, 1, count), 0);
        let mut slots = std::collections::HashSet::new();
        for (i, f) in LISTA.iter().enumerate() {
            let (sheet, cell) = f.artwork;
            assert!(sheet < 3 && cell < 4 && (sheet, cell) != (2, 3));
            assert!(slots.insert(f.artwork));
            let r = ui::tile(i);
            assert!(r.right() <= ANCHO && r.bottom() <= ALTO);
            assert!(!r.overlaps(&ui::PLAY));
            if i > 0 {
                assert!(!r.overlaps(&ui::tile(i - 1)));
            }
        }
    }
    #[test]
    fn volume_control_covers_full_range() {
        assert_eq!(ui::tick(301.), 0);
        assert_eq!(ui::tick(480.), 50);
        assert_eq!(ui::tick(660.), 100);
    }
}
