use super::*;
use scraper::ElementRef;

type CascadedDeclaration = (bool, u32, u32, usize, Declaration);

pub fn style_for(element: &ElementRef, parent: &Style, rules: &[Rule]) -> Style {
    let tag = element.value().name();
    let mut style = style_for_tag(tag, parent);
    let mut declarations = collect_matching_declarations(element, rules, PseudoElement::None);

    if let Some(inline) = element.attr("style") {
        for declaration in parse_declarations_detailed(inline) {
            declarations.push((declaration.important, 2u32, 0, 0, declaration));
        }
    }

    for attribute in presentational_declarations(element) {
        declarations.push((false, 1u32, 0, 0, attribute));
    }

    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

pub fn pseudo_style_for(
    element: &ElementRef,
    parent: &Style,
    rules: &[Rule],
    pseudo: PseudoElement,
) -> Style {
    let mut style = Style::inherited(parent);
    let declarations = collect_matching_declarations(element, rules, pseudo);
    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

pub(super) fn collect_matching_declarations(
    element: &ElementRef,
    rules: &[Rule],
    pseudo: PseudoElement,
) -> Vec<CascadedDeclaration> {
    let mut declarations = Vec::new();
    let tag = element.value().name();
    for rule in rules
        .iter()
        .filter(|rule| rule.pseudo == pseudo)
        .filter(|rule| {
            rule.subject_tag
                .as_deref()
                .is_none_or(|subject| subject.eq_ignore_ascii_case(tag))
        })
        .filter(|rule| {
            rule.selectors
                .iter()
                .any(|selector| selector.matches(element))
        })
    {
        for declaration in &rule.declarations {
            declarations.push((
                declaration.important,
                rule.origin,
                rule.specificity,
                rule.order,
                declaration.clone(),
            ));
        }
    }
    declarations
}

pub(super) fn apply_cascaded(
    style: &mut Style,
    parent: &Style,
    mut declarations: Vec<CascadedDeclaration>,
) {
    declarations.sort_by_key(|(important, origin, specificity, order, _)| {
        (*important, *origin, *specificity, *order)
    });

    let values = declarations
        .into_iter()
        .map(|(_, _, _, _, declaration)| declaration)
        .collect::<Vec<_>>();

    let mut variables = parent.variables.clone();
    for declaration in &values {
        if let Some(name) = declaration.property.strip_prefix("--") {
            let name = name.trim().to_ascii_lowercase();
            let value = resolve_value(&declaration.value, &variables, 0);
            variables.insert(name, value);
        }
    }

    let resolved = values
        .into_iter()
        .map(|mut declaration| {
            declaration.value = resolve_value(&declaration.value, &variables, 0);
            declaration
        })
        .collect::<Vec<_>>();
    style.variables = variables;
    apply_style_declarations(
        style,
        &resolved,
        parent.font_size,
        parent.containing_width,
        parent.containing_height,
    );
    // `vertical-align: inherit` (dompdf's UA sheet sets it on td/th, middle on tr).
    if resolved
        .iter()
        .rev()
        .find(|declaration| declaration.property == "vertical-align")
        .is_some_and(|declaration| declaration.value.trim().eq_ignore_ascii_case("inherit"))
    {
        style.vertical_align = parent.vertical_align;
        style.baseline_shift = parent.baseline_shift;
    }
}
