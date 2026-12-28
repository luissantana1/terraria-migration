// The air trembles, more at the ground. `own.x`: how far, in pixels.
vec4 shade(vec2 at) {
    float much = strength * own.x * at.y;
    vec2 by = vec2(sin(at.y * 90.0 + time * 5.0), cos(at.x * 70.0 + time * 4.0)) * much / size;
    vec4 c = scene(at + by);
    return vec4(c.rgb * mix(vec3(1.0), vec3(1.08, 1.0, 0.9), strength), c.a);
}
