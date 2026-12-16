use super::*;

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

pub(super) fn struct_role_name(role: StructureRole) -> &'static [u8] {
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

/// Horizontal position where a line's items start, honoring `text-align` within
/// the owning block's content box.
pub(super) fn line_start_x(line: &Line, geometry: &PageGeometry) -> f32 {
    let left = geometry.margin_left + line.left + line.text_inset;
    let page_width = geometry.width - geometry.margin_left - geometry.margin_right;
    let available = line.align_width.unwrap_or(page_width);
    match line.align {
        TextAlign::Left | TextAlign::Justify => left,
        TextAlign::Center => left + (available - line.width) / 2.0,
        TextAlign::Right => left + available - line.width,
    }
}

/// Emits the line's transform and clip effects into the current graphics state.
/// The caller wraps this in `q` and `Q`. Effects are in CSS layout space (y down,
/// relative to the margins) and are converted to PDF space here.
pub(super) fn apply_line_effects(content: &mut Content, line: &Line, geometry: &PageGeometry) {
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
