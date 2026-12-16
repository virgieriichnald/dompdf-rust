use super::*;

pub(super) fn form_control(
    element: &ElementRef,
    style: &Style,
    collector: &Collector,
    width: &mut f32,
    height: &mut f32,
) -> FormControl {
    let tag = element.value().name();
    let input_type = element.attr("type").unwrap_or("text").to_ascii_lowercase();
    let js = inline_script(element);
    let name = element
        .attr("name")
        .or_else(|| element.attr("id"))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("field{}", collector.form_count + 1));
    let required = element.attr("required").is_some();
    let read_only = element.attr("readonly").is_some();
    let max_len = element
        .attr("maxlength")
        .and_then(|value| value.parse().ok());
    let mut value = element.attr("value").unwrap_or_default().to_string();
    if value.is_empty() && matches!(tag, "textarea" | "button") {
        value = element_text(element);
    }

    match tag {
        "textarea" => {
            *width = element
                .attr("cols")
                .and_then(|value| value.parse::<f32>().ok())
                .map(|cols| cols * style.font_size * 0.6)
                .unwrap_or(160.0);
            *height = element
                .attr("rows")
                .and_then(|value| value.parse::<f32>().ok())
                .map(|rows| rows * style.font_size * 1.4)
                .unwrap_or(48.0);
            FormControl::Text {
                name,
                value,
                password: false,
                multiline: true,
                max_len,
                required,
                read_only,
                js,
            }
        }
        "select" => {
            let mut options = Vec::new();
            let mut selected = None;
            for node in element.descendants() {
                let Some(option) = ElementRef::wrap(node) else {
                    continue;
                };
                if option.value().name() != "option" {
                    continue;
                }
                let label = option.text().collect::<String>().trim().to_string();
                if label.is_empty() {
                    continue;
                }
                if option.attr("selected").is_some() && selected.is_none() {
                    selected = Some(label.clone());
                }
                options.push(label);
            }
            *width = options
                .iter()
                .map(|label| label.chars().count())
                .max()
                .map(|len| (len.max(8) as f32) * style.font_size * 0.6 + 18.0)
                .unwrap_or(120.0)
                .min(240.0);
            *height = 20.0;
            FormControl::Choice {
                name,
                options,
                value: selected.or_else(|| (!value.is_empty()).then_some(value)),
                combo: element.attr("multiple").is_none(),
                multiple: element.attr("multiple").is_some(),
                js,
            }
        }
        "button" => {
            let caption = if value.is_empty() {
                "Button".to_string()
            } else {
                value
            };
            *width = (caption.chars().count().max(6) as f32) * style.font_size * 0.6 + 16.0;
            *height = 20.0;
            FormControl::PushButton { name, caption, js }
        }
        _ => match input_type.as_str() {
            "checkbox" => {
                *width = 14.0;
                *height = 14.0;
                FormControl::CheckBox {
                    name,
                    checked: element.attr("checked").is_some(),
                    required,
                    js,
                }
            }
            "radio" => {
                *width = 14.0;
                *height = 14.0;
                FormControl::Radio {
                    name,
                    value,
                    checked: element.attr("checked").is_some(),
                    js,
                }
            }
            "submit" | "button" | "reset" => {
                let caption = if value.is_empty() {
                    match input_type.as_str() {
                        "submit" => "Submit",
                        "reset" => "Reset",
                        _ => "Button",
                    }
                    .to_string()
                } else {
                    value
                };
                *width = (caption.chars().count().max(6) as f32) * style.font_size * 0.6 + 16.0;
                *height = 20.0;
                FormControl::PushButton { name, caption, js }
            }
            _ => {
                if value.is_empty() {
                    value = element_text(element);
                }
                *width = element
                    .attr("size")
                    .and_then(|value| value.parse::<f32>().ok())
                    .map(|size| size * style.font_size * 0.6)
                    .unwrap_or(120.0);
                *height = if input_type == "hidden" { 0.0 } else { 20.0 };
                FormControl::Text {
                    name,
                    value,
                    password: input_type == "password",
                    multiline: false,
                    max_len,
                    required,
                    read_only,
                    js,
                }
            }
        },
    }
}
