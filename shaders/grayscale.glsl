// PlayForge - Grayscale
// Black-and-white picture (Rec. 709 luminance). MIT licence.

//!HOOK OUTPUT
//!BIND HOOKED
//!DESC PlayForge grayscale

vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    float l = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    return vec4(vec3(l), c.a);
}
