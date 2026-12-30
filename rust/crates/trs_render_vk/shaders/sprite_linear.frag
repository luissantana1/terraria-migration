#version 450

// The plain sprite pass with LinearClamp (plan 70, 8b1: SpriteSampler::Linear). Same as sprite.frag except for the sampler,
// which is the atlas set's binding 2 (see atlas.rs). A run of sprites with this sampler binds this pipeline.

layout(set = 0, binding = 0) uniform texture2D atlas;          // one atlas page per draw run
layout(set = 0, binding = 2) uniform sampler atlas_linear;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 6) flat in vec4 v_bounds;

layout(location = 0) out vec4 out_color;

void main() {
    // Outside its texture a sprite reads the edge texel (vanilla's clamp per texture), not the neighbour on the page.
    // Premultiplied texel times premultiplied tint, as XNA's SpriteBatch does.
    out_color = texture(sampler2D(atlas, atlas_linear), clamp(v_uv, v_bounds.xy, v_bounds.zw)) * v_color;
}
