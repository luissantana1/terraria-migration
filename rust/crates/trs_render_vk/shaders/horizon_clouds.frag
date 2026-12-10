#version 450
// Plan 69, 7g1 d: vanilla's `HorizonClouds` pass (PixelShader.xnb, pass 58; the ps_2_0 is object 62). Vanilla's maths:
// out = texel(s0, t0) * v0 * a, with a the alpha of the second sampler at (0.5, 0.5), on every channel. The port has no
// second texture: `a` is the sprite's first parameter (the user's decision for that value is pending, plan 69, "7g1 c
// status"). The operation order is vanilla's: (texel * colour) * a.

layout(set = 0, binding = 0) uniform texture2D atlas;
layout(set = 0, binding = 1) uniform sampler atlas_sampler;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 2) in vec4 v_params;

layout(location = 0) out vec4 out_color;

void main() {
    out_color = texture(sampler2D(atlas, atlas_sampler), v_uv) * v_color * v_params.x;
}
