// Scenery uses only the camera, never elapsed time. Stopping or reversing
// mid-course keeps every plane in exactly the same place in the world.
use super::Panel;
use crate::comun::WIDE;
use macroquad::prelude::*;

#[derive(Clone, Copy)]
enum Strip {
    Mesas,
    Sand,
    Hills,
    Forest,
    Pines,
    Gears,
}

impl Strip {
    fn source(self) -> Rect {
        // Trim the transparent gutters and the soft side edges of parallax.png.
        let (top, base) = match self {
            Self::Mesas => (44., 228.),
            Self::Sand => (288., 415.),
            Self::Hills => (452., 612.),
            Self::Forest => (636., 812.),
            Self::Pines => (858., 1007.),
            Self::Gears => (1040., 1209.),
        };
        Rect::new(12., top, 1230., base - top)
    }
}

pub struct Scenery {
    pub sky: Panel,
    pub factory: Panel,
    pub strips: Texture2D,
}

// Mirror adjacent copies at the same texel, even to the left of the origin.
fn repeat_start(offset: f32, width: f32) -> (f32, bool) {
    let phase = offset.rem_euclid(2. * width);
    if phase >= width {
        (width - phase, true)
    } else {
        (-phase, false)
    }
}

struct View<'a> {
    image: &'a Texture2D,
    camera: Vec2,
    bounds: Rect,
}

impl View<'_> {
    // Each plane uses a separate world period. Continue the opaque foot of the
    // strip below the horizon, including when a tall phone exposes more ground.
    fn plane(&self, strip: Strip, speed: f32, width: f32, height: f32, base: f32, tint: Color) {
        let r = self.bounds;
        let src = strip.source();
        let (offset, mut flip) = repeat_start(self.camera.x * speed, width);
        let mut x = r.x + offset;
        let y = base - (self.camera.y * speed * 0.38).clamp(-65., 65.);
        while x < r.right() {
            let draw = |top: f32, h: f32, source: Rect| {
                draw_texture_ex(
                    self.image,
                    x,
                    top,
                    tint,
                    DrawTextureParams {
                        source: Some(source),
                        dest_size: Some(vec2(width, h)),
                        flip_x: flip,
                        ..Default::default()
                    },
                );
            };
            draw(y - height, height, src);
            if y < r.bottom() {
                draw(
                    y,
                    r.bottom() - y,
                    Rect::new(src.x, src.bottom() - 5., src.w, 5.),
                );
            }
            x += width;
            flip = !flip;
        }
    }

    fn haze(&self, rgb: u32, alpha: f32) {
        let r = self.bounds;
        draw_rectangle(
            r.x,
            r.y,
            r.w,
            r.h,
            Color {
                a: alpha,
                ..Color::from_hex(rgb)
            },
        );
    }
}

impl Scenery {
    // The single sun or moon stays on screen. Only the deep sky has finite
    // travel. The ridges in front of it wrap indefinitely with the camera.
    fn sky(&self, panel: &Panel, cam: Vec2, bounds: Rect) {
        let size = vec2((bounds.h * 1.78).max(bounds.w), bounds.h) * 1.12;
        let spare = (size - bounds.size()) * 0.5;
        let drift = vec2((cam.x * 0.00048).atan() * 0.6, (cam.y * 0.001).atan() * 0.6);
        let offset = if bounds == WIDE {
            drift * spare
        } else {
            // Crop the sunset around the rally sun instead of stretching it.
            vec2(spare.x * 0.69 + drift.x * 32., drift.y * spare.y)
        };
        let pos = bounds.point() - spare - offset;
        panel.paint(Rect::new(pos.x, pos.y, size.x, size.y), WHITE);
    }

    fn view(&self, camera: Vec2, bounds: Rect) -> View<'_> {
        View {
            image: &self.strips,
            camera,
            bounds,
        }
    }

    pub fn rally(&self, cam: Vec2, view: Rect, floor: f32) {
        self.sky(&self.sky, cam, view);
        let v = self.view(cam, view);
        let base = floor - cam.y * 0.12;
        v.haze(0xffe6cf, 0.16);
        v.plane(
            Strip::Mesas,
            0.13,
            1240.,
            181.,
            base - 12.,
            Color::from_hex(0xe3e1ff),
        );
        v.haze(0xffd7bf, 0.13);
        // A jump reveals more of the near slope below its crest.
        let extra = (-cam.y * 0.75).max(0.);
        v.plane(
            Strip::Sand,
            0.36,
            910.,
            101. + extra,
            base + 13. + extra,
            WHITE,
        );
    }

    pub fn valley(&self, cam: Vec2, industrial: bool) {
        self.sky(
            if industrial { &self.factory } else { &self.sky },
            cam,
            WIDE,
        );
        let v = self.view(cam, WIDE);
        let strip = if industrial {
            Strip::Gears
        } else {
            Strip::Hills
        };
        v.haze(if industrial { 0x5191ac } else { 0xd3f5fc }, 0.18);
        v.plane(strip, 0.19, 1140., 161., 483., Color::from_hex(0xd4eaff));
        v.haze(0x8ed3ee, 0.12);
        v.plane(strip, 0.39, 1570., 177., 571., WHITE);
    }

    pub fn river(&self, cam: f32) {
        let camera = vec2(cam, 0.);
        self.sky(&self.sky, camera, WIDE);
        let v = self.view(camera, WIDE);
        v.haze(0xb7ecfc, 0.24);
        v.plane(
            Strip::Forest,
            0.23,
            1220.,
            169.,
            553.,
            Color::from_hex(0xc5eefe),
        );
    }

    pub fn park(&self, cam: f32) {
        let camera = vec2(cam, 0.);
        self.sky(&self.sky, camera, WIDE);
        let v = self.view(camera, WIDE);
        v.plane(
            Strip::Hills,
            0.22,
            1140.,
            130.,
            539.,
            Color::from_hex(0xc0edff),
        );
        v.haze(0xb6eaff, 0.19);
    }

    pub fn station(&self, cam: Vec2, indoor: bool) {
        self.sky(if indoor { &self.factory } else { &self.sky }, cam, WIDE);
        let v = self.view(cam, WIDE);
        v.plane(
            if indoor { Strip::Gears } else { Strip::Mesas },
            0.18,
            1350.,
            142.,
            520.,
            Color::from_hex(0xd1ddff),
        );
    }

    pub fn runner(&self, cam: Vec2, view: Rect, canyon: bool) {
        // Portrait has its own tall sky, already drawn by arcade_scene.
        if view == WIDE {
            self.sky(&self.sky, cam, view);
        }
        let v = self.view(cam, view);
        if canyon {
            let floor = if view == WIDE {
                view.h * 0.89
            } else {
                view.y + view.h * 0.82
            };
            v.plane(
                Strip::Mesas,
                0.12,
                1100.,
                158.,
                floor - 12.,
                Color::from_hex(0xe7dcf7),
            );
            v.haze(0xffe1cb, 0.13);
            v.plane(Strip::Sand, 0.29, 850., 96., floor + 15., WHITE);
        } else {
            v.plane(
                Strip::Pines,
                0.14,
                1320.,
                177.,
                view.y + view.h * 0.88,
                Color::from_hex(0xd5cafa),
            );
            v.haze(0xc68bdf, 0.12);
            v.plane(
                Strip::Pines,
                0.32,
                980.,
                144.,
                view.bottom() + 18.,
                Color::from_hex(0x947fca),
            );
        }
    }

    pub fn cells(&self, cam: Vec2, view: Rect) {
        self.sky(&self.sky, cam, view);
        // Distant flecks in the tissue follow both axes. Keep them softer
        // than the cells that can actually be collected.
        for (speed, spacing, radius) in [(0.15, 99., 3.), (0.31, 142., 6.)] {
            let shift = cam * speed;
            let start = (shift / spacing).floor();
            for i in 0..=(view.w / spacing).ceil() as i32 {
                for j in 0..=(view.h / spacing).ceil() as i32 {
                    let cell = start + vec2(i as f32, j as f32);
                    let seed = cell.dot(vec2(5.7, 23.1));
                    let p = (cell + vec2(0.5, 0.5) + vec2(seed.sin(), (seed * 1.5).cos()) * 0.39)
                        * spacing
                        - shift;
                    draw_circle(p.x, p.y, radius, Color::new(1., 0.59, 0.53, 0.105));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirrored_strips_keep_the_same_sample_across_seams() {
        let w = 910.;
        let sample = |x| {
            let (start, flip) = repeat_start(x, w);
            assert!((-w..=0.).contains(&start));
            if flip { w + start } else { -start }
        };
        for n in -32..=32 {
            let x = n as f32 * w;
            assert!((sample(x - 0.25) - sample(x + 0.25)).abs() < 0.01);
            assert!((sample(x) - sample(x + 50.)).abs() > 49.);
        }
    }
}
