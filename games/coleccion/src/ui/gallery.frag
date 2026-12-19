#version 100
precision mediump float;
varying mediump vec2 uv, point;
varying lowp vec4 tint;
uniform sampler2D Texture;
// Center, left and right lamp intensities, then portrait height scale (0 in landscape).
uniform lowp vec4 Lamps;

float glow(vec2 offset, vec2 radius) {
    vec2 d = offset / radius;
    return exp2(-dot(d, d) * 1.7);
}

void main() {
    vec4 texel = texture2D(Texture, uv) * tint;
    bool tall = Lamps.w > 0.;
    float center = tall ? 270. : 480.;
    float side = point.x < center ? Lamps.y : Lamps.z;
    vec2 p = vec2(abs(point.x - center), point.y);
    vec2 lamp = p - vec2(0., tall ? 127. : 78.);
    vec2 sconce = p - (tall ? vec2(241., 151.) : vec2(335., 101.));
    vec2 foot = p - (tall ? vec2(226., 494.) : vec2(334., 412.));
    float height = tall ? 252. : 236.;
    float depth = clamp(lamp.y / height, 0., 1.);
    float width = 25. + depth * 171.;
    float spread = lamp.x / width;
    float beam = smoothstep(-2., 9., lamp.y) * (1. - smoothstep(0.68, 1., depth))
               * (1. - smoothstep(0.52, 1.35, spread));
    float pool = glow(lamp - vec2(0., height), vec2(184., 32.));
    float bulb = glow(lamp, vec2(32., 10.));
    float halo = glow(lamp, vec2(60., 36.));
    float wall = glow(sconce - vec2(0., 28.), vec2(26., 55.));
    float sideBulb = glow(sconce, vec2(19., 8.));
    float reflection = glow(foot, vec2(65., 34.));
    if (!tall) {
        vec2 edge = p - vec2(466., 127.);
        wall += glow(edge - vec2(0., 62.), vec2(88., 113.));
        sideBulb += glow(edge, vec2(22., 9.));
    }

    // Shade the paint as well as the glass: the bulbs already have bright
    // highlights in the original art and need to lose light during the dips.
    float c = Lamps.x;
    float dim = (1. - c) * (0.84 * bulb + 0.27 * halo + 0.48 * beam + 0.25 * pool)
              + (1. - side) * (0.85 * sideBulb + 0.56 * wall + 0.43 * reflection);
    vec3 rgb = texel.rgb * max(0.15, 1. - dim);
    float light = c * (0.32 * halo + 0.24 * beam * (1. - depth) + 0.17 * pool)
                + side * (0.21 * wall + 0.14 * reflection);
    rgb += (1. - rgb) * vec3(1., 0.72, 0.31) * light;
    rgb += vec3(0.44, 0.36, 0.24) * (bulb * c*c + sideBulb * side*side);
    gl_FragColor = vec4(rgb, texel.a);
}
