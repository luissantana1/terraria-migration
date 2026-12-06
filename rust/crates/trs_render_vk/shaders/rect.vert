#version 450
// Solid rectangles in drawable pixels, origin top left (trs_render::Rect). One instance per rectangle; the six
// vertices of the unit quad come from a device-local buffer.

layout(location = 0) in vec2 corner;      // unit quad, 0..1
layout(location = 1) in vec4 rect;        // x, y, w, h in pixels
layout(location = 2) in vec4 color;       // straight RGBA

layout(push_constant) uniform Push {
    vec2 viewport;                        // drawable size in pixels
} push;

layout(location = 0) out vec4 v_color;

void main() {
    vec2 pixel = rect.xy + corner * rect.zw;
    // Vulkan clip space has y down, so pixel (0, 0) maps to (-1, -1) with no flip.
    gl_Position = vec4(pixel / push.viewport * 2.0 - 1.0, 0.0, 1.0);
    v_color = color;
}
