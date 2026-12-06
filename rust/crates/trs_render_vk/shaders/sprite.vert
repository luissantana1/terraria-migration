#version 450
// Textured quads from the atlas (trs_render::Sprite), one instance per sprite; the six vertices of the unit quad come
// from a device-local buffer. Destination in drawable pixels, origin top left; source in atlas-page pixels. The page
// itself is the draw run's descriptor set.

layout(location = 0) in vec2 corner;      // unit quad, 0..1
layout(location = 1) in vec4 dst;         // x, y, w, h in drawable pixels
layout(location = 2) in vec4 src;         // x, y, w, h in atlas pixels
layout(location = 3) in vec4 color;       // premultiplied RGBA tint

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
    v_color = color;
}
