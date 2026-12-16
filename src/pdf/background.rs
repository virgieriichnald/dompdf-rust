use super::*;

pub(super) fn absolute_background_offset(value: f32, _available: f32) -> f32 {
    value
}

pub(super) fn draw_border_side(
    content: &mut Content,
    x: f32,
    y: f32,
    length: f32,
    thickness: f32,
    style: BorderStyle,
    horizontal: bool,
) {
    if length <= 0.0 || thickness <= 0.0 || style == BorderStyle::None {
        return;
    }
    match style {
        BorderStyle::Solid => {
            if horizontal {
                content.rect(x, y, length, thickness);
            } else {
                content.rect(x, y, thickness, length);
            }
        }
        BorderStyle::Double => {
            let strip = (thickness / 3.0).max(0.5);
            if horizontal {
                content.rect(x, y, length, strip);
                content.rect(x, y + thickness - strip, length, strip);
            } else {
                content.rect(x, y, strip, length);
                content.rect(x + thickness - strip, y, strip, length);
            }
        }
        BorderStyle::Dotted | BorderStyle::Dashed => {
            let segment = if style == BorderStyle::Dotted {
                thickness
            } else {
                thickness * 2.0
            };
            let step = if style == BorderStyle::Dotted {
                thickness * 2.0
            } else {
                thickness * 3.0
            };
            let mut position = 0.0;
            while position < length {
                let size = segment.min(length - position);
                if horizontal {
                    content.rect(x + position, y, size, thickness);
                } else {
                    content.rect(x, y + position, thickness, size);
                }
                position += step;
            }
        }
        BorderStyle::None => {}
    }
}

pub(super) fn background_box_rect(
    line: &Line,
    target: BackgroundBox,
    left: f32,
    bottom: f32,
    width: f32,
    height: f32,
) -> (f32, f32, f32, f32) {
    if target == BackgroundBox::BorderBox {
        return (left, bottom, width, height);
    }

    // Each side inset is that side's border width, or 0 when the side is off.
    let side_width = |index: usize| line.border.map_or(0.0, |border| border.side_width(index));
    let mut inset_left = side_width(3);
    let mut inset_right = side_width(1);
    let mut inset_bottom = side_width(2);
    let mut inset_top = side_width(0);

    if target == BackgroundBox::ContentBox {
        inset_left += line.padding_left;
        inset_right += line.padding_right;
        inset_bottom += line.padding_bottom;
        inset_top += line.padding_top;
    }

    (
        left + inset_left,
        bottom + inset_bottom,
        (width - inset_left - inset_right).max(0.0),
        (height - inset_bottom - inset_top).max(0.0),
    )
}

pub(super) fn rounded_rect_path(
    content: &mut Content,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radii: [f32; 4],
) {
    let limit = width.min(height) * 0.5;
    let [mut tl, mut tr, mut br, mut bl] = radii.map(|radius| radius.max(0.0).min(limit));
    if tl + tr > width {
        let scale = width / (tl + tr);
        tl *= scale;
        tr *= scale;
    }
    if bl + br > width {
        let scale = width / (bl + br);
        bl *= scale;
        br *= scale;
    }
    if tl + bl > height {
        let scale = height / (tl + bl);
        tl *= scale;
        bl *= scale;
    }
    if tr + br > height {
        let scale = height / (tr + br);
        tr *= scale;
        br *= scale;
    }
    if [tl, tr, br, bl].iter().all(|radius| *radius == 0.0) {
        content.rect(x, y, width, height);
        return;
    }

    // Radii come in CSS order (top-left, top-right, bottom-right, bottom-left);
    // `y` is the bottom edge in PDF space.
    let k = 0.552_284_8;
    let (ktl, ktr, kbr, kbl) = (tl * k, tr * k, br * k, bl * k);
    let top = y + height;
    content
        .move_to(x + tl, top)
        .line_to(x + width - tr, top)
        .cubic_to(
            x + width - tr + ktr,
            top,
            x + width,
            top - tr + ktr,
            x + width,
            top - tr,
        )
        .line_to(x + width, y + br)
        .cubic_to(
            x + width,
            y + br - kbr,
            x + width - br + kbr,
            y,
            x + width - br,
            y,
        )
        .line_to(x + bl, y)
        .cubic_to(x + bl - kbl, y, x, y + bl - kbl, x, y + bl)
        .line_to(x, top - tl)
        .cubic_to(x, top - tl + ktl, x + tl - ktl, top, x + tl, top)
        .close_path();
}
