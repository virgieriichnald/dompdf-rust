use super::background::{
    absolute_background_offset, background_box_rect, draw_border_side, rounded_rect_path,
};
use super::font::{encode_font_text, font_resource, to_cids};
use super::line::{apply_line_effects, inline_width, line_start_x, struct_role_name};
use super::vector::{draw_vector_image, vector_image};
use super::*;
use crate::layout::{EmbeddedFont, FormItem, ImageItem, Run};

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

        let alpha_state = state_for(opacities, line.opacity);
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
        let clip = background_box_rect(
            line,
            line.background_clip,
            border_left,
            line_y,
            line_width,
            line.height,
        );
        let origin = if line.background_attachment == BackgroundAttachment::Fixed {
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

        draw_box_shadows(
            &mut content,
            line,
            border_left,
            line_y,
            line_width,
            opacities,
        );
        draw_background_image(
            &mut content,
            document,
            line,
            clip,
            origin,
            line_width,
            opacities,
        );
        draw_background_color(&mut content, line, clip, opacities);
        draw_border(
            &mut content,
            line,
            margin_left,
            line_y,
            line_width,
            opacities,
        );
        draw_outline(
            &mut content,
            line,
            margin_left,
            line_y,
            line_width,
            opacities,
        );

        let baseline = line_baseline(line, line_y);
        let extra_per_space = justify_extra_space(line, width, margin_left, margin_right);
        let mut cursor = x;
        for item in &line.items {
            match item {
                InlineItem::Text(run) => {
                    cursor = draw_text_run(
                        &mut content,
                        document,
                        run,
                        cursor,
                        baseline,
                        extra_per_space,
                        opacities,
                    );
                }
                InlineItem::Image(image) => {
                    cursor = draw_inline_image(
                        &mut content,
                        document,
                        line,
                        image,
                        cursor,
                        height - margin_top,
                        opacities,
                    );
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

    draw_form_controls(&mut content, page, base_font_id, base_font);
    draw_page_footer(
        &mut content,
        page,
        document,
        page_index,
        page_count,
        base_font_id,
        base_font,
    );

    content.finish().into_vec()
}

/// Maps an alpha value to its ExtGState index in `opacities`, or None when opaque.
fn state_for(opacities: &[f32], alpha: f32) -> Option<usize> {
    if alpha >= 0.999 {
        None
    } else {
        opacities
            .iter()
            .position(|value| (value - alpha).abs() < 0.001)
    }
}

fn draw_box_shadows(
    content: &mut Content,
    line: &Line,
    border_left: f32,
    line_y: f32,
    line_width: f32,
    opacities: &[f32],
) {
    for shadow in line.box_shadow.iter().filter(|_| line.visible) {
        let expand = shadow.spread + shadow.blur * 0.5;
        let shadow_left = border_left + shadow.offset_x - expand;
        let shadow_bottom = line_y - shadow.offset_y - expand;
        let shadow_width = line_width + expand * 2.0;
        let shadow_height = line.height + expand * 2.0;
        if shadow_width <= 0.0 || shadow_height <= 0.0 {
            continue;
        }
        let shadow_state = state_for(opacities, shadow.alpha);
        if let Some(state) = shadow_state {
            content.save_state();
            let name = format!("GS{}", state + 1);
            content.op("gs").operand(Name(name.as_bytes()));
        }
        content.set_fill_rgb(shadow.color[0], shadow.color[1], shadow.color[2]);
        let radius = line.border_radius;
        rounded_rect_path(
            content,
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
}

fn draw_background_image(
    content: &mut Content,
    document: &Document,
    line: &Line,
    clip: (f32, f32, f32, f32),
    origin: (f32, f32, f32, f32),
    line_width: f32,
    opacities: &[f32],
) {
    let (clip_left, clip_bottom, clip_width, clip_height) = clip;
    let (origin_left, origin_bottom, origin_width, origin_height) = origin;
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
                (None, Some(height)) => (natural_width * height / natural_height.max(1.0), height),
                (None, None) => (natural_width, natural_height),
            },
        };
        if tile_width > 0.0 && tile_height > 0.0 {
            let image_alpha = state_for(opacities, line.background_alpha);
            if let Some(state) = image_alpha {
                content.save_state();
                let name = format!("GS{}", state + 1);
                content.op("gs").operand(Name(name.as_bytes()));
            }
            content.save_state();
            rounded_rect_path(
                content,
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
}

fn draw_background_color(
    content: &mut Content,
    line: &Line,
    clip: (f32, f32, f32, f32),
    opacities: &[f32],
) {
    let (clip_left, clip_bottom, clip_width, clip_height) = clip;
    if let Some(color) = line.background.filter(|_| line.visible) {
        let background_alpha = state_for(opacities, line.background_alpha);
        if let Some(state) = background_alpha {
            content.save_state();
            let name = format!("GS{}", state + 1);
            content.op("gs").operand(Name(name.as_bytes()));
        }
        content.set_fill_rgb(color[0], color[1], color[2]);
        rounded_rect_path(
            content,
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
}

fn draw_border(
    content: &mut Content,
    line: &Line,
    margin_left: f32,
    line_y: f32,
    line_width: f32,
    opacities: &[f32],
) {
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
            let border_alpha = state_for(opacities, border.side_alpha(0));
            if let Some(state) = border_alpha {
                content.save_state();
                let name = format!("GS{}", state + 1);
                content.op("gs").operand(Name(name.as_bytes()));
            }
            content
                .set_stroke_rgb(color[0], color[1], color[2])
                .set_line_width(width);
            rounded_rect_path(
                content,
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
                let border_alpha = state_for(opacities, border.side_alpha(index));
                if let Some(state) = border_alpha {
                    content.save_state();
                    let name = format!("GS{}", state + 1);
                    content.op("gs").operand(Name(name.as_bytes()));
                }
                content.set_fill_rgb(color[0], color[1], color[2]);
                match index {
                    0 => draw_border_side(
                        content,
                        margin_left + line.left,
                        line_y + line.height - width,
                        line_width,
                        width,
                        style,
                        true,
                    ),
                    1 => draw_border_side(
                        content,
                        margin_left + line.left + line_width - width,
                        line_y,
                        line.height,
                        width,
                        style,
                        false,
                    ),
                    2 => draw_border_side(
                        content,
                        margin_left + line.left,
                        line_y,
                        line_width,
                        width,
                        style,
                        true,
                    ),
                    _ => draw_border_side(
                        content,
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
}

fn draw_outline(
    content: &mut Content,
    line: &Line,
    margin_left: f32,
    line_y: f32,
    line_width: f32,
    opacities: &[f32],
) {
    if let Some(outline) = line.outline.filter(|_| line.visible) {
        let outline_width = outline.width;
        let outline_alpha = state_for(opacities, outline.alpha);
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
            content,
            outline_x,
            outline_y + outline_height - outline_width,
            outline_width_box,
            outline_width,
            outline.style,
            true,
        );
        draw_border_side(
            content,
            outline_x,
            outline_y,
            outline_width_box,
            outline_width,
            outline.style,
            true,
        );
        draw_border_side(
            content,
            outline_x,
            outline_y,
            outline_height,
            outline_width,
            outline.style,
            false,
        );
        draw_border_side(
            content,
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
}

/// Baseline of the line's text. Raised runs (super) need room above the normal
/// baseline, so it moves down by the largest raise in the line.
fn line_baseline(line: &Line, line_y: f32) -> f32 {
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
    line_y + descent - raised
}

/// Extra space added to each space run so a justified line fills its width.
fn justify_extra_space(line: &Line, width: f32, margin_left: f32, margin_right: f32) -> f32 {
    if line.align == TextAlign::Justify {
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
    }
}

/// Draws one text run and returns the cursor after it.
fn draw_text_run(
    content: &mut Content,
    document: &Document,
    run: &Run,
    cursor: f32,
    baseline: f32,
    extra_per_space: f32,
    opacities: &[f32],
) -> f32 {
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
        return cursor + width;
    }
    if bytes.is_empty() {
        return cursor;
    }
    // `vertical-align` moves the glyphs but not the line box.
    let baseline = baseline + run.rise;
    for shadow in &run.text_shadow {
        let shadow_state = state_for(opacities, shadow.alpha);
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

    let run_alpha = state_for(opacities, run.alpha);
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
    cursor + width
}

/// Draws one inline image (raster or vector) and returns the cursor after it.
/// `page_top` is the page height minus the top margin.
fn draw_inline_image(
    content: &mut Content,
    document: &Document,
    line: &Line,
    image: &ImageItem,
    cursor: f32,
    page_top: f32,
    opacities: &[f32],
) -> f32 {
    if !image.visible {
        return cursor + image.width;
    }
    let top = line.top + (line.height - image.height) / 2.0;
    let y = page_top - top - image.height;
    let name = format!("Im{}", image.image + 1);

    match vector_image(document, image.image) {
        Some(vector) => draw_vector_image(
            content,
            vector,
            cursor,
            y,
            image.width,
            image.height,
            &|alpha: f32| state_for(opacities, alpha),
        ),
        None => {
            content
                .save_state()
                .transform([image.width, 0.0, 0.0, image.height, cursor, y])
                .x_object(Name(name.as_bytes()))
                .restore_state();
        }
    }

    cursor + image.width
}

/// Draws the outline box of every visible form control, in the Artifact marked content.
fn draw_form_controls(
    content: &mut Content,
    page: &Page,
    base_font_id: FontId,
    base_font: Option<&EmbeddedFont>,
) {
    let page_top = page.geometry.height - page.geometry.margin_top;
    content.begin_marked_content(Name(b"Artifact"));
    for line in &page.lines {
        let mut cursor = line_start_x(line, &page.geometry);
        let has_effects = !line.effects.is_empty();
        if has_effects {
            content.save_state();
            apply_line_effects(content, line, &page.geometry);
        }
        for item in &line.items {
            if let InlineItem::Form(form) = item
                && form.visible
            {
                draw_form_control(
                    content,
                    line,
                    form,
                    cursor,
                    page_top,
                    base_font_id,
                    base_font,
                );
            }
            cursor += inline_width(item);
        }
        if has_effects {
            content.restore_state();
        }
    }
    content.end_marked_content();
}

fn draw_form_control(
    content: &mut Content,
    line: &Line,
    form: &FormItem,
    cursor: f32,
    page_top: f32,
    base_font_id: FontId,
    base_font: Option<&EmbeddedFont>,
) {
    let top = line.top + (line.height - form.height) / 2.0;
    let y = page_top - top - form.height;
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

/// Draws the page text template (page numbers) at the configured location.
fn draw_page_footer(
    content: &mut Content,
    page: &Page,
    document: &Document,
    page_index: usize,
    page_count: usize,
    base_font_id: FontId,
    base_font: Option<&EmbeddedFont>,
) {
    let width = page.geometry.width;
    let height = page.geometry.height;
    let margin_top = page.geometry.margin_top;
    let margin_right = page.geometry.margin_right;
    let margin_bottom = page.geometry.margin_bottom;
    let margin_left = page.geometry.margin_left;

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
}
