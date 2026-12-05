// PlayForge - Sharpen (light)
// A small unsharp mask on the brightness channel. MIT licence.
// Change STRENGTH below (0.0 - 1.0) to taste.

//!HOOK LUMA
//!BIND HOOKED
//!DESC PlayForge sharpen

#define STRENGTH 0.35

vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    vec4 blur = (HOOKED_texOff(vec2(-1.0, 0.0)) + HOOKED_texOff(vec2(1.0, 0.0)) +
                 HOOKED_texOff(vec2(0.0, -1.0)) + HOOKED_texOff(vec2(0.0, 1.0))) * 0.25;
    return clamp(c + (c - blur) * STRENGTH, 0.0, 1.0);
}
