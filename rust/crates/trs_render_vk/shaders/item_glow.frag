#version 450
// The carried item's glow after a craft: vanilla's `MouseItem` pass (misc/m09.frag, the same maths) for a sprite of a UI batch.
// The picture's shape in one colour, added to what is below it (alpha 0). params: the colour, then the saturation.

layout(set = 0, binding = 0) uniform texture2D atlas;
layout(set = 0, binding = 1) uniform sampler atlas_sampler;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 2) in vec4 v_params;

layout(location = 0) out vec4 out_color;

void main() {
    float a = texture(sampler2D(atlas, atlas_sampler), v_uv).a;
    out_color = vec4(clamp(a * v_params.xyz * v_params.w, 0.0, 1.0), 0.0);
}
