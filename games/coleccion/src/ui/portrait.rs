//! Touch layouts for the gallery, the wide games and full-height games. Drawing and
//! hit tests use the same logical coordinates, even as the browser chrome moves.
use super::*;
use museo::{Cruceta, Pantalla, Pulsados};

const CENTER: f32 = 270.;
const PAUSE_CENTER: Vec2 = vec2(490., 56.);
const BLUE: Color = Color::new(0.06, 0.21, 0.34, 1.);

#[derive(Clone, Copy)]
pub struct Layout {
    size: Vec2,
}

impl Layout {
    pub fn new(width: f32, height: f32) -> Self {
        let scale = (width / 540.).min(height / 960.);
        Self {
            size: vec2(width, height) / scale,
        }
    }
    fn extra(self) -> f32 {
        (self.size.y - 960.).max(0.)
    }
    fn center(self) -> Vec2 {
        vec2(CENTER, self.size.y * 0.5)
    }
    fn camera(self, target: Vec2) {
        set_camera(&Camera2D {
            target,
            zoom: vec2(2., 2.) / self.size,
            ..Default::default()
        });
    }
    pub fn modal(self) {
        self.camera(vec2(ANCHO, ALTO) * 0.5);
    }
    pub fn shade(self) {
        let corner = (vec2(ANCHO, ALTO) - self.size) * 0.5;
        draw_rectangle(corner.x, corner.y, self.size.x, self.size.y, SHADE);
    }
    fn background(self, g: &Gallery) {
        self.camera(self.center());
        clear_background(INK);
        let frame = &g.portrait;
        draw_texture_ex(
            frame,
            CENTER - self.size.x * 0.5,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(self.size),
                source: Some(Rect::new(
                    0.,
                    frame.height() * 0.52,
                    frame.width(),
                    frame.height() * 0.48,
                )),
                ..Default::default()
            },
        );
    }
    fn frame_scale(self) -> f32 {
        1. + self.extra() * 0.00045
    }
    fn tile(self, i: usize) -> Rect {
        let row = i / 4;
        let cols = (LISTA.len() - row * 4).min(4);
        let x = (i % 4) as f32 - (cols as f32 - 1.) / 2.;
        let y = 632. + self.extra() * 0.51 + row as f32 * (102. + self.extra() * 0.13);
        Rect::new(CENTER + x * 122. - 52., y, 104., 82. + self.extra() * 0.06)
    }
    fn play(self) -> Rect {
        Rect::new(123., 534. + self.extra() * 0.36, 294., 68.)
    }
    fn arrow(self, sign: f32) -> Vec2 {
        vec2(CENTER + sign * 205., 412. * self.frame_scale())
    }
    fn tool(self, sign: f32) -> Vec2 {
        vec2(CENTER + sign * 205., self.play().center().y)
    }
    // Express taps in the same menu regions used by keyboard/mouse navigation.
    // Preserve the swipe distance inside the window instead of snapping to a button.
    fn menu_point(self, pos: Vec2) -> Vec2 {
        for (sign, arrow, tool) in [(-1., PREV, MUTE), (1., NEXT, SETTINGS)] {
            if pos.distance(self.arrow(sign)) < 44. {
                return arrow.center();
            }
            if pos.distance(self.tool(sign)) < 42. {
                return tool.center();
            }
        }
        if self.play().contains(pos) {
            return PLAY.center();
        }
        for i in 0..LISTA.len() {
            if grow(self.tile(i), 6.).contains(pos) {
                return tile(i).center();
            }
        }
        if (103.0..375.).contains(&(pos.y / self.frame_scale())) {
            return vec2(
                480. + (pos.x - CENTER).clamp(-260., 260.),
                pos.y / self.frame_scale() - 30.,
            );
        }
        vec2(-1., -1.)
    }
    pub fn menu(self, g: &Gallery, index: usize, best: u32, slide: f32, sound: bool) {
        self.background(g);
        let (l, f) = (&g.canvases[index], &LISTA[index]);
        let scale = self.frame_scale();
        g.covers[index].paint(
            Rect::new(34. + slide * 14., 110. * scale, 472., 275. * scale),
            WHITE,
        );
        // Stretch only the empty space below the exhibit to fill taller phones.
        let split = 480. * scale;
        let half = g.portrait.height() / 2.;
        for (y, src, h) in [(0., 0., split), (split, half, self.size.y - split)] {
            draw_texture_ex(
                &g.portrait,
                0.,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(540., h)),
                    source: Some(Rect::new(0., src, g.portrait.width(), half)),
                    ..Default::default()
                },
            );
        }
        l.fit(
            f.titulo,
            vec2(CENTER, 400. * scale),
            27,
            262.,
            Color::from_hex(0x341c0b),
        );
        let label = if best == 0 {
            format!("{}", f.anio)
        } else {
            format!("{}   ·   BEST  {}", f.anio, score(f, best))
        };
        l.fit(
            &label,
            vec2(CENTER, 426. * scale),
            18,
            250.,
            Color::from_hex(0x6a3710),
        );
        for sign in [-1., 1.] {
            let p = self.arrow(sign);
            disc(p, 30., AMBER, false);
            chevron(p, vec2(sign, 0.), INK);
            disc(self.tool(sign), 29., BLUE, false);
        }
        speaker(self.tool(-1.), sound);
        let p = self.tool(1.);
        for (dy, dx) in [(-9., 5.), (0., -6.), (9., 6.)] {
            draw_line(p.x - 14., p.y + dy, p.x + 14., p.y + dy, 3., CREAM);
            draw_circle(p.x + dx, p.y + dy, 4., CREAM);
        }
        l.fit(
            f.touch_hint,
            vec2(CENTER, 503. + self.extra() * 0.27),
            21,
            494.,
            CREAM,
        );
        action(l, self.play(), "PLAY", false);
        for (i, entry) in LISTA.iter().enumerate() {
            let r = self.tile(i);
            rounded(offset(grow(r, 4.), 4.), 16., SHADE);
            if i == index {
                rounded(grow(r, 7.), 18., AMBER);
            }
            rounded(
                grow(r, 2.5),
                14.,
                if i == index {
                    CREAM
                } else {
                    Color::from_hex(0x7fa3be)
                },
            );
            rounded(r, 12., entry.color);
            let pop = if i == index { slide.abs() * 6. } else { 0. };
            g.canvases[i].icon(r.center(), r.h.min(98.) - 3. + pop);
        }
    }

    fn board(self) -> Rect {
        let y = 183. + self.extra() * 0.23;
        let width = self.size.x.min(680.);
        Rect::new(CENTER - width / 2., y, width, width * ALTO / ANCHO)
    }
    fn field(self) -> Rect {
        Rect::new(
            CENTER - self.size.x / 2.,
            88.,
            self.size.x,
            self.size.y - 88.,
        )
    }

    fn controls_y(self) -> f32 {
        self.size.y - 194. - self.extra() * 0.18
    }
    fn pad(self, f: &Ficha) -> Vec2 {
        if f.slug == "neuro-battle" {
            vec2(self.field().x + 99., self.size.y - 93.)
        } else {
            vec2(139., self.controls_y())
        }
    }
    fn key(self, f: &Ficha, i: usize) -> Vec2 {
        if f.slug == "neuro-battle" {
            let corner = vec2(self.field().right(), self.size.y);
            return corner - [vec2(66., 116.), vec2(179., 66.)][i];
        }
        if f.tactil.botones.len() == 1 {
            vec2(417., self.controls_y())
        } else {
            vec2(
                451. - i as f32 * 110.,
                self.controls_y() - 45. + i as f32 * 90.,
            )
        }
    }
    fn throttle(self) -> [Vec2; 3] {
        let field = self.field();
        let y = field.bottom() - 122. - self.extra() * 0.07;
        [
            vec2(field.x + 82., y),
            vec2(field.x + 208., y),
            vec2(field.right() - 102., y),
        ]
    }

    fn controls(self, f: &Ficha, p: Vec2, keys: &mut Pulsados) -> Option<Vec2> {
        let pause = if fullscreen(f) {
            vec2(self.field().right() - 50., 46.)
        } else {
            PAUSE_CENTER
        };
        if p.distance(pause) < if fullscreen(f) { 41. } else { 47. } {
            keys.start = true;
            return None;
        }
        if f.slug == "da-car" {
            let [left, right, gas] = self.throttle();
            keys.izquierda |= p.distance(left) < 63.;
            keys.derecha |= p.distance(right) < 63.;
            keys.botones[0] |= p.distance(gas) < 89.;
            return None;
        }
        if gift_board(f) {
            return board_point(self.field(), p);
        }
        let config = f.tactil;
        if config.cruceta == Cruceta::Ninguna {
            keys.botones[0] = true;
            return None;
        }
        let swim = f.slug == "neuro-battle";
        let v = p - self.pad(f);
        if v.length() < if swim { 106. } else { 132. } {
            if v.length() >= 19. {
                let horizontal = config.cruceta == Cruceta::Horizontal;
                if horizontal || v.x.abs() > v.y.abs() * 0.4142 {
                    keys.izquierda |= v.x < 0.;
                    keys.derecha |= v.x > 0.;
                }
                if !horizontal && v.y.abs() > v.x.abs() * 0.4142 {
                    keys.arriba |= v.y < 0.;
                    keys.abajo |= v.y > 0.;
                }
            }
            return None;
        }
        let count = config.botones.len();
        for (i, pressed) in keys.botones.iter_mut().enumerate().take(count) {
            let radius = if swim {
                58.
            } else if count == 1 {
                86.
            } else {
                69.
            };
            if p.distance(self.key(f, i)) < radius {
                *pressed = true;
                return None;
            }
        }
        if swim {
            return None;
        }
        let r = self.board();
        r.contains(p).then(|| (p - r.point()) * (ANCHO / r.w))
    }
    pub fn input(self, game: Option<usize>, modal: bool) -> (Pulsados, Option<Vec2>) {
        let mut keys = Pulsados::default();
        let mut point = None;
        for t in touches()
            .into_iter()
            .filter(|t| t.phase != TouchPhase::Cancelled)
        {
            let offset = t.position * (self.size.x / screen_width()) - self.size * 0.5;
            let p = self.center() + offset;
            let touch = if modal {
                Some(vec2(ANCHO, ALTO) * 0.5 + offset)
            } else if let Some(i) = game {
                self.controls(&LISTA[i], p, &mut keys)
            } else {
                Some(self.menu_point(p))
            };
            point = point.or(touch);
        }
        (keys, point)
    }

    pub fn game(self, g: &Gallery, screen: &Pantalla, p: &Partida, pressed: &Pulsados) {
        let (l, f) = (&g.canvases[p.indice], &LISTA[p.indice]);
        if fullscreen(f) {
            let field = self.field();
            if !direct(f) {
                let size = if f.slug == "da-car" {
                    self.size * (640. / self.size.x).max(880. / self.size.y)
                } else {
                    self.size
                };
                set_camera(&Camera2D {
                    target: size * 0.5,
                    zoom: vec2(2., 2.) / size,
                    ..Default::default()
                });
                p.juego
                    .dibujar_vertical(l, Rect::new(0., 0., size.x, size.y));
                self.camera(self.center());
                if f.slug == "da-car" {
                    self.rally_controls(l, pressed);
                } else {
                    self.draw_pad(l, f, pressed);
                }
            } else if let Some((column, world)) = p.juego.portrait_view(self.size.x / self.size.y) {
                set_camera(&Camera2D {
                    target: world.center(),
                    zoom: vec2(2., 2.) / world.size(),
                    ..Default::default()
                });
                arcade_scene(g, p, column, world);
                self.camera(self.center());
            } else {
                self.camera(self.center());
                winter_scene(g, p, field);
            }
            let x = field.right() - 50.;
            disc(vec2(x, 46.), 27., BLUE, pressed.start);
            for x in [x - 10., x + 3.] {
                rounded(Rect::new(x, 35., 7., 22.), 3., CREAM);
            }
            for (at, label, value) in [
                (field.x + 113., "SCORE", p.juego.puntos()),
                (field.x + 327., "BEST", p.record),
            ] {
                let y = 46.;
                rounded(Rect::new(at - 99., y - 25., 198., 50.), 24., INK);
                l.texto(label, vec2(at - 51., y), 19., AMBER);
                l.display(&hud_value(f, value), vec2(at + 36., y), 25., 108., CREAM);
            }
            return;
        }
        self.background(g);
        let board = self.board();
        disc(vec2(52., 56.), 33., f.color, false);
        l.icon(vec2(52., 56.), 60.);
        l.fit(f.titulo, vec2(CENTER, 56.), 33, 343., CREAM);
        disc(PAUSE_CENTER, 31., BLUE, pressed.start);
        for x in [478., 493.] {
            rounded(Rect::new(x, 44., 8., 24.), 3., CREAM);
        }
        let y = (board.y + 84.) / 2.;
        for (x, label, n) in [(144., "SCORE", p.juego.puntos()), (396., "BEST", p.record)] {
            rounded(Rect::new(x - 117., y - 29., 234., 58.), 24., BLUE);
            l.texto(label, vec2(x - 64., y), 18., AMBER);
            l.display(&score(f, n), vec2(x + 38., y), 23., 140., CREAM);
        }
        draw_rectangle(board.x, board.y - 4., board.w, board.h + 8., CREAM);
        screen.copiar_opaco(screen.textura(), board);

        let hint_y = (board.bottom() + self.controls_y() - 137.) / 2.;
        l.fit(f.touch_hint, vec2(CENTER, hint_y), 23, 495., CREAM);
        self.draw_pad(l, f, pressed);
    }

    fn rally_controls(self, l: &Lienzo, pressed: &Pulsados) {
        let [left, right, gas] = self.throttle();
        for (at, direction, active) in [
            (left, -Vec2::X, pressed.izquierda),
            (right, Vec2::X, pressed.derecha),
        ] {
            disc(at, 52., if active { AMBER } else { BLUE }, active);
            chevron(
                at + vec2(0., if active { 5. } else { 0. }),
                direction,
                if active { INK } else { CREAM },
            );
        }
        disc(gas, 71., AMBER, pressed.botones[0]);
        l.display(
            "GAS",
            gas + vec2(0., if pressed.botones[0] { 5. } else { 0. }),
            34.,
            110.,
            INK,
        );
    }

    fn draw_pad(self, l: &Lienzo, f: &Ficha, pressed: &Pulsados) {
        let config = f.tactil;
        let swim = f.slug == "neuro-battle";
        let scale = if swim { 0.68 } else { 1. };
        let pad = self.pad(f);
        if swim {
            draw_circle(pad.x, pad.y, 76., Color { a: 0.62, ..BLUE });
            draw_circle_lines(pad.x, pad.y, 76., 3., Color { a: 0.78, ..CREAM });
        } else {
            disc(pad, 111., BLUE, false);
        }
        for (d, down) in [
            (-Vec2::X, pressed.izquierda),
            (Vec2::X, pressed.derecha),
            (-Vec2::Y, pressed.arriba),
            (Vec2::Y, pressed.abajo),
        ] {
            if d.y != 0. && config.cruceta == Cruceta::Horizontal {
                continue;
            }
            let p = pad + d * 69. * scale;
            draw_circle(p.x, p.y, 34. * scale, if down { AMBER } else { INK });
            chevron(p, d, if down { INK } else { CREAM });
        }
        draw_circle(pad.x, pad.y, 18. * scale, INK);
        for (i, key) in config.botones.iter().enumerate() {
            let count = config.botones.len();
            let k = self.key(f, i);
            let down = pressed.botones[i];
            let radius = if swim {
                46.
            } else if count == 1 {
                76.
            } else {
                57.
            };
            disc(k, radius, if i == 0 { AMBER } else { TEAL }, down);
            let y = k.y + if down { 5. } else { 0. };
            l.texto(key.letra, vec2(k.x, y - 12. * scale), 42. * scale, INK);
            l.texto(
                key.etiqueta,
                vec2(k.x, y + 21. * scale),
                if swim { 16. } else { 18. },
                INK,
            );
        }
    }
}

pub fn fullscreen(f: &Ficha) -> bool {
    direct(f) || matches!(f.slug, "da-car" | "neuro-battle")
}

pub fn direct(f: &Ficha) -> bool {
    f.tactil.cruceta == Cruceta::Ninguna && f.tactil.botones.is_empty()
}

pub fn gift_board(f: &Ficha) -> bool {
    f.slug == "the-meaning-of-christmas"
}

// In landscape, retain the standalone port's 2:3 board, centered on the museum canvas.
pub const UPRIGHT: Rect = Rect::new(300., 0., 360., ALTO);

pub fn board_point(field: Rect, p: Vec2) -> Option<Vec2> {
    field
        .contains(p)
        .then(|| (p - field.point()) * vec2(ANCHO, ALTO) / field.size())
}

pub fn landscape(g: &Gallery, screen: &Pantalla, p: &Partida) {
    if let Some((column, world)) = p.juego.portrait_view(UPRIGHT.w / UPRIGHT.h) {
        g.canvases[p.indice].backdrop(crate::comun::WIDE);
        draw_rectangle(0., 0., ANCHO, ALTO, SHADE);
        screen.vista_en(world, UPRIGHT);
        arcade_scene(g, p, column, world);
        screen.vista(Vec2::ZERO);
    } else {
        winter_scene(g, p, UPRIGHT);
    }
}

fn arcade_scene(g: &Gallery, p: &Partida, column: usize, world: Rect) {
    let sheet = &g.upright;
    let w = sheet.width() * 0.25;
    let mut source = Rect::new(w * column as f32 + 4., 0., w - 8., sheet.height());
    // Crop the twilight sky around the moon to keep it round on tablets.
    if column == 3 {
        let aspect = world.w / world.h;
        let width = source.w.min(source.h * aspect);
        source.x += (source.w - width) * 0.5;
        source.w = width;
        source.h = width / aspect;
    }
    draw_texture_ex(
        sheet,
        world.x,
        world.y,
        WHITE,
        DrawTextureParams {
            source: Some(source),
            dest_size: Some(world.size()),
            ..Default::default()
        },
    );
    p.juego.dibujar_vertical(&g.canvases[p.indice], world);
}

fn winter_scene(g: &Gallery, p: &Partida, field: Rect) {
    let texture = &g.winter;
    let (w, h) = (texture.width(), texture.height());
    if field == UPRIGHT {
        // Frame the original mobile aspect with the snowy tree line.
        let crop_h = w * ALTO / ANCHO;
        draw_texture_ex(
            texture,
            0.,
            0.,
            Color::from_hex(0x53688a),
            DrawTextureParams {
                source: Some(Rect::new(0., h - crop_h, w, crop_h)),
                dest_size: Some(vec2(ANCHO, ALTO)),
                ..Default::default()
            },
        );
        draw_rectangle(field.x - 3., 0., field.w + 6., ALTO, INK);
    }
    // Keep the crescent circular on tall phones and squarer tablets by
    // stretching only the sky above it and the scenery below it.
    let height = field.bottom();
    let mid = height * 0.22;
    let half = 0.065 * h * field.w / w;
    let cuts = [
        (0., 0.),
        (0.155 * h, mid - half),
        (0.285 * h, mid + half),
        (h, height),
    ];
    for pair in cuts.windows(2) {
        let (a, y) = pair[0];
        let (b, end) = pair[1];
        draw_texture_ex(
            texture,
            field.x,
            y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(0., a, w, b - a)),
                dest_size: Some(vec2(field.w, end - y)),
                ..Default::default()
            },
        );
    }
    p.juego.dibujar_vertical(&g.canvases[p.indice], field);
}

fn disc(p: Vec2, radius: f32, color: Color, down: bool) {
    draw_circle(p.x, p.y + 6., radius + 4., INK);
    let y = p.y + if down { 5. } else { 0. };
    draw_circle(p.x, y, radius + 2.5, CREAM);
    draw_circle(p.x, y, radius, color);
}
fn chevron(p: Vec2, d: Vec2, c: Color) {
    let edge = p + d * 7.;
    for sign in [-1., 1.] {
        let a = p - d * 6. + d.perp() * 12. * sign;
        draw_line(a.x, a.y, edge.x, edge.y, 7., c);
        draw_circle(a.x, a.y, 3.5, c);
    }
    draw_circle(edge.x, edge.y, 3.5, c);
}
fn action(l: &Lienzo, r: Rect, label: &str, down: bool) {
    rounded(offset(grow(r, 3.), 7.), 29., Color::from_hex(0x9c4507));
    let r = offset(r, if down { 6. } else { 0. });
    rounded(grow(r, 3.), 29., CREAM);
    rounded(r, 26., AMBER);
    let p = vec2(r.x + 50., r.center().y);
    draw_triangle(
        p + vec2(-8., -14.),
        p + vec2(-8., 14.),
        p + vec2(13., 0.),
        INK,
    );
    l.texto(label, r.center(), 38., INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_targets_follow_the_art_at_phone_and_tablet_sizes() {
        for (w, h) in [(360., 640.), (390., 844.), (412., 915.), (768., 1024.)] {
            let layout = Layout::new(w, h);
            for i in 0..LISTA.len() {
                let r = layout.tile(i);
                assert!(r.bottom() <= layout.size.y && r.y > layout.play().bottom());
                assert!(tile(i).contains(layout.menu_point(r.center())));
                for j in 0..i {
                    assert!(!grow(r, 6.).overlaps(&grow(layout.tile(j), 6.)));
                }
            }
            assert!(PREV.contains(layout.menu_point(layout.arrow(-1.))));
            assert!(NEXT.contains(layout.menu_point(layout.arrow(1.))));
            assert!(MUTE.contains(layout.menu_point(layout.tool(-1.))));
            assert!(SETTINGS.contains(layout.menu_point(layout.tool(1.))));
            assert!(PLAY.contains(layout.menu_point(layout.play().center())));
        }
    }

    #[test]
    fn christmas_uses_the_whole_phone_without_virtual_controls() {
        let f = LISTA.iter().find(|f| gift_board(f)).unwrap();
        for (w, h) in [(360., 640.), (412., 915.), (768., 1024.)] {
            let layout = Layout::new(w, h);
            let field = layout.field();
            assert!((field.w - layout.size.x).abs() < 0.01 && field.bottom() == layout.size.y);
            let mut keys = Pulsados::default();
            for col in 0..8 {
                for y in [0.04, 0.5, 0.9] {
                    let uv = vec2((col as f32 + 0.5) / 8., y);
                    let p = field.point() + field.size() * uv;
                    let mapped = layout.controls(f, p, &mut keys).unwrap();
                    assert!(mapped.distance(uv * vec2(ANCHO, ALTO)) < 0.01);
                }
            }
            assert!(!keys.start && !keys.botones.iter().any(|b| *b));
            assert!(!keys.izquierda && !keys.derecha && !keys.arriba && !keys.abajo);
            assert!(
                layout
                    .controls(f, vec2(field.right() - 50., 46.), &mut keys)
                    .is_none()
            );
            assert!(keys.start);
        }
        assert_eq!(
            board_point(UPRIGHT, UPRIGHT.center()),
            Some(vec2(480., 270.))
        );
        assert!(board_point(UPRIGHT, vec2(50., 270.)).is_none());
    }

    #[test]
    fn one_touch_games_fill_the_view_and_reserve_pause() {
        for slug in [
            "super-happy-jump",
            "que-no-caiga",
            "retro-penal",
            "one-button-prototype",
        ] {
            let f = LISTA.iter().find(|f| f.slug == slug).unwrap();
            assert!(direct(f));
            let game = (f.nuevo)();
            for (w, h) in [(360., 640.), (412., 915.), (768., 1024.)] {
                let (_, view) = game.portrait_view(w / h).unwrap();
                assert!((view.w / view.h - w / h).abs() < 0.001);
                let layout = Layout::new(w, h);
                let field = layout.field();
                for p in [
                    field.point() + Vec2::ONE,
                    field.center(),
                    field.point() + field.size() - Vec2::ONE,
                ] {
                    let mut keys = Pulsados::default();
                    assert!(layout.controls(f, p, &mut keys).is_none());
                    assert!(keys.botones[0] && !keys.start);
                }
                let mut keys = Pulsados::default();
                layout.controls(f, vec2(field.right() - 50., 46.), &mut keys);
                assert!(keys.start && !keys.botones[0]);
            }
        }
    }

    #[test]
    fn neuro_battle_swims_rotates_and_shoots_together() {
        let f = LISTA.iter().find(|f| f.slug == "neuro-battle").unwrap();
        assert!(fullscreen(f) && !direct(f));
        for (w, h) in [(360., 640.), (412., 915.), (768., 1024.)] {
            let layout = Layout::new(w, h);
            let field = layout.field();
            let mut keys = Pulsados::default();
            for point in [
                layout.pad(f) + vec2(40., -40.),
                layout.key(f, 0),
                layout.key(f, 1),
            ] {
                assert!(field.contains(point));
                assert!(layout.controls(f, point, &mut keys).is_none());
            }
            assert!(keys.arriba && keys.derecha && !keys.izquierda && !keys.abajo);
            assert!(keys.botones[0] && keys.botones[1] && !keys.start);
            let mut pause = Pulsados::default();
            layout.controls(f, vec2(field.right() - 50., 46.), &mut pause);
            assert!(pause.start && !pause.botones[0] && !pause.botones[1]);
        }
    }

    #[test]
    fn rally_keeps_gas_and_lean_independent_of_pause() {
        let f = LISTA.iter().find(|f| f.slug == "da-car").unwrap();
        assert!(fullscreen(f) && !direct(f));
        for (w, h) in [(360., 640.), (412., 915.), (768., 1024.)] {
            let layout = Layout::new(w, h);
            let field = layout.field();
            let [left, right, gas] = layout.throttle();
            for (at, is_left) in [(left, true), (right, false)] {
                let mut keys = Pulsados::default();
                for p in [at, gas] {
                    assert!(field.contains(p));
                    assert!(layout.controls(f, p, &mut keys).is_none());
                }
                assert!(keys.botones[0] && !keys.start);
                assert_eq!((keys.izquierda, keys.derecha), (is_left, !is_left));
            }
            let mut keys = Pulsados::default();
            layout.controls(f, vec2(field.right() - 50., 46.), &mut keys);
            assert!(keys.start && !keys.botones[0]);
        }
    }

    #[test]
    fn playfield_taps_and_simultaneous_buttons_are_separate() {
        let layout = Layout::new(412., 915.);
        for f in LISTA {
            let mut keys = Pulsados::default();
            if fullscreen(f) {
                continue;
            }
            let config = f.tactil;
            assert!(layout.controls(f, PAUSE_CENTER, &mut keys).is_none());
            assert!(keys.start && !keys.botones[0]);
            let r = layout.board();
            let touch = layout.controls(f, r.center(), &mut keys);
            assert!(touch.unwrap().distance(vec2(480., 270.)) < 0.01);
            assert!(r.bottom() < layout.pad(f).y - 132.);
            assert!(
                layout
                    .controls(f, layout.pad(f) + vec2(64., -64.), &mut keys)
                    .is_none()
            );
            assert!(keys.derecha && !keys.izquierda);
            assert_eq!(keys.arriba, config.cruceta == Cruceta::Completa);
            for i in 0..config.botones.len() {
                assert!(layout.controls(f, layout.key(f, i), &mut keys).is_none());
                assert!(keys.derecha && keys.botones[i]);
            }
        }
    }
}
