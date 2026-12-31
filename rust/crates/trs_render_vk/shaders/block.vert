#version 450
// A lit block of the ground in one sprite: vanilla draws it as nine pieces (or four), each in the light of its corner or side. The instance
// is that of sprite.vert; the sixteen numbers of the corner colours hold the pieces' colours instead (`trs_render::block_corners`).

layout(location = 0) in vec2 corner;      // the unit quad, nine times
layout(location = 1) in vec4 dst;
layout(location = 2) in vec4 src;         // the whole block, in atlas pixels
layout(location = 3) in vec4 colors_a;    // a colour each: red + green * 256 + blue * 65536
layout(location = 4) in vec4 colors_b;
layout(location = 5) in vec4 more;        // the ninth colour; how many pieces; the zoom; free
layout(location = 6) in vec4 place;       // x, y: the block's place before the zoom
layout(location = 7) in vec4 flags;
layout(location = 8) in vec4 xform;
layout(location = 9) in vec4 params;
layout(location = 10) in vec4 params_b;
layout(location = 11) in vec4 view;

layout(push_constant) uniform Push {
    vec2 viewport;
    vec2 atlas;
} push;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec4 v_color;
layout(location = 2) out vec4 v_params;
layout(location = 3) out vec4 v_params_b;
layout(location = 6) flat out vec4 v_bounds;

void main() {
    int vertex = int(gl_VertexIndex);
    int piece = vertex / 6;
    int col = piece % 3;
    int row = piece / 3;
    vec2 at = vec2(col == 0 ? 0.0 : (col == 1 ? 4.0 : 12.0), row == 0 ? 0.0 : (row == 1 ? 4.0 : 12.0));
    vec2 size = vec2(col == 1 ? 8.0 : 4.0, row == 1 ? 8.0 : 4.0);
    if (more.y < 5.0) {
        at = vec2(float(piece % 2) * 8.0, float(piece / 2) * 8.0);
        // The five that are not there cover nothing.
        size = piece < 4 ? vec2(8.0, 8.0) : vec2(0.0, 0.0);
    }
    vec2 pixel = (place.xy + at) * more.z + corner * (size * more.z);
    if (view.x > 0.5) pixel.y = push.viewport.y - pixel.y;
    gl_Position = vec4(pixel / push.viewport * 2.0 - 1.0, 0.0, 1.0);
    vec2 texel = vec2(flags.y > 0.5 ? 1.0 - corner.x : corner.x, flags.z > 0.5 ? 1.0 - corner.y : corner.y);
    v_uv = (src.xy + at + texel * size) / push.atlas;
    float c = piece == 8 ? more.x : (piece < 4
        ? (piece < 2 ? (piece == 0 ? colors_a.x : colors_a.y) : (piece == 2 ? colors_a.z : colors_a.w))
        : (piece < 6 ? (piece == 4 ? colors_b.x : colors_b.y) : (piece == 6 ? colors_b.z : colors_b.w)));
    float blue = floor(c / 65536.0);
    float green = floor((c - blue * 65536.0) / 256.0);
    v_color = vec4(c - blue * 65536.0 - green * 256.0, green, blue, 255.0) / 255.0;
    v_params = params;
    v_params_b = params_b;
    vec4 texels = vec4(mod(view.y, 4096.0), floor(view.y / 4096.0), mod(view.z, 4096.0), floor(view.z / 4096.0));
    v_bounds = (texels + 0.5) / push.atlas.xyxy;
}
