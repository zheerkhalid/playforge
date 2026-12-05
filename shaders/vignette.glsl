// PlayForge - Vignette
// Gently darkens the corners, like a cinema lens. MIT licence.

//!HOOK OUTPUT
//!BIND HOOKED
//!DESC PlayForge vignette

#define STRENGTH 0.35

vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    vec2 d = HOOKED_pos - vec2(0.5);
    float v = 1.0 - STRENGTH * smoothstep(0.25, 0.75, length(d) * 1.2);
    c.rgb *= v;
    return c;
}
