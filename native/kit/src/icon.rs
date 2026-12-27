//! Line icons on a 24 px grid, drawn at any size and colour.
use iced::widget::canvas::{self, Canvas, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Point, Rectangle, Renderer, mouse};
use svgtypes::SimplePathSegment as S;

pub const BACK: &str = "M14.5 5.5 8 12l6.5 6.5";
pub const NEXT: &str = "M9.5 5.5 16 12l-6.5 6.5";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const CLOSE: &str = "M6 6l12 12M18 6 6 18";
pub const MOON: &str = "M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z";
pub const SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4";
pub const TRASH: &str = "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10.2 11v5M13.8 11v5";
pub const SHARE: &str = "M12 15V4M8 7.5 12 3.5l4 4M5 12v7.5h14V12";
pub const HISTORY: &str = "M4 12a8 8 0 1 0 2.6-5.9M4 4.5v4h4M12 8v4.5l3 1.8";
pub const REFRESH: &str = "M20 12a8 8 0 1 1-2.6-5.9M20 4.5v4h-4";
pub const GEAR: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.8v4.4M9 14.8v4.4";
pub const DOWN: &str = "M6.5 9.5 12 15l5.5-5.5";
pub const UP: &str = "M6.5 14.5 12 9l5.5 5.5";

/// An SVG path as a canvas path, `k` times as large.
pub fn path(d: &str, k: f32) -> Path {
    let p = |x: f64, y: f64| Point::new(x as f32 * k, y as f32 * k);
    Path::new(|b| {
        for s in svgtypes::SimplifyingPathParser::from(d).flatten() {
            match s {
                S::MoveTo { x, y } => b.move_to(p(x, y)),
                S::LineTo { x, y } => b.line_to(p(x, y)),
                S::CurveTo { x1, y1, x2, y2, x, y } => b.bezier_curve_to(p(x1, y1), p(x2, y2), p(x, y)),
                S::Quadratic { x1, y1, x, y } => b.quadratic_curve_to(p(x1, y1), p(x, y)),
                S::ClosePath => b.close(),
            }
        }
    })
}

struct Icon { d: &'static str, color: Color }
impl<M> canvas::Program<M> for Icon {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let k = bounds.width / 24.0;
        let mut f = canvas::Frame::new(renderer, bounds.size());
        f.stroke(&path(self.d, k), Stroke { line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default().with_color(self.color).with_width(1.9 * k) });
        vec![f.into_geometry()]
    }
}
pub fn icon<'a, M: 'a>(d: &'static str, size: f32, color: Color) -> Element<'a, M> {
    Canvas::new(Icon { d, color }).width(size).height(size).into()
}
