use gpui::{Bounds, Pixels, Window, fill, linear_color_stop, linear_gradient, point, px, size};

use super::ResizeHandleFrame;
use super::metrics::{ResizeAxis, apply_opacity};

pub(super) fn paint(
    window: &mut Window,
    axis: ResizeAxis,
    bounds: Bounds<Pixels>,
    frame: ResizeHandleFrame,
) {
    let line = match axis {
        ResizeAxis::Horizontal => {
            let width = px(frame.thickness);
            let x = bounds.origin.x + (bounds.size.width - width) / 2.0;
            Bounds::new(point(x, bounds.origin.y), size(width, bounds.size.height))
        }
        ResizeAxis::Vertical => {
            let height = px(frame.thickness);
            let y = bounds.origin.y + (bounds.size.height - height) / 2.0;
            Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, height))
        }
    };
    window.paint_quad(fill(line, frame.regular_color));
    let Some(center_ratio) = frame.center_ratio else {
        return;
    };
    let edge = apply_opacity(frame.edge_color, frame.opacity);
    let center = apply_opacity(frame.center_color, frame.opacity);
    match axis {
        ResizeAxis::Horizontal => {
            let split = line.origin.y + line.size.height * center_ratio;
            let first = Bounds::new(line.origin, size(line.size.width, split - line.origin.y));
            let second = Bounds::new(
                point(line.origin.x, split),
                size(line.size.width, line.origin.y + line.size.height - split),
            );
            window.paint_quad(fill(
                first,
                linear_gradient(
                    180.0,
                    linear_color_stop(edge, 0.0),
                    linear_color_stop(center, 1.0),
                ),
            ));
            window.paint_quad(fill(
                second,
                linear_gradient(
                    180.0,
                    linear_color_stop(center, 0.0),
                    linear_color_stop(edge, 1.0),
                ),
            ));
        }
        ResizeAxis::Vertical => {
            let split = line.origin.x + line.size.width * center_ratio;
            let first = Bounds::new(line.origin, size(split - line.origin.x, line.size.height));
            let second = Bounds::new(
                point(split, line.origin.y),
                size(line.origin.x + line.size.width - split, line.size.height),
            );
            window.paint_quad(fill(
                first,
                linear_gradient(
                    90.0,
                    linear_color_stop(edge, 0.0),
                    linear_color_stop(center, 1.0),
                ),
            ));
            window.paint_quad(fill(
                second,
                linear_gradient(
                    90.0,
                    linear_color_stop(center, 0.0),
                    linear_color_stop(edge, 1.0),
                ),
            ));
        }
    }
}
