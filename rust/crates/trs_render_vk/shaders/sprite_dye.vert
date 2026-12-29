#version 450
// Textured quads from the atlas (trs_render::Sprite), one instance per sprite; the six vertices of the unit quad come
// from a device-local buffer. Destination in drawable pixels, origin top left; source in atlas-page pixels. The page
// itself is the draw run's descriptor set.

layout(location = 0) in vec2 corner;      // unit quad, 0..1
layout(location = 1) in vec4 dst;         // x, y, w, h in drawable pixels (x, y: where the origin lands)
layout(location = 2) in vec4 src;         // x, y, w, h in atlas pixels
layout(location = 3) in vec4 color_tl;    // premultiplied RGBA tints per corner (XNA's VertexColors)
layout(location = 4) in vec4 color_tr;
layout(location = 5) in vec4 color_bl;
layout(location = 6) in vec4 color_br;
layout(location = 7) in vec4 flags;       // y, z: 1 when the texture is mirrored in x, in y (SpriteEffects)
layout(location = 8) in vec4 xform;       // cos, sin of the rotation; origin in destination pixels
layout(location = 9) in vec4 params;      // the sprite's pixel-shader parameters (plan 69, 7g1 d); the plain pass ignores them
layout(location = 10) in vec4 params_b;
layout(location = 11) in vec4 view;        // x = 1 in the flipped view (vanilla's FlipVertically; L3 part E)   // parameters 4-7 (plan 69, 7g2 d): the TileShader settings c4 and c5

layout(push_constant) uniform Push {
    vec2 viewport;                        // drawable size in pixels
    vec2 atlas;                           // atlas page size in pixels
} push;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec4 v_color;
layout(location = 2) out vec4 v_params;
layout(location = 3) out vec4 v_params_b;
layout(location = 4) out vec4 v_atlas;
layout(location = 5) out vec4 v_atlas_clamp;

void main() {
    // The corner relative to the origin, turned by the rotation (clockwise on screen, y down). With no rotation and
    // no origin, xform is (1, 0, 0, 0) and this is exactly dst.xy + corner * dst.zw.
    vec2 local = corner * dst.zw - xform.zw;
    vec2 turned = vec2(local.x * xform.x - local.y * xform.y, local.x * xform.y + local.y * xform.x);
    vec2 pixel = dst.xy + turned;
    // The flipped view (gravDir not 1, vanilla's FlipVertically; L3 part E): pixel y mirrors.
    if (view.x > 0.5) pixel.y = push.viewport.y - pixel.y;
    // Vulkan clip space has y down, so pixel (0, 0) maps to (-1, -1) with no flip.
    gl_Position = vec4(pixel / push.viewport * 2.0 - 1.0, 0.0, 1.0);
    // A mirrored texture flips the texture coordinates, not the geometry.
    vec2 texel = vec2(flags.y > 0.5 ? 1.0 - corner.x : corner.x, flags.z > 0.5 ? 1.0 - corner.y : corner.y);
    v_uv = (src.xy + texel * src.zw) / push.atlas;
    // The unit quad's corners are exactly 0 or 1: pick the corner's colour; the rasteriser interpolates between them.
    vec4 top = corner.x < 0.5 ? color_tl : color_tr;
    vec4 bottom = corner.x < 0.5 ? color_bl : color_br;
    v_color = corner.y < 0.5 ? top : bottom;
    v_params = params;
    // The dye passes (plan 69, 7g3 d): .xy the texcoord over the whole texture (vanilla's t0: SpriteBatch divides the source
    // rectangle by the texture's size, and uImageSize0 and uSourceRect are in the same terms), .z the sprite's dye block index
    // (flags.w). params is the whole texture's rectangle in atlas pixels (texture_rect in src/lib.rs).
    v_params_b = vec4((src.xy - params.xy + texel * src.zw) / params.zw, flags.w, 0.0);
    // The texture's rectangle in atlas uv (the origin and the size): a body that samples at a computed coordinate c reads
    // the atlas at v_atlas.xy + c * v_atlas.zw.
    v_atlas = vec4(params.xy / push.atlas, params.zw / push.atlas);
    // The texture's own texels: a coordinate outside the texture clamps to its edge texel (vanilla's clamp per texture), not to
    // the neighbouring texture in the shared atlas. The bounds are the centres of the first and last texels.
    v_atlas_clamp = vec4((params.xy + 0.5) / push.atlas, (params.xy + params.zw - 0.5) / push.atlas);
}
