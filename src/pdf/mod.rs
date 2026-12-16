use std::collections::HashSet;

use aes::Aes128;
use cbc::Encryptor;
use cbc::cipher::{BlockEncryptMut, KeyIvInit, generic_array::GenericArray};
use pdf_writer::types::{
    ActionType, AnnotationFlags, AnnotationType, CheckBoxState, CidFontType, FieldFlags, FieldType,
    FontFlags, PageMode, Quadding, StructRole, SystemInfo, TabOrder, UnicodeCmap,
};
use pdf_writer::writers::{Action, StructTreeRoot};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use rand::RngCore;

use crate::css::{
    BackgroundAttachment, BackgroundBox, BackgroundRepeat, BackgroundSize, BorderStyle, TextAlign,
};
use crate::layout::{
    Document, Effect, FontId, FontKind, FormControl, InlineItem, Line, Page, PageGeometry,
    StructureRole, VectorImage, VectorSegment, load_pdf_a_font, measure,
};

mod background;
mod build_content;
mod encrypt;
mod font;
mod form;
mod line;
mod meta;
mod outline;
mod postprocess;
mod vector;

use self::build_content::build_content;
use self::encrypt::encrypts;
use self::font::{collect_used_chars, hidden_name, write_embedded_font};
use self::form::{write_form_field, write_link};
use self::line::{inline_width, struct_role_kind};
use self::outline::{FontRefs, FormFont, FormRefs, build_outline_nodes, outline_descendant_count};
use self::postprocess::postprocess_pdf;
use self::vector::collect_opacities;

/// # Panics
/// When encryption is requested and the encrypted output cannot be built, this panics
/// instead of returning the plaintext PDF (fail closed).
pub fn write_pdf(document: &Document) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let used_chars = collect_used_chars(document);
    let catalog_id = Ref::new(1);
    let pages_id = Ref::new(2);
    let mut font_ids = (0..FontKind::all().len())
        .map(|index| Ref::new(3 + index as i32))
        .collect::<Vec<_>>();
    let image_refs = (0..document.images.len())
        .map(|index| Ref::new(17 + index as i32))
        .collect::<Vec<_>>();
    let image_alpha_refs = document
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            image
                .alpha
                .as_ref()
                .map(|_| Ref::new(17 + document.images.len() as i32 + index as i32))
        })
        .collect::<Vec<_>>();
    let mut font_base_id = 17 + document.images.len() as i32 * 2;
    let pdf_a_font_refs = if document.pdf_a || document.pdf_ua {
        let refs = (0..4)
            .map(|index| {
                let base = font_base_id + index * 5;
                FontRefs {
                    type0: Ref::new(base),
                    cid: Ref::new(base + 1),
                    descriptor: Ref::new(base + 2),
                    file: Ref::new(base + 3),
                    to_unicode: Ref::new(base + 4),
                }
            })
            .collect::<Vec<_>>();
        font_ids = refs
            .iter()
            .cycle()
            .take(FontKind::all().len())
            .map(|refs| refs.type0)
            .collect();
        font_base_id += 20;
        refs
    } else {
        Vec::new()
    };
    let font_refs = (0..document.fonts.len())
        .map(|index| {
            let base = font_base_id + index as i32 * 5;
            FontRefs {
                type0: Ref::new(base),
                cid: Ref::new(base + 1),
                descriptor: Ref::new(base + 2),
                file: Ref::new(base + 3),
                to_unicode: Ref::new(base + 4),
            }
        })
        .collect::<Vec<_>>();
    let mut next_id = font_base_id + document.fonts.len() as i32 * 5;
    let info_id = Ref::new(next_id);
    next_id += 1;

    let page_ids = (0..document.pages.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let content_ids = (0..document.pages.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let destinations_id = Ref::new(next_id);
    next_id += 1;
    let opacities = collect_opacities(document);
    let state_ids = (0..opacities.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let outlines_id = Ref::new(next_id);
    next_id += 1;
    let outline_item_ids = (0..document.bookmarks.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let mut form_pages = Vec::with_capacity(16);
    let mut form_alts = Vec::with_capacity(16);
    for (page_index, page) in document.pages.iter().enumerate() {
        for line in &page.lines {
            for item in &line.items {
                if let InlineItem::Form(form) = item {
                    form_pages.push(page_index);
                    form_alts.push(form.control.field_name().to_string());
                }
            }
        }
    }
    let form_count = form_pages.len();
    let form_ids = (0..form_count)
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let appearance_ids = (0..form_count)
        .map(|_| {
            let normal = Ref::new(next_id);
            next_id += 1;
            let alternate = Ref::new(next_id);
            next_id += 1;
            (normal, alternate)
        })
        .collect::<Vec<_>>();
    let script_action_ids = (0..document.scripts.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let struct_root_id = Ref::new(next_id);
    next_id += 1;
    let struct_document_id = Ref::new(next_id);
    next_id += 1;
    let struct_line_count = document
        .pages
        .iter()
        .map(|page| page.lines.len())
        .sum::<usize>();
    let struct_line_roles = document
        .pages
        .iter()
        .flat_map(|page| page.lines.iter())
        .map(|line| line.struct_role)
        .collect::<Vec<_>>();
    let struct_list_id = if struct_line_roles.contains(&StructureRole::ListItem) {
        let id = Ref::new(next_id);
        next_id += 1;
        Some(id)
    } else {
        None
    };
    let struct_element_ids = (0..struct_line_count)
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let struct_form_ids = (0..form_count)
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let struct_page_array_ids = (0..document.pages.len())
        .map(|_| {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        })
        .collect::<Vec<_>>();
    let mut page_struct_ids = Vec::with_capacity(document.pages.len());
    let mut struct_index = 0usize;
    for page in &document.pages {
        page_struct_ids
            .push(struct_element_ids[struct_index..struct_index + page.lines.len()].to_vec());
        struct_index += page.lines.len();
    }
    let outline_nodes = build_outline_nodes(document, &outline_item_ids);
    let destinations = document
        .anchors
        .iter()
        .filter_map(|anchor| {
            let geometry = document.pages.get(anchor.page)?.geometry;
            Some((
                anchor.name.clone(),
                anchor.page,
                geometry.height - anchor.top,
            ))
        })
        .collect::<Vec<_>>();

    {
        // With encryption on, destination keys are hashed: PDF names are not encrypted.
        let hide_names = encrypts(document);
        let mut dictionary = pdf.destinations(destinations_id);
        for (name, page_index, top) in &destinations {
            let key = if hide_names {
                hidden_name("dest", name)
            } else {
                name.clone()
            };
            dictionary
                .insert(Name(key.as_bytes()))
                .page(page_ids[*page_index])
                .xyz(0.0, *top, Some(0.0));
        }
    }
    if !outline_nodes.is_empty() {
        let top_level = outline_nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| node.parent.is_none().then_some(index))
            .collect::<Vec<_>>();
        let mut outline = pdf.outline(outlines_id);
        outline.count(outline_nodes.len() as i32);
        if let Some(&first) = top_level.first() {
            outline.first(outline_nodes[first].id);
        }
        if let Some(&last) = top_level.last() {
            outline.last(outline_nodes[last].id);
        }
    }
    for (script, &id) in document.scripts.iter().zip(script_action_ids.iter()) {
        pdf.indirect(id)
            .start::<Action>()
            .action_type(ActionType::JavaScript)
            .js_string(TextStr(script.code.as_str()))
            .finish();
    }

    {
        let mut catalog = pdf.catalog(catalog_id);
        catalog.pages(pages_id);
        if !form_ids.is_empty() {
            catalog.form().fields(form_ids.iter().copied());
        }
        if !script_action_ids.is_empty() {
            let mut names = catalog.names();
            let mut javascript = names.javascript();
            let mut entries = javascript.names();
            for (script, &id) in document.scripts.iter().zip(script_action_ids.iter()) {
                entries.insert(Str(script.name.as_bytes()), id);
            }
        }
        if !destinations.is_empty() {
            catalog.destinations(destinations_id);
        }
        if !outline_nodes.is_empty() {
            catalog
                .outlines(outlines_id)
                .page_mode(PageMode::UseOutlines);
        }
        if !struct_element_ids.is_empty() || !struct_form_ids.is_empty() {
            catalog.pair(Name(b"StructTreeRoot"), struct_root_id);
            catalog.mark_info().marked(true);
            if let Some(lang) = &document.lang {
                catalog.lang(TextStr(lang.as_str()));
            }
        }
        if document.pdf_ua {
            catalog.viewer_preferences().display_doc_title(true);
        }
    }

    if !struct_element_ids.is_empty() || !struct_form_ids.is_empty() {
        let struct_count = document.pages.len() + form_count;
        let mut root = pdf.indirect(struct_root_id).start::<StructTreeRoot>();
        {
            let mut children = root.children();
            children.items(std::iter::once(struct_document_id));
        }
        {
            let mut parent_tree = root.parent_tree();
            let mut nums = parent_tree.nums();
            for (page_index, &id) in struct_page_array_ids.iter().enumerate() {
                nums.insert(page_index as i32, id);
            }
            for (form_index, &id) in struct_form_ids.iter().enumerate() {
                nums.insert((document.pages.len() + form_index) as i32, id);
            }
        }
        root.parent_tree_next_key(struct_count as i32);
        root.finish();

        for (page_index, &id) in struct_page_array_ids.iter().enumerate() {
            pdf.indirect(id)
                .array()
                .items(page_struct_ids[page_index].iter().copied());
        }

        let struct_list_item_ids = struct_element_ids
            .iter()
            .zip(struct_line_roles.iter())
            .filter(|(_, role)| **role == StructureRole::ListItem)
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let mut document_children = Vec::new();
        if let Some(id) = struct_list_id {
            document_children.push(id);
        }
        document_children.extend(
            struct_element_ids
                .iter()
                .zip(struct_line_roles.iter())
                .filter(|(_, role)| **role != StructureRole::ListItem)
                .map(|(id, _)| *id),
        );
        document_children.extend(struct_form_ids.iter().copied());

        let mut document_element = pdf.struct_element(struct_document_id);
        document_element
            .kind(StructRole::Document)
            .parent(struct_root_id);
        document_element.children().items(document_children);
        document_element.finish();

        if let Some(id) = struct_list_id {
            let mut list_element = pdf.struct_element(id);
            list_element.kind(StructRole::L).parent(struct_document_id);
            list_element.children().items(struct_list_item_ids);
            list_element.finish();
        }

        for (page_index, page) in document.pages.iter().enumerate() {
            for (mcid, line) in page.lines.iter().enumerate() {
                let parent = if line.struct_role == StructureRole::ListItem {
                    struct_list_id.unwrap_or(struct_document_id)
                } else {
                    struct_document_id
                };
                let mut element = pdf.struct_element(page_struct_ids[page_index][mcid]);
                element
                    .kind(struct_role_kind(line.struct_role))
                    .parent(parent)
                    .page(page_ids[page_index]);
                element
                    .marked_content_child()
                    .page(page_ids[page_index])
                    .marked_content_id(mcid as i32);
                element.finish();
            }
        }
        for (index, &id) in struct_form_ids.iter().enumerate() {
            let page_index = form_pages[index];
            let mut element = pdf.struct_element(id);
            element
                .kind(StructRole::Form)
                .parent(struct_document_id)
                .page(page_ids[page_index])
                .alt(TextStr(form_alts[index].as_str()));
            element
                .object_child()
                .page(page_ids[page_index])
                .object(form_ids[index])
                .finish();
            element.finish();
        }
    }

    let mut info = pdf.document_info(info_id);
    info.creator(TextStr("html2pdf-rs"))
        .producer(TextStr("html2pdf-rs"));
    if let Some(title) = &document.metadata.title {
        info.title(TextStr(title));
    }
    if let Some(author) = &document.metadata.author {
        info.author(TextStr(author));
    }
    if let Some(subject) = &document.metadata.subject {
        info.subject(TextStr(subject));
    }
    if let Some(keywords) = &document.metadata.keywords {
        info.keywords(TextStr(keywords));
    }
    info.finish();

    for (index, node) in outline_nodes.iter().enumerate() {
        let mut item = pdf.outline_item(node.id);
        item.title(TextStr(node.title.as_str())).parent(
            node.parent
                .map_or(outlines_id, |index| outline_nodes[index].id),
        );
        if let Some(prev) = node.prev {
            item.prev(outline_nodes[prev].id);
        }
        if let Some(next) = node.next {
            item.next(outline_nodes[next].id);
        }
        if let Some(first) = node.first {
            item.first(outline_nodes[first].id);
        }
        if let Some(last) = node.last {
            item.last(outline_nodes[last].id);
        }
        let descendants = outline_descendant_count(&outline_nodes, index);
        if descendants > 0 {
            item.count(descendants as i32);
        }
        item.dest().page(page_ids[node.page]).xyz(
            0.0,
            document.pages[node.page].geometry.height - node.top,
            None,
        );
        item.finish();
    }

    if document.pdf_a || document.pdf_ua {
        for (index, refs) in pdf_a_font_refs.iter().enumerate() {
            let bold = index == 1 || index == 3;
            let italic = index >= 2;
            if let Some(font) = load_pdf_a_font(bold, italic) {
                write_embedded_font(
                    &mut pdf,
                    &font,
                    refs,
                    &used_chars,
                    document.font_subsetting,
                    encrypts(document),
                );
            }
        }
    } else {
        for (&id, kind) in font_ids.iter().zip(FontKind::all()) {
            let encoding = if kind.is_font_specific() {
                b"FontSpecific".as_slice()
            } else {
                b"WinAnsiEncoding".as_slice()
            };
            pdf.type1_font(id)
                .base_font(Name(kind.base_font_name()))
                .encoding_predefined(Name(encoding));
        }
    }

    for (&id, &alpha) in state_ids.iter().zip(opacities.iter()) {
        pdf.ext_graphics(id)
            .non_stroking_alpha(alpha)
            .stroking_alpha(alpha);
    }

    for ((asset, &id), alpha_id) in document
        .images
        .iter()
        .zip(image_refs.iter())
        .zip(image_alpha_refs.iter())
    {
        let pixels = if document.pdf_a {
            asset.flattened_pixels()
        } else {
            asset.pixels.clone()
        };
        let mut image = pdf.image_xobject(id, pixels.as_slice());
        image
            .width(asset.width as i32)
            .height(asset.height as i32)
            .color_space_name(Name(b"DeviceRGB"))
            .bits_per_component(8);
        if !document.pdf_a
            && let Some(id) = alpha_id
        {
            image.s_mask(*id);
        }
        image.finish();

        if !document.pdf_a
            && let (Some(id), Some(alpha)) = (alpha_id, asset.alpha.as_ref())
        {
            pdf.image_xobject(*id, alpha.as_slice())
                .width(asset.width as i32)
                .height(asset.height as i32)
                .color_space_name(Name(b"DeviceGray"))
                .bits_per_component(8)
                .finish();
        }
    }

    for (font, refs) in document.fonts.iter().zip(font_refs.iter()) {
        write_embedded_font(
            &mut pdf,
            font,
            refs,
            &used_chars,
            document.font_subsetting,
            encrypts(document),
        );
    }

    for (page_index, page) in document.pages.iter().enumerate() {
        let page_id = page_ids[page_index];
        let content_id = content_ids[page_index];

        let content = build_content(page, document, page_index, document.pages.len(), &opacities);
        pdf.stream(content_id, content.as_slice()).finish();

        let mut links = Vec::new();
        for line in &page.lines {
            for link in &line.links {
                let link_id = Ref::new(next_id);
                next_id += 1;
                let target = link.uri.strip_prefix('#').and_then(|fragment| {
                    document
                        .anchors
                        .iter()
                        .find(|anchor| anchor.name == fragment)
                        .and_then(|anchor| {
                            page_ids.get(anchor.page).map(|&target_page_id| {
                                (
                                    target_page_id,
                                    document.pages[anchor.page].geometry.height - anchor.top,
                                )
                            })
                        })
                });
                write_link(
                    &mut pdf,
                    link_id,
                    page_id,
                    &page.geometry,
                    line,
                    link,
                    target,
                );
                links.push(link_id);
            }
        }

        let mut form_widgets = Vec::new();
        let mut form_index = 0usize;
        for line in &page.lines {
            let mut cursor = page.geometry.margin_left + line.left;
            for item in &line.items {
                if let InlineItem::Form(form) = item {
                    let top = line.top + (line.height - form.height) / 2.0;
                    let bottom =
                        page.geometry.height - page.geometry.margin_top - top - form.height;
                    let rect = Rect::new(cursor, bottom, cursor + form.width, bottom + form.height);
                    if let Some(&id) = form_ids.get(form_index) {
                        let (normal_ap, alternate_ap) = appearance_ids[form_index];
                        write_form_field(
                            &mut pdf,
                            page_id,
                            rect,
                            &form.control,
                            FormRefs {
                                field: id,
                                appearances: (normal_ap, alternate_ap),
                                struct_parent: (document.pages.len() + form_index) as i32,
                                font: FormFont {
                                    id: font_ids[0],
                                    font: if document.pdf_a || document.pdf_ua {
                                        FontId::Embedded(0)
                                    } else {
                                        FontId::Builtin(FontKind::HelveticaRegular)
                                    },
                                    embedded: if document.pdf_a || document.pdf_ua {
                                        document.fonts.first()
                                    } else {
                                        None
                                    },
                                },
                            },
                            encrypts(document),
                        );
                        form_widgets.push(id);
                        form_index += 1;
                    }
                }
                cursor += inline_width(item);
            }
        }

        let mut page_writer = pdf.page(page_id);
        page_writer.parent(pages_id).media_box(Rect::new(
            0.0,
            0.0,
            page.geometry.width,
            page.geometry.height,
        ));
        if document.pdf_ua {
            page_writer.tab_order(TabOrder::StructureOrder);
        }
        if !struct_element_ids.is_empty() || !struct_form_ids.is_empty() {
            page_writer.struct_parents(page_index as i32);
        }

        {
            let mut resources = page_writer.resources();
            let mut fonts = resources.fonts();
            for (index, &id) in font_ids.iter().enumerate() {
                let name = format!("F{}", index + 1);
                fonts.pair(Name(name.as_bytes()), id);
            }
            for (index, _) in document.fonts.iter().enumerate() {
                let name = format!("E{}", index + 1);
                fonts.pair(Name(name.as_bytes()), font_refs[index].type0);
            }
            fonts.finish();

            if !state_ids.is_empty() {
                let mut states = resources.ext_g_states();
                for (index, &id) in state_ids.iter().enumerate() {
                    let name = format!("GS{}", index + 1);
                    states.pair(Name(name.as_bytes()), id);
                }
            }

            let mut x_objects = resources.x_objects();
            for (index, &id) in image_refs.iter().enumerate() {
                let name = format!("Im{}", index + 1);
                x_objects.pair(Name(name.as_bytes()), id);
            }
        }

        page_writer.contents(content_id);
        if !links.is_empty() || !form_widgets.is_empty() {
            page_writer.annotations(links.into_iter().chain(form_widgets));
        }
        page_writer.finish();
    }

    pdf.pages(pages_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);

    let bytes = pdf.finish();
    if document.pdf_a || document.pdf_ua || encrypts(document) {
        postprocess_pdf(bytes, document)
    } else {
        bytes
    }
}
