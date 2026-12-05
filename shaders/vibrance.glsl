// PlayForge - Vibrance
// Lifts the colour of dull areas more than of already colourful ones,
// so skin tones stay natural. MIT licence.

//!HOOK OUTPUT
//!BIND HOOKED
//!DESC PlayForge vibrance

#define AMOUNT 0.30

vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    float hi = max(c.r, max(c.g, c.b));
    float lo = min(c.r, min(c.g, c.b));
    float sat = hi - lo;
    float l = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    c.rgb = clamp(mix(vec3(l), c.rgb, 1.0 + AMOUNT * (1.0 - sat)), 0.0, 1.0);
    return c;
}
