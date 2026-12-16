use super::*;

/// The vector drawing for an image slot, if that image is an SVG.
pub(super) fn vector_image(document: &Document, index: usize) -> Option<&VectorImage> {
    document.images.get(index)?.vector.as_ref()
}

pub(super) fn collect_opacities(document: &Document) -> Vec<f32> {
    let mut values: Vec<f32> = Vec::new();
    let mut push = |alpha: f32| {
        let alpha = alpha.clamp(0.0, 1.0);
        if alpha < 0.999 && !values.iter().any(|value| (*value - alpha).abs() < 0.001) {
            values.push(alpha);
        }
    };
    for page in &document.pages {
        let lines = page
            .lines
            .iter()
            .chain(page.overlays.iter().map(|overlay| &overlay.line));
        for line in lines {
            push(line.opacity);
            push(line.background_alpha);
            if let Some(border) = line.border {
                for index in 0..4 {
                    push(border.side_alpha(index));
                }
            }
            for shadow in &line.box_shadow {
                push(shadow.alpha);
            }
            for item in &line.items {
                match item {
                    InlineItem::Text(run) => {
                        push(run.alpha);
                        for shadow in &run.text_shadow {
                            push(shadow.alpha);
                        }
                    }
                    InlineItem::Image(image) => {
                        if let Some(vector) = vector_image(document, image.image) {
                            for path in &vector.paths {
                                if let Some(fill) = path.fill {
                                    push(fill.alpha);
                                }
                                if let Some((stroke, _)) = path.stroke {
                                    push(stroke.alpha);
                                }
                            }
                        }
                    }
                    InlineItem::Form(_) => {}
                }
            }
        }
    }
    values
}

/// Draws an SVG as vector paths inside the box at `(x, y)` with the given size.
/// `state_for` maps an alpha to its ExtGState index, as collected for the page.
pub(super) fn draw_vector_image(
    content: &mut Content,
    image: &VectorImage,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    state_for: &dyn Fn(f32) -> Option<usize>,
) {
    // Paths are in CSS pixels with y down. The matrix maps them into the box
    // and flips the y axis for PDF.
    let scale_x = width / image.width.max(f32::EPSILON);
    let scale_y = height / image.height.max(f32::EPSILON);
    content
        .save_state()
        .transform([scale_x, 0.0, 0.0, -scale_y, x, y + height]);

    for path in &image.paths {
        let alpha = path
            .fill
            .map(|fill| fill.alpha)
            .or_else(|| path.stroke.map(|(stroke, _)| stroke.alpha))
            .unwrap_or(1.0);
        let state = state_for(alpha);
        if let Some(state) = state {
            let name = format!("GS{}", state + 1);
            content.save_state().op("gs").operand(Name(name.as_bytes()));
        }

        for segment in &path.segments {
            match *segment {
                VectorSegment::Move([px, py]) => {
                    content.move_to(px, py);
                }
                VectorSegment::Line([px, py]) => {
                    content.line_to(px, py);
                }
                VectorSegment::Cubic([ax, ay], [bx, by], [cx, cy]) => {
                    content.cubic_to(ax, ay, bx, by, cx, cy);
                }
                VectorSegment::Close => {
                    content.close_path();
                }
            }
        }

        match (path.fill, path.stroke) {
            (Some(fill), Some((stroke, line_width))) => {
                let [fr, fg, fb] = fill.color;
                let [sr, sg, sb] = stroke.color;
                content
                    .set_fill_rgb(fr, fg, fb)
                    .set_stroke_rgb(sr, sg, sb)
                    .set_line_width(line_width);
                if path.even_odd {
                    content.fill_even_odd_and_stroke();
                } else {
                    content.fill_nonzero_and_stroke();
                }
            }
            (Some(fill), None) => {
                let [r, g, b] = fill.color;
                content.set_fill_rgb(r, g, b);
                if path.even_odd {
                    content.fill_even_odd();
                } else {
                    content.fill_nonzero();
                }
            }
            (None, Some((stroke, line_width))) => {
                let [r, g, b] = stroke.color;
                content
                    .set_stroke_rgb(r, g, b)
                    .set_line_width(line_width)
                    .stroke();
            }
            (None, None) => {
                content.end_path();
            }
        }

        if state.is_some() {
            content.restore_state();
        }
    }
    content.restore_state();
}
