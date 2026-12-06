#version 450
// Textured quads from the atlas (trs_render::Sprite), one instance per sprite; the six vertices of the unit quad come
// from a device-local buffer. Destination in drawable pixels, origin top left; source in atlas-page pixels. The page
// itself is the draw run's descriptor set.

layout(location = 0) in vec2 corner;      // unit quad, 0..1
layout(location = 1) in vec4 dst;         // x, y, w, h in drawable pixels
layout(location = 2) in vec4 src;         // x, y, w, h in atlas pixels
layout(location = 3) in vec4 color_tl;    // premultiplied RGBA tints per corner (XNA's VertexColors)
layout(location = 4) in vec4 color_tr;
layout(location = 5) in vec4 color_bl;
layout(location = 6) in vec4 color_br;

layout(push_constant) uniform Push {
    vec2 viewport;                        // drawable size in pixels
    vec2 atlas;                           // atlas page size in pixels
} push;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec4 v_color;

void main() {
    vec2 pixel = dst.xy + corner * dst.zw;
    // Vulkan clip space has y down, so pixel (0, 0) maps to (-1, -1) with no flip.
    gl_Position = vec4(pixel / push.viewport * 2.0 - 1.0, 0.0, 1.0);
    v_uv = (src.xy + corner * src.zw) / push.atlas;
    // The unit quad's corners are exactly 0 or 1: pick the corner's colour; the rasteriser interpolates between them.
    vec4 top = corner.x < 0.5 ? color_tl : color_tr;
    vec4 bottom = corner.x < 0.5 ? color_bl : color_br;
    v_color = corner.y < 0.5 ? top : bottom;
}
