#version 450
// Plan 69, 7g5 s2: the full-screen triangle of the screen filters (hand-written). Covers the target; v_uv is the texcoord t0 of the
// ScreenShader passes (0..1 across the target, top-left origin as the captured frame has it).
layout(location = 0) out vec2 v_uv;

void main() {
    vec2 p = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
