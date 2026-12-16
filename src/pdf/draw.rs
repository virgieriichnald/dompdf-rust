use super::*;
use super::font::{encode_font_text, font_resource, to_cids};

pub(super) fn struct_role_kind(role: StructureRole) -> StructRole {
    match role {
        StructureRole::Paragraph => StructRole::P,
        StructureRole::Heading1 => StructRole::H1,
        StructureRole::Heading2 => StructRole::H2,
        StructureRole::Heading3 => StructRole::H3,
        StructureRole::Heading4 => StructRole::H4,
        StructureRole::Heading5 => StructRole::H5,
        StructureRole::Heading6 => StructRole::H6,
        StructureRole::ListItem => StructRole::LI,
    }
}

fn struct_role_name(role: StructureRole) -> &'static [u8] {
    match role {
        StructureRole::Paragraph => b"P",
        StructureRole::Heading1 => b"H1",
        StructureRole::Heading2 => b"H2",
        StructureRole::Heading3 => b"H3",
        StructureRole::Heading4 => b"H4",
        StructureRole::Heading5 => b"H5",
        StructureRole::Heading6 => b"H6",
        StructureRole::ListItem => b"LI",
    }
}

pub(super) fn inline_width(item: &InlineItem) -> f32 {
    match item {
        InlineItem::Text(run) => run.width,
        InlineItem::Image(image) => image.width,
        InlineItem::Form(form) => form.width,
    }
}

/// The vector drawing for an image slot, if that image is an SVG.
fn vector_image(document: &Document, index: usize) -> Option<&VectorImage> {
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

fn absolute_background_offset(value: f32, _available: f32) -> f32 {
    value
}

fn draw_border_side(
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

fn background_box_rect(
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

fn rounded_rect_path(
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
        .cubic_to(x + width - tr + ktr, top, x + width, top - tr + ktr, x + width, top - tr)
        .line_to(x + width, y + br)
        .cubic_to(x + width, y + br - kbr, x + width - br + kbr, y, x + width - br, y)
        .line_to(x + bl, y)
        .cubic_to(x + bl - kbl, y, x, y + bl - kbl, x, y + bl)
        .line_to(x, top - tl)
        .cubic_to(x, top - tl + ktl, x + tl - ktl, top, x + tl, top)
        .close_path();
}

/// Horizontal position where a line's items start, honoring `text-align` within
/// the owning block's content box.
fn line_start_x(line: &Line, geometry: &PageGeometry) -> f32 {
    let left = geometry.margin_left + line.left + line.text_inset;
    let page_width = geometry.width - geometry.margin_left - geometry.margin_right;
    let available = line.align_width.unwrap_or(page_width);
    match line.align {
        TextAlign::Left | TextAlign::Justify => left,
        TextAlign::Center => left + (available - line.width) / 2.0,
        TextAlign::Right => left + available - line.width,
    }
}

/// Draws an SVG as vector paths inside the box at `(x, y)` with the given size.
/// `state_for` maps an alpha to its ExtGState index, as collected for the page.
fn draw_vector_image(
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

/// Emits the line's transform and clip effects into the current graphics state.
/// The caller wraps this in `q` and `Q`. Effects are in CSS layout space (y down,
/// relative to the margins) and are converted to PDF space here.
fn apply_line_effects(content: &mut Content, line: &Line, geometry: &PageGeometry) {
    let origin_x = geometry.margin_left;
    let origin_y = geometry.height - geometry.margin_top;
    for effect in &line.effects {
        match *effect {
            Effect::Transform { origin, matrix } => {
                let [a, b, c, d, e, f] = matrix;
                // A vertical flip conjugates the CSS matrix into PDF space.
                let (b, c, f) = (-b, -c, -f);
                let ox = origin_x + origin[0];
                let oy = origin_y - origin[1];
                // Keep the origin fixed: translate, apply, translate back.
                let e = e + ox - (a * ox + c * oy);
                let f = f + oy - (b * ox + d * oy);
                content.transform([a, b, c, d, e, f]);
            }
            Effect::Clip {
                left,
                top,
                width,
                height,
            } => {
                let x = origin_x + left;
                let y = origin_y - top - height;
                content
                    .rect(x, y, width, height)
                    .clip_nonzero()
                    .end_path();
            }
        }
    }
}

pub(super) fn build_content(
    page: &Page,
    document: &Document,
    page_index: usize,
    page_count: usize,
    opacities: &[f32],
) -> Vec<u8> {
    let mut content = Content::new();
    let width = page.geometry.width;
    let height = page.geometry.height;
    let margin_top = page.geometry.margin_top;
    let margin_right = page.geometry.margin_right;
    let margin_bottom = page.geometry.margin_bottom;
    let margin_left = page.geometry.margin_left;
    let base_font = if document.pdf_a || document.pdf_ua {
        document.fonts.first()
    } else {
        None
    };
    let base_font_id = if document.pdf_a || document.pdf_ua {
        FontId::Embedded(0)
    } else {
        FontId::Builtin(FontKind::HelveticaRegular)
    };

    let mut drawable = page
        .lines
        .iter()
        .map(|line| (0, false, line))
        .chain(
            page.overlays
                .iter()
                .map(|overlay| (overlay.z, true, &overlay.line)),
        )
        .collect::<Vec<_>>();
    drawable.sort_by_key(|(z, _, _)| *z);

    let state_for = |alpha: f32| {
        if alpha >= 0.999 {
            None
        } else {
            opacities
                .iter()
                .position(|value| (value - alpha).abs() < 0.001)
        }
    };

    let mut regular_index = 0usize;
    for (_, is_overlay, line) in drawable {
        let mcid = (!is_overlay).then_some(regular_index);
        if mcid.is_some() {
            regular_index += 1;
        }
        if let Some(mcid) = mcid {
            let mut marked = content
                .begin_marked_content_with_properties(Name(struct_role_name(line.struct_role)));
            marked.properties().identify(mcid as i32);
            marked.finish();
        }

        let alpha_state = state_for(line.opacity);
        if let Some(state) = alpha_state {
            content.save_state();
            let name = format!("GS{}", state + 1);
            content.op("gs").operand(Name(name.as_bytes()));
        }
        let has_effects = !line.effects.is_empty();
        if has_effects {
            content.save_state();
            apply_line_effects(&mut content, line, &page.geometry);
        }

        let x = line_start_x(line, &page.geometry);
        let line_y = height - margin_top - line.top - line.height;
        let line_width = line.background_width.unwrap_or(line.width);
        let border_left = margin_left + line.left;
        let (clip_left, clip_bottom, clip_width, clip_height) = background_box_rect(
            line,
            line.background_clip,
            border_left,
            line_y,
            line_width,
            line.height,
        );
        let (origin_left, origin_bottom, origin_width, origin_height) =
            if line.background_attachment == BackgroundAttachment::Fixed {
                (
                    margin_left,
                    margin_bottom,
                    (width - margin_left - margin_right).max(0.0),
                    (height - margin_top - margin_bottom).max(0.0),
                )
            } else {
                background_box_rect(
                    line,
                    line.background_origin,
                    border_left,
                    line_y,
                    line_width,
                    line.height,
                )
            };

        for shadow in line.box_shadow.iter().filter(|_| line.visible) {
            let expand = shadow.spread + shadow.blur * 0.5;
            let shadow_left = border_left + shadow.offset_x - expand;
            let shadow_bottom = line_y - shadow.offset_y - expand;
            let shadow_width = line_width + expand * 2.0;
            let shadow_height = line.height + expand * 2.0;
            if shadow_width <= 0.0 || shadow_height <= 0.0 {
                continue;
            }
            let shadow_state = state_for(shadow.alpha);
            if let Some(state) = shadow_state {
                content.save_state();
                let name = format!("GS{}", state + 1);
                content.op("gs").operand(Name(name.as_bytes()));
            }
            content.set_fill_rgb(shadow.color[0], shadow.color[1], shadow.color[2]);
            let radius = line.border_radius;
            rounded_rect_path(
                &mut content,
                shadow_left,
                shadow_bottom,
                shadow_width,
                shadow_height,
                radius,
            );
            content.fill_nonzero();
            if shadow_state.is_some() {
                content.restore_state();
            }
        }

        if let Some(index) = line.background_image
            && line.visible
            && let Some(asset) = document.images.get(index)
        {
            let natural_width = asset.width as f32 * document.px_scale;
            let natural_height = asset.height as f32 * document.px_scale;
            let (tile_width, tile_height) = match line.background_size {
                BackgroundSize::Auto => (natural_width, natural_height),
                BackgroundSize::Cover => {
                    let scale = line_width / natural_width.max(1.0);
                    let cover = line.height / natural_height.max(1.0);
                    let scale = scale.max(cover);
                    (natural_width * scale, natural_height * scale)
                }
                BackgroundSize::Contain => {
                    let scale = line_width / natural_width.max(1.0);
                    let contain = line.height / natural_height.max(1.0);
                    let scale = scale.min(contain);
                    (natural_width * scale, natural_height * scale)
                }
                BackgroundSize::Dimensions(width, height) => match (width, height) {
                    (Some(width), Some(height)) => (width, height),
                    (Some(width), None) => (width, natural_height * width / natural_width.max(1.0)),
                    (None, Some(height)) => {
                        (natural_width * height / natural_height.max(1.0), height)
                    }
                    (None, None) => (natural_width, natural_height),
                },
            };
            if tile_width > 0.0 && tile_height > 0.0 {
                let image_alpha = state_for(line.background_alpha);
                if let Some(state) = image_alpha {
                    content.save_state();
                    let name = format!("GS{}", state + 1);
                    content.op("gs").operand(Name(name.as_bytes()));
                }
                content.save_state();
                rounded_rect_path(
                    &mut content,
                    clip_left,
                    clip_bottom,
                    clip_width,
                    clip_height,
                    line.border_radius,
                );
                content.clip_nonzero();
                let name = format!("Im{}", index + 1);
                let repeat_x = matches!(
                    line.background_repeat,
                    BackgroundRepeat::Repeat | BackgroundRepeat::RepeatX
                );
                let repeat_y = matches!(
                    line.background_repeat,
                    BackgroundRepeat::Repeat | BackgroundRepeat::RepeatY
                );
                let right_edge = clip_left + clip_width;
                let clip_top = clip_bottom + clip_height;
                let available_x = (origin_width - tile_width).max(0.0);
                let available_y = (origin_height - tile_height).max(0.0);
                let pos_x = if line.background_position_x_is_length {
                    absolute_background_offset(line.background_position_x, available_x)
                } else {
                    line.background_position_x * available_x
                };
                let pos_y = if line.background_position_y_is_length {
                    absolute_background_offset(line.background_position_y, available_y)
                } else {
                    line.background_position_y * available_y
                };
                let start_top = origin_bottom + origin_height - pos_y;
                let mut bottom = start_top - tile_height;
                loop {
                    let mut x_tile = origin_left + pos_x;
                    if repeat_x {
                        while x_tile > clip_left {
                            x_tile -= tile_width;
                        }
                        while x_tile + tile_width < clip_left {
                            x_tile += tile_width;
                        }
                    }
                    loop {
                        if x_tile + tile_width > clip_left
                            && x_tile < right_edge
                            && bottom + tile_height > clip_bottom
                            && bottom < clip_top
                        {
                            content
                                .transform([tile_width, 0.0, 0.0, tile_height, x_tile, bottom])
                                .x_object(Name(name.as_bytes()));
                        }
                        if !repeat_x {
                            break;
                        }
                        x_tile += tile_width;
                        if x_tile >= right_edge {
                            break;
                        }
                    }
                    if !repeat_y {
                        break;
                    }
                    bottom -= tile_height;
                    if bottom + tile_height <= clip_bottom {
                        break;
                    }
                }
                content.restore_state();
                if image_alpha.is_some() {
                    content.restore_state();
                }
            }
        }

        if let Some(color) = line.background.filter(|_| line.visible) {
            let background_alpha = state_for(line.background_alpha);
            if let Some(state) = background_alpha {
                content.save_state();
                let name = format!("GS{}", state + 1);
                content.op("gs").operand(Name(name.as_bytes()));
            }
            content.set_fill_rgb(color[0], color[1], color[2]);
            rounded_rect_path(
                &mut content,
                clip_left,
                clip_bottom,
                clip_width,
                clip_height,
                line.border_radius,
            );
            content.fill_nonzero();
            if background_alpha.is_some() {
                content.restore_state();
            }
        }

        if let Some(border) = line.border.filter(|_| line.visible) {
            // Rounded corners stroke one path with the top side's colour and width.
            let rounded = line.border_radius.iter().any(|radius| *radius > 0.0)
                && border.top
                && border.bottom
                && border.left
                && border.right;
            if rounded {
                let color = border.side_color(0);
                let width = border.side_width(0);
                let border_alpha = state_for(border.side_alpha(0));
                if let Some(state) = border_alpha {
                    content.save_state();
                    let name = format!("GS{}", state + 1);
                    content.op("gs").operand(Name(name.as_bytes()));
                }
                content
                    .set_stroke_rgb(color[0], color[1], color[2])
                    .set_line_width(width);
                rounded_rect_path(
                    &mut content,
                    margin_left + line.left + width * 0.5,
                    line_y + width * 0.5,
                    line_width - width,
                    line.height - width,
                    line.border_radius,
                );
                content.stroke();
                if border_alpha.is_some() {
                    content.restore_state();
                }
            } else {
                // Each side has its own colour, width, style and alpha.
                for index in 0..4 {
                    if !border.side_enabled(index) {
                        continue;
                    }
                    let color = border.side_color(index);
                    let width = border.side_width(index);
                    let style = border.side_style(index);
                    let border_alpha = state_for(border.side_alpha(index));
                    if let Some(state) = border_alpha {
                        content.save_state();
                        let name = format!("GS{}", state + 1);
                        content.op("gs").operand(Name(name.as_bytes()));
                    }
                    content.set_fill_rgb(color[0], color[1], color[2]);
                    match index {
                        0 => draw_border_side(
                            &mut content,
                            margin_left + line.left,
                            line_y + line.height - width,
                            line_width,
                            width,
                            style,
                            true,
                        ),
                        1 => draw_border_side(
                            &mut content,
                            margin_left + line.left + line_width - width,
                            line_y,
                            line.height,
                            width,
                            style,
                            false,
                        ),
                        2 => draw_border_side(
                            &mut content,
                            margin_left + line.left,
                            line_y,
                            line_width,
                            width,
                            style,
                            true,
                        ),
                        _ => draw_border_side(
                            &mut content,
                            margin_left + line.left,
                            line_y,
                            line.height,
                            width,
                            style,
                            false,
                        ),
                    }
                    content.fill_nonzero();
                    if border_alpha.is_some() {
                        content.restore_state();
                    }
                }
            }
        }

        if let Some(outline) = line.outline.filter(|_| line.visible) {
            let outline_width = outline.width;
            let outline_alpha = state_for(outline.alpha);
            if let Some(state) = outline_alpha {
                content.save_state();
                let name = format!("GS{}", state + 1);
                content.op("gs").operand(Name(name.as_bytes()));
            }
            content
                .set_fill_rgb(outline.color[0], outline.color[1], outline.color[2])
                .set_line_width(outline_width);
            let outline_x = margin_left + line.left - outline.offset;
            let outline_y = line_y - outline.offset;
            let outline_width_box = line_width + outline.offset * 2.0;
            let outline_height = line.height + outline.offset * 2.0;
            draw_border_side(
                &mut content,
                outline_x,
                outline_y + outline_height - outline_width,
                outline_width_box,
                outline_width,
                outline.style,
                true,
            );
            draw_border_side(
                &mut content,
                outline_x,
                outline_y,
                outline_width_box,
                outline_width,
                outline.style,
                true,
            );
            draw_border_side(
                &mut content,
                outline_x,
                outline_y,
                outline_height,
                outline_width,
                outline.style,
                false,
            );
            draw_border_side(
                &mut content,
                outline_x + outline_width_box - outline_width,
                outline_y,
                outline_height,
                outline_width,
                outline.style,
                false,
            );
            content.fill_nonzero();
            if outline_alpha.is_some() {
                content.restore_state();
            }
        }

        // Raised runs (super) need room above the normal baseline, so the baseline moves
        // down by the largest raise in the line.
        let raised = line
            .items
            .iter()
            .filter_map(|item| match item {
                InlineItem::Text(run) => Some(run.rise),
                InlineItem::Image(_) | InlineItem::Form(_) => None,
            })
            .fold(0.0f32, f32::max);
        // dompdf: the baseline sits one font descent above the bottom of the line box.
        let descent = line
            .items
            .iter()
            .filter_map(|item| match item {
                InlineItem::Text(run) => Some(run.descent),
                InlineItem::Image(_) | InlineItem::Form(_) => None,
            })
            .fold(0.0f32, f32::max);
        let baseline = line_y + descent - raised;
        let mut cursor = x;
        let extra_per_space = if line.align == TextAlign::Justify {
            let gaps = line
                .items
                .iter()
                .filter(|item| matches!(item, InlineItem::Text(run) if run.text == " "))
                .count();
            if gaps == 0 {
                0.0
            } else {
                let available = line
                    .align_width
                    .unwrap_or(width - margin_left - margin_right - line.left);
                (available - line.width) / gaps as f32
            }
        } else {
            0.0
        };

        for item in &line.items {
            match item {
                InlineItem::Text(run) => {
                    let name = font_resource(run.font);
                    let bytes = match run.font {
                        FontId::Builtin(kind) => kind.encode(&run.text),
                        FontId::Embedded(index) => to_cids(&run.text, &document.fonts[index]),
                    };

                    let spacing = run.spacing
                        + if run.text == " " {
                            extra_per_space
                        } else {
                            0.0
                        };
                    let width = run.width
                        + if run.text == " " {
                            extra_per_space
                        } else {
                            0.0
                        };

                    // Hidden text keeps its space so the layout does not move.
                    if !run.visible {
                        cursor += width;
                        continue;
                    }
                    if bytes.is_empty() {
                        continue;
                    }
                    // `vertical-align` moves the glyphs but not the line box.
                    let baseline = baseline + run.rise;
                    for shadow in &run.text_shadow {
                        let shadow_state = state_for(shadow.alpha);
                        if let Some(state) = shadow_state {
                            content.save_state();
                            let state_name = format!("GS{}", state + 1);
                            content.op("gs").operand(Name(state_name.as_bytes()));
                        }
                        content
                            .begin_text()
                            .set_char_spacing(spacing)
                            .set_text_matrix([
                                1.0,
                                0.0,
                                0.0,
                                1.0,
                                cursor + shadow.offset_x,
                                baseline - shadow.offset_y,
                            ])
                            .set_font(Name(name.as_slice()), run.size)
                            .set_fill_rgb(shadow.color[0], shadow.color[1], shadow.color[2])
                            .show(Str(bytes.as_slice()))
                            .set_char_spacing(0.0)
                            .end_text();
                        if shadow_state.is_some() {
                            content.restore_state();
                        }
                    }

                    let run_alpha = state_for(run.alpha);
                    if let Some(state) = run_alpha {
                        content.save_state();
                        let name = format!("GS{}", state + 1);
                        content.op("gs").operand(Name(name.as_bytes()));
                    }

                    content
                        .begin_text()
                        .set_char_spacing(spacing)
                        .set_text_matrix([1.0, 0.0, 0.0, 1.0, cursor, baseline])
                        .set_font(Name(name.as_slice()), run.size)
                        .set_fill_rgb(run.color[0], run.color[1], run.color[2])
                        .show(Str(bytes.as_slice()))
                        .set_char_spacing(0.0)
                        .end_text();

                    let decorations = [
                        (run.underline, baseline - run.size * 0.12),
                        (run.line_through, baseline - run.size * 0.32),
                        (run.overline, baseline + run.size * 0.78),
                    ];
                    if decorations.iter().any(|(enabled, _)| *enabled) {
                        content
                            .set_stroke_rgb(run.color[0], run.color[1], run.color[2])
                            .set_line_width(0.6);
                        for (enabled, y) in decorations {
                            if enabled {
                                content
                                    .move_to(cursor, y)
                                    .line_to(cursor + width, y)
                                    .stroke();
                            }
                        }
                    }

                    if run_alpha.is_some() {
                        content.restore_state();
                    }
                    cursor += width;
                }
                InlineItem::Image(image) => {
                    if !image.visible {
                        cursor += image.width;
                        continue;
                    }
                    let top = line.top + (line.height - image.height) / 2.0;
                    let y = height - margin_top - top - image.height;
                    let name = format!("Im{}", image.image + 1);

                    match vector_image(document, image.image) {
                        Some(vector) => draw_vector_image(
                            &mut content,
                            vector,
                            cursor,
                            y,
                            image.width,
                            image.height,
                            &state_for,
                        ),
                        None => {
                            content
                                .save_state()
                                .transform([image.width, 0.0, 0.0, image.height, cursor, y])
                                .x_object(Name(name.as_bytes()))
                                .restore_state();
                        }
                    }

                    cursor += image.width;
                }
                InlineItem::Form(form) => cursor += form.width,
            }
        }

        if document.debug_layout {
            content
                .save_state()
                .set_stroke_rgb(1.0, 0.0, 0.0)
                .set_line_width(0.3)
                .rect(border_left, line_y, line_width, line.height)
                .stroke()
                .restore_state();
        }
        if has_effects {
            content.restore_state();
        }
        if alpha_state.is_some() {
            content.restore_state();
        }
        if mcid.is_some() {
            content.end_marked_content();
        }
    }

    content.begin_marked_content(Name(b"Artifact"));
    for line in &page.lines {
        let mut cursor = line_start_x(line, &page.geometry);
        let has_effects = !line.effects.is_empty();
        if has_effects {
            content.save_state();
            apply_line_effects(&mut content, line, &page.geometry);
        }
        for item in &line.items {
            if let InlineItem::Form(form) = item
                && form.visible
            {
                let top = line.top + (line.height - form.height) / 2.0;
                let y = height - margin_top - top - form.height;
                let text = form.control.display_text();
                let bytes = encode_font_text(&text, base_font_id, base_font);
                content
                    .save_state()
                    .set_stroke_rgb(0.35, 0.35, 0.35)
                    .set_line_width(0.7)
                    .rect(cursor, y, form.width, form.height)
                    .stroke();
                if !bytes.is_empty() {
                    content
                        .begin_text()
                        .set_text_matrix([1.0, 0.0, 0.0, 1.0, cursor + 3.0, y + 4.0])
                        .set_font(Name(b"F1"), 9.0)
                        .set_fill_rgb(0.0, 0.0, 0.0)
                        .show(Str(bytes.as_slice()))
                        .end_text();
                }
                content.restore_state();
            }
            cursor += inline_width(item);
        }
        if has_effects {
            content.restore_state();
        }
    }
    content.end_marked_content();

    if let Some(template) = &document.page_text {
        let text = template
            .replace("{PAGE_NUM}", &(page_index + 1).to_string())
            .replace("{PAGE_COUNT}", &page_count.to_string());
        let bytes = encode_font_text(&text, base_font_id, base_font);
        if !bytes.is_empty() {
            let text_width = measure(&text, 9.0, base_font_id, &document.fonts);
            let (x, y) = match document.page_text_location {
                crate::PageTextLocation::TopLeft => (margin_left, height - margin_top * 0.5),
                crate::PageTextLocation::TopCenter => (
                    margin_left + (width - margin_left - margin_right - text_width) / 2.0,
                    height - margin_top * 0.5,
                ),
                crate::PageTextLocation::TopRight => {
                    (width - margin_right - text_width, height - margin_top * 0.5)
                }
                crate::PageTextLocation::BottomLeft => (margin_left, margin_bottom * 0.35),
                crate::PageTextLocation::BottomCenter => (
                    margin_left + (width - margin_left - margin_right - text_width) / 2.0,
                    margin_bottom * 0.35,
                ),
                crate::PageTextLocation::BottomRight => {
                    (width - margin_right - text_width, margin_bottom * 0.35)
                }
            };
            content.begin_marked_content(Name(b"Artifact"));
            content
                .begin_text()
                .set_text_matrix([1.0, 0.0, 0.0, 1.0, x, y])
                .set_font(Name(b"F1"), 9.0)
                .set_fill_rgb(0.4, 0.4, 0.4)
                .show(Str(bytes.as_slice()))
                .end_text();
            content.end_marked_content();
        }
    }

    content.finish().into_vec()
}
