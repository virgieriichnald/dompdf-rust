use super::*;
use super::font::{encode_font_text, hidden_name};
use super::outline::{FormFont, FormRefs};

pub(super) fn write_form_field(
    pdf: &mut Pdf,
    page_id: Ref,
    rect: Rect,
    control: &FormControl,
    refs: FormRefs<'_>,
    hide_names: bool,
) {
    let id = refs.field;
    // Radio on-state: a PDF name, so with encryption on it is hashed (see hidden_name).
    let radio_on = match control {
        FormControl::Radio { value, .. } => {
            if hide_names {
                hidden_name("On", value)
            } else {
                value.clone()
            }
        }
        _ => String::new(),
    };
    let appearances = refs.appearances;
    let font = refs.font;
    let width = rect.x2 - rect.x1;
    let height = rect.y2 - rect.y1;
    let toggle = matches!(
        control,
        FormControl::CheckBox { .. } | FormControl::Radio { .. }
    );
    let checked = match control {
        FormControl::CheckBox { checked, .. } | FormControl::Radio { checked, .. } => *checked,
        _ => false,
    };
    let state = match control {
        FormControl::CheckBox { checked, .. } => Name(if *checked { b"Yes" } else { b"Off" }),
        FormControl::Radio { checked, .. } => Name(if *checked {
            radio_on.as_bytes()
        } else {
            b"Off"
        }),
        _ => Name(b"Off"),
    };
    write_form_appearance(pdf, appearances.0, width, height, control, checked, font);
    if toggle {
        write_form_appearance(pdf, appearances.1, width, height, control, !checked, font);
    }

    let mut field = pdf.form_field(id);
    field.partial_name(TextStr(control.field_name()));
    field.alternate_name(TextStr(control.field_name()));
    let mut caption = None;
    match control {
        FormControl::Text {
            value,
            password,
            multiline,
            max_len,
            required,
            read_only,
            ..
        } => {
            let mut flags = FieldFlags::empty();
            if *password {
                flags |= FieldFlags::PASSWORD;
            }
            if *multiline {
                flags |= FieldFlags::MULTILINE;
            }
            if *required {
                flags |= FieldFlags::REQUIRED;
            }
            if *read_only {
                flags |= FieldFlags::READ_ONLY;
            }
            field
                .field_type(FieldType::Text)
                .field_flags(flags)
                .text_value(TextStr(value.as_str()))
                .text_default_value(TextStr(value.as_str()))
                .vartext_quadding(Quadding::Left);
            if let Some(max_len) = max_len {
                field.text_max_len(*max_len);
            }
        }
        FormControl::CheckBox {
            checked, required, ..
        } => {
            let value = || {
                if *checked {
                    CheckBoxState::Yes
                } else {
                    CheckBoxState::Off
                }
            };
            let mut flags = FieldFlags::empty();
            if *required {
                flags |= FieldFlags::REQUIRED;
            }
            field
                .field_type(FieldType::Button)
                .field_flags(flags)
                .checkbox_value(value())
                .checkbox_default_value(value());
        }
        FormControl::Radio { checked, .. } => {
            let state = if *checked {
                Name(radio_on.as_bytes())
            } else {
                Name(b"Off")
            };
            field
                .field_type(FieldType::Button)
                .field_flags(FieldFlags::RADIO | FieldFlags::NO_TOGGLE_TO_OFF)
                .radio_value(state)
                .radio_default_value(state);
        }
        FormControl::Choice {
            options,
            value,
            combo,
            multiple,
            ..
        } => {
            let mut flags = FieldFlags::empty();
            if *combo {
                flags |= FieldFlags::COMBO;
            }
            if *multiple {
                flags |= FieldFlags::MULTI_SELECT;
            }
            field.field_type(FieldType::Choice).field_flags(flags);
            field
                .choice_options()
                .options(options.iter().map(|option| TextStr(option.as_str())))
                .finish();
            field.choice_value(value.as_deref().map(TextStr));
        }
        FormControl::PushButton { caption: text, .. } => {
            caption = Some(text.clone());
            field
                .field_type(FieldType::Button)
                .field_flags(FieldFlags::PUSHBUTTON);
        }
    }

    let mut widget = field.into_annotation();
    widget
        .rect(rect)
        .page(page_id)
        .flags(AnnotationFlags::PRINT)
        .struct_parent(refs.struct_parent);
    if let Some(caption) = caption {
        widget
            .appearance_characteristics()
            .normal_caption(TextStr(caption.as_str()))
            .finish();
    }
    let js = match control {
        FormControl::Text { js, .. }
        | FormControl::CheckBox { js, .. }
        | FormControl::Radio { js, .. }
        | FormControl::Choice { js, .. }
        | FormControl::PushButton { js, .. } => js.as_deref(),
    };
    if let Some(js) = js {
        widget
            .action()
            .action_type(ActionType::JavaScript)
            .js_string(TextStr(js));
    }

    if toggle {
        widget.appearance_state(state);
        widget
            .appearance()
            .normal()
            .streams()
            .pairs(if state.0 == b"Off" {
                vec![(state, appearances.0)]
            } else {
                vec![(state, appearances.0), (Name(b"Off"), appearances.1)]
            });
    } else {
        widget.appearance().normal().stream(appearances.0);
    }
    widget.finish();
}

fn write_form_appearance(
    pdf: &mut Pdf,
    id: Ref,
    width: f32,
    height: f32,
    control: &FormControl,
    checked: bool,
    font: FormFont<'_>,
) {
    let content = build_form_appearance(width, height, control, checked, font);
    let mut xobject = pdf.form_xobject(id, &content);
    xobject.bbox(Rect::new(0.0, 0.0, width, height));
    xobject.resources().fonts().pair(Name(b"F1"), font.id);
    xobject.finish();
}

fn build_form_appearance(
    width: f32,
    height: f32,
    control: &FormControl,
    checked: bool,
    font: FormFont<'_>,
) -> Vec<u8> {
    let mut content = Content::new();
    content.begin_marked_content(Name(b"Artifact"));
    content.set_fill_rgb(1.0, 1.0, 1.0);
    content.rect(0.0, 0.0, width, height);
    content.fill_nonzero();
    content.set_stroke_rgb(0.55, 0.55, 0.55);
    content.set_line_width(0.6);
    content.rect(0.5, 0.5, width - 1.0, height - 1.0);
    content.stroke();

    match control {
        FormControl::CheckBox { .. } | FormControl::Radio { .. } => {
            if checked {
                let size = height.min(width) * 0.45;
                let x = (width - size) / 2.0;
                let y = (height - size) / 2.0;
                content.set_fill_rgb(0.0, 0.0, 0.0);
                content.rect(x, y, size, size);
                content.fill_nonzero();
            }
        }
        _ => {
            let text = match control {
                FormControl::Text { value, .. } => value.as_str(),
                FormControl::Choice { value, .. } => value.as_deref().unwrap_or(""),
                FormControl::PushButton { caption, .. } => caption.as_str(),
                _ => "",
            };
            if !text.is_empty() {
                let size = (height * 0.55).clamp(5.0, 11.0);
                content.set_fill_rgb(0.0, 0.0, 0.0);
                content
                    .begin_text()
                    .set_text_matrix([1.0, 0.0, 0.0, 1.0, 3.0, height * 0.28])
                    .set_font(Name(b"F1"), size)
                    .show(Str(&encode_font_text(text, font.font, font.embedded)))
                    .end_text();
            }
        }
    }
    content.end_marked_content();
    content.finish().into_vec()
}

pub(super) fn write_link(
    pdf: &mut Pdf,
    link_id: Ref,
    page_id: Ref,
    geometry: &crate::layout::PageGeometry,
    line: &crate::layout::Line,
    link: &crate::layout::LinkRect,
    target: Option<(Ref, f32)>,
) {
    let x = geometry.margin_left + line.left + link.x;
    let top = geometry.height - geometry.margin_top - line.top;
    let bottom = top - line.height;

    let mut annotation = pdf.annotation(link_id);
    annotation
        .subtype(AnnotationType::Link)
        .rect(Rect::new(x, bottom, x + link.width, top))
        .page(page_id);
    {
        let mut action = annotation.action();
        if let Some((target_page_id, target_top)) = target {
            action
                .action_type(ActionType::GoTo)
                .destination()
                .page(target_page_id)
                .xyz(0.0, target_top, Some(0.0));
        } else {
            action
                .action_type(ActionType::Uri)
                .uri(Str(link.uri.as_bytes()));
        }
    }
    annotation.finish();
}
