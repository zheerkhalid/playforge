// PlayForge logo, drawn in code with tiny-skia. Shared by build.rs (app icon)
// and the player (idle logo in the video area, toolbar art), so both always match.
// An original drawing: a dark film frame with perforations, a blue play triangle
// and a small amber ember for the "Forge" family.

use tiny_skia::*;

pub fn logo_rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish().expect("rounded rect")
}

fn logo_grad(x0: f32, y0: f32, x1: f32, y1: f32, c0: Color, c1: Color) -> Shader<'static> {
    LinearGradient::new(Point::from_xy(x0, y0), Point::from_xy(x1, y1), vec![GradientStop::new(0.0, c0), GradientStop::new(1.0, c1)], SpreadMode::Pad, Transform::identity()).expect("gradient")
}

/// Renders the logo into a square RGBA (premultiplied) pixmap of `size` pixels.
pub fn render_logo(size: u32) -> Pixmap {
    let mut pm = Pixmap::new(size, size).expect("pixmap");
    let s = size as f32 / 256.0;
    let id = Transform::identity();
    let small = size < 32;

    // Outer body: deep navy rounded square with a soft vertical gradient.
    let (x0, y0, x1, y1) = (8.0 * s, 8.0 * s, 248.0 * s, 248.0 * s);
    let body = logo_rounded_rect(x0, y0, x1, y1, 44.0 * s);
    let mut p = Paint::default();
    p.anti_alias = true;
    p.shader = logo_grad(0.0, y0, 0.0, y1, Color::from_rgba8(0x22, 0x3f, 0x73, 255), Color::from_rgba8(0x0a, 0x15, 0x2e, 255));
    pm.fill_path(&body, &p, FillRule::Winding, id, None);

    // Thin light rim for a classic bevelled feel.
    if !small {
        let mut rim = Paint::default();
        rim.anti_alias = true;
        rim.set_color_rgba8(0x7f, 0xa8, 0xe8, 90);
        pm.stroke_path(&body, &rim, &Stroke { width: 3.0 * s, ..Stroke::default() }, id, None);
    }

    // Film perforations along the top and bottom edges.
    if !small {
        let mut holes = Paint::default();
        holes.anti_alias = true;
        holes.set_color_rgba8(0xd8, 0xe4, 0xf7, 150);
        for row in [26.0f32, 212.0] {
            for i in 0..6 {
                let hx = 38.0 + i as f32 * 32.0;
                let h = logo_rounded_rect(hx * s, row * s, (hx + 18.0) * s, (row + 18.0) * s, 4.0 * s);
                pm.fill_path(&h, &holes, FillRule::Winding, id, None);
            }
        }
    }

    // The "screen": a slightly lighter frame between the perforation rows.
    let (sx0, sy0, sx1, sy1) = if small { (30.0, 40.0, 226.0, 216.0) } else { (30.0, 56.0, 226.0, 200.0) };
    let screen = logo_rounded_rect(sx0 * s, sy0 * s, sx1 * s, sy1 * s, 14.0 * s);
    let mut sp = Paint::default();
    sp.anti_alias = true;
    sp.shader = logo_grad(0.0, sy0 * s, 0.0, sy1 * s, Color::from_rgba8(0x0f, 0x1d, 0x3a, 255), Color::from_rgba8(0x16, 0x2b, 0x52, 255));
    pm.fill_path(&screen, &sp, FillRule::Winding, id, None);

    // Play triangle: bright blue-to-cyan gradient with rounded joins.
    let mut tri = PathBuilder::new();
    let (tx0, ty0, ty1, tx1) = if small { (82.0, 62.0, 194.0, 196.0) } else { (92.0, 74.0, 182.0, 184.0) };
    tri.move_to(tx0 * s, ty0 * s);
    tri.line_to(tx0 * s, ty1 * s);
    tri.line_to(tx1 * s, (ty0 + ty1) * 0.5 * s);
    tri.close();
    let tri = tri.finish().expect("triangle");
    let mut tp = Paint::default();
    tp.anti_alias = true;
    tp.shader = logo_grad(tx0 * s, ty0 * s, tx1 * s, ty1 * s, Color::from_rgba8(0x5c, 0xc8, 0xff, 255), Color::from_rgba8(0x1f, 0x6f, 0xe0, 255));
    pm.fill_path(&tri, &tp, FillRule::Winding, id, None);
    pm.stroke_path(&tri, &tp, &Stroke { width: 16.0 * s, line_join: LineJoin::Round, ..Stroke::default() }, id, None);

    // Highlight on the upper edge of the triangle.
    if !small {
        let mut hl = PathBuilder::new();
        hl.move_to((tx0 + 4.0) * s, (ty0 + 6.0) * s);
        hl.line_to((tx1 - 14.0) * s, ((ty0 + ty1) * 0.5 - 6.0) * s);
        let hl = hl.finish().expect("highlight");
        let mut hp = Paint::default();
        hp.anti_alias = true;
        hp.set_color_rgba8(255, 255, 255, 120);
        pm.stroke_path(&hl, &hp, &Stroke { width: 5.0 * s, line_cap: LineCap::Round, ..Stroke::default() }, id, None);
    }

    // Amber ember (the forge spark) at the lower right of the screen.
    let (ex, ey, er) = if small { (206.0, 206.0, 34.0) } else { (198.0, 176.0, 22.0) };
    let mut ember = PathBuilder::new();
    ember.move_to(ex * s, (ey - er * 1.25) * s);
    ember.quad_to((ex + er * 0.35) * s, (ey - er * 0.35) * s, (ex + er * 1.25) * s, ey * s);
    ember.quad_to((ex + er * 0.35) * s, (ey + er * 0.35) * s, ex * s, (ey + er * 1.25) * s);
    ember.quad_to((ex - er * 0.35) * s, (ey + er * 0.35) * s, (ex - er * 1.25) * s, ey * s);
    ember.quad_to((ex - er * 0.35) * s, (ey - er * 0.35) * s, ex * s, (ey - er * 1.25) * s);
    ember.close();
    let ember = ember.finish().expect("ember");
    let mut epaint = Paint::default();
    epaint.anti_alias = true;
    epaint.shader = logo_grad(ex * s, (ey - er) * s, ex * s, (ey + er) * s, Color::from_rgba8(0xff, 0xd5, 0x6a, 255), Color::from_rgba8(0xf5, 0x8a, 0x0b, 255));
    pm.fill_path(&ember, &epaint, FillRule::Winding, id, None);

    pm
}
