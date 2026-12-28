// Bands of light between the sky and the hills. `own`: a color.
vec4 shade(vec2 at) {
    float x = at.x + camera.x / size.x * 0.05;
    float line = 0.22 + 0.06 * sin(x * 7.0 + time * 0.25) + 0.03 * sin(x * 17.0 - time * 0.4);
    float under = smoothstep(line, line + 0.02, at.y) * smoothstep(line + 0.3, line, at.y);
    float rays = 0.6 + 0.4 * sin(x * 60.0 + sin(time * 0.6 + x * 9.0) * 3.0);
    return vec4(own, under * rays * 0.7 * strength);
}
