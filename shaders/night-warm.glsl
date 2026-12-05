// PlayForge - Night (warm and dim)
// Softer on the eyes in a dark room: lowers blue light and peak brightness.
// MIT licence.

//!HOOK OUTPUT
//!BIND HOOKED
//!DESC PlayForge night warm

#define DIM 0.85
#define WARM vec3(1.0, 0.90, 0.72)

vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    c.rgb = c.rgb * WARM * DIM;
    return c;
}
