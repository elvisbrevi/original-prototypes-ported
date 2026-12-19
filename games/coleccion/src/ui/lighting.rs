// The gallery frame and the paintings share the same light field. Work in
// virtual artwork coordinates, before the keypad and text are drawn.
use macroquad::prelude::*;
use macroquad::window::miniquad::{BlendFactor, BlendState, BlendValue, Equation};

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Model;
uniform mat4 Projection;
uniform lowp vec4 Lamps;
varying mediump vec2 uv, point;
varying lowp vec4 tint;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.);
    point = position.xy;
    if (Lamps.w > 0.) point.y /= Lamps.w;
    uv = texcoord;
    tint = color0 / 255.;
}"#;

pub struct Lighting(Option<Material>);

impl Lighting {
    pub fn new() -> Self {
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: include_str!("gallery.frag"),
            },
            MaterialParams {
                uniforms: vec![UniformDesc::new("Lamps", UniformType::Float4)],
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|err| {
            warn!("Gallery lights unavailable: {err}");
        })
        .ok();
        Self(material)
    }

    pub fn begin(&self, age: f32, scale: f32) {
        if let Some(material) = &self.0 {
            let time = get_time() as f32;
            let lamp = |lag: f32, phase: f32| {
                voltage(age - lag) * (1. + 0.025 * (time * 2.1 + phase).sin())
            };
            material.set_uniform(
                "Lamps",
                vec4(lamp(0., 0.), lamp(0.025, 1.), lamp(0.048, 3.), scale),
            );
            gl_use_material(material);
        }
    }

    pub fn finish(&self, age: f32, scale: f32) {
        gl_use_default_material();
        let (center, top, width, h) = if scale > 0. {
            (270., 136. * scale, 184., 230. * scale)
        } else {
            (480., 84., 170., 179.)
        };
        let time = get_time() as f32;
        for i in 0..29 {
            let t = (time * 0.105 + i as f32 * 0.376).fract();
            let x = ((i * 137 % 237) as f32 / 118.5 - 1.) * (width * (1. - t) + 25.);
            let y = top + h * (1. - t);
            let alpha = (t * std::f32::consts::PI).sin() * voltage(age) * 0.72;
            let radius = 0.6 + (i % 4) as f32 * 0.28;
            draw_circle(
                center + x + (time + i as f32).sin() * 5.,
                y,
                radius,
                Color::new(1., 0.95, 0.72, alpha),
            );
        }
    }
}

// A quick dip and a smaller after-flicker as each bulb warms back up.
// Never flash the whole frame, even when skipping rapidly between exhibits.
fn voltage(t: f32) -> f32 {
    if !(0.0..0.31).contains(&t) {
        return 1.;
    }
    let pulse = |at: f32, width: f32| (1. - ((t - at) / width).abs()).max(0.);
    1. - 0.62 * pulse(0.025, 0.065) - 0.34 * pulse(0.125, 0.04) + 0.15 * pulse(0.215, 0.095)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lamp_recovers_and_never_blacks_out() {
        for i in -20..400 {
            assert!((0.37..1.16).contains(&voltage(i as f32 * 0.001)));
        }
        assert!(voltage(0.025) < voltage(0.125) && voltage(0.125) < voltage(0.09));
        assert_eq!(voltage(0.4), 1.);
    }
}
