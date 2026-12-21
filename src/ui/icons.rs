//! Small vector icons for the server list. Drawn with the painter so they stay crisp at
//! row size, where emoji glyphs are tiny and blurry.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Padlock: password protected.
pub fn lock(painter: &Painter, center: Pos2, color: Color32) {
    let body = Rect::from_center_size(center + vec2(0.0, 2.0), vec2(8.0, 6.0));
    painter.rect_filled(body, 1.0, color);
    // Shackle: half circle on top of the body.
    let c = center + vec2(0.0, -1.0);
    let r = 2.6;
    let arc: Vec<Pos2> = (0..=10)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 10.0);
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    painter.add(Shape::line(arc, Stroke::new(1.4, color)));
    painter.line_segment(
        [c + vec2(-r, 0.0), c + vec2(-r, 1.0)],
        Stroke::new(1.4, color),
    );
    painter.line_segment(
        [c + vec2(r, 0.0), c + vec2(r, 1.0)],
        Stroke::new(1.4, color),
    );
}

/// Shield: VAC secured.
pub fn shield(painter: &Painter, center: Pos2, fill: Color32, stroke: Color32) {
    let p = |x: f32, y: f32| center + vec2(x, y);
    let outline = vec![
        p(-4.5, -4.0),
        p(0.0, -5.5),
        p(4.5, -4.0),
        p(4.5, 0.5),
        p(0.0, 5.5),
        p(-4.5, 0.5),
    ];
    painter.add(Shape::convex_polygon(
        outline,
        fill,
        Stroke::new(1.0, stroke),
    ));
    // Check mark.
    painter.add(Shape::line(
        vec![p(-2.0, -0.3), p(-0.4, 1.4), p(2.3, -2.0)],
        Stroke::new(1.2, stroke),
    ));
}

/// Globe: server country.
pub fn globe(painter: &Painter, center: Pos2, color: Color32) {
    let r = 5.0;
    let stroke = Stroke::new(1.0, color);
    painter.circle_stroke(center, r, stroke);
    // Meridian (narrow ellipse) and equator.
    let meridian: Vec<Pos2> = (0..=16)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / 16.0;
            pos2(center.x + r * 0.45 * a.cos(), center.y + r * a.sin())
        })
        .collect();
    painter.add(Shape::line(meridian, stroke));
    painter.line_segment([center + vec2(-r, 0.0), center + vec2(r, 0.0)], stroke);
}

/// Small filled triangle used as the sort indicator in column headers.
pub fn sort_arrow(painter: &Painter, center: Pos2, ascending: bool, color: Color32) {
    let (w, h) = (3.5, 2.5);
    let pts = if ascending {
        vec![
            center + vec2(-w, h),
            center + vec2(w, h),
            center + vec2(0.0, -h),
        ]
    } else {
        vec![
            center + vec2(-w, -h),
            center + vec2(w, -h),
            center + vec2(0.0, h),
        ]
    };
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}
