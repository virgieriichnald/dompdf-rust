use super::*;

#[derive(Clone, Debug)]
pub struct Document {
    pub pages: Vec<Page>,
    pub anchors: Vec<Anchor>,
    pub bookmarks: Vec<Bookmark>,
    pub images: Vec<ImageAsset>,
    pub fonts: Vec<EmbeddedFont>,
    pub counter_styles: Vec<CounterStyle>,
    pub scripts: Vec<Script>,
    pub lang: Option<String>,
    pub metadata: Metadata,
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub page_text: Option<String>,
    pub page_text_location: PageTextLocation,
    pub user_password: Option<String>,
    pub owner_password: Option<String>,
    pub aes_encrypt: bool,
    pub pdf_a: bool,
    pub pdf_ua: bool,
    pub px_scale: f32,
    pub debug_layout: bool,
    pub font_subsetting: bool,
}

impl Document {
    pub fn from_html(html: &str) -> Self {
        Self::from_html_with_base(html, Path::new("."))
    }

    pub fn from_html_with_base(html: &str, base: &Path) -> Self {
        Self::from_html_with_options(html, base, &Options::default())
    }

    pub fn from_html_with_options(html: &str, base: &Path, options: &Options) -> Self {
        let document_folder = base.to_path_buf();
        let parsed = Html::parse_document(html);
        let base = resolve_base(&parsed, base);
        let mut metadata = parse_metadata(&parsed);
        let lang = parse_lang(&parsed);
        let scripts = if options.no_javascript {
            Vec::new()
        } else {
            collect_scripts(&parsed)
        };
        if let Some(title) = &options.title {
            metadata.title = Some(title.clone());
        }
        if let Some(author) = &options.author {
            metadata.author = Some(author.clone());
        }
        if let Some(subject) = &options.subject {
            metadata.subject = Some(subject.clone());
        }
        if let Some(keywords) = &options.keywords {
            metadata.keywords = Some(keywords.clone());
        }
        let mut options = options.clone();
        // Like dompdf's chroot: local files stay inside the document's folder unless the caller widens it.
        if options.resource.chroot.is_none() {
            options.resource.chroot = Some(document_folder);
        }
        let provisional_media = MediaContext {
            media_type: options.media_type.clone(),
            width: options.width * options.dpi / 72.0,
            height: options.height * options.dpi / 72.0,
        };
        let page_rules = parse_page_rules(
            &parsed,
            &base,
            options.dpi,
            &provisional_media,
            &options.resource,
        );
        let default_page = page_rules.default.clone();
        if let Some(width) = default_page.width {
            options.width = width;
        }
        if let Some(height) = default_page.height {
            options.height = height;
        }
        if let Some(margin) = default_page.margin {
            options.margin = margin;
        }
        let media = MediaContext {
            media_type: options.media_type.clone(),
            width: options.width * options.dpi / 72.0,
            height: options.height * options.dpi / 72.0,
        };
        let rules = parse_styles(&parsed, &base, &media, &options.resource);
        let font_faces = parse_font_faces(&parsed, &base, &media, &options.resource);
        let counter_styles = parse_counter_styles(&parsed, &base, &media, &options.resource);
        let base_style = Style {
            font_family: options.default_font.clone(),
            px_scale: px_scale(options.dpi),
            containing_width: (options.width - 2.0 * options.margin).max(1.0),
            containing_height: (options.height - 2.0 * options.margin).max(1.0),
            line_height: 1.2,
            ..Style::default()
        };
        let geometry = PageGeometry::uniform(options.width, options.height, options.margin);
        let mut collector = Collector::new(
            geometry,
            &base,
            base_style.px_scale,
            options.image_byte_limit,
            options.resource.clone(),
            page_rules,
            counter_styles.clone(),
        );
        collector.font_height_ratio = options.font_height_ratio;
        collector.pdf_a = options.pdf_a || options.pdf_ua;
        if collector.pdf_a {
            collector.load_pdf_a_fonts();
        }
        let initial_geometry = collector.geometry_for(0);
        collector.pages[0].geometry = initial_geometry;
        collector.apply_geometry(initial_geometry);

        collector.load_fonts(&font_faces);
        if let Some(dir) = &options.font_dir {
            collector.load_font_dir(Path::new(dir));
        }
        walk(
            parsed.root_element(),
            &base_style,
            &rules,
            &mut collector,
            PageBreak::Auto,
        );
        collector.flush_line();
        collector.flush_pending_after();
        // A fixed element repeats on every page after the one it was laid out on.
        for (origin, overlays) in std::mem::take(&mut collector.fixed_overlays) {
            for index in origin + 1..collector.pages.len() {
                collector.pages[index]
                    .overlays
                    .extend(overlays.iter().cloned());
            }
        }

        Document {
            pages: collector.pages,
            anchors: collector.anchors,
            bookmarks: collector.bookmarks,
            images: collector.images,
            fonts: collector.fonts,
            counter_styles: collector.counter_styles,
            scripts,
            lang,
            metadata,
            width: options.width,
            height: options.height,
            margin: options.margin,
            page_text: options.page_text.clone(),
            page_text_location: options.page_text_location,
            user_password: options.user_password.clone(),
            owner_password: options.owner_password.clone(),
            aes_encrypt: options.aes_encrypt,
            pdf_a: options.pdf_a,
            pdf_ua: options.pdf_ua,
            px_scale: base_style.px_scale,
            debug_layout: options.debug_layout,
            font_subsetting: options.font_subsetting,
        }
    }
}

pub(super) fn resolve_base(html: &Html, base: &Path) -> PathBuf {
    let selector = Selector::parse("base[href]").expect("valid selector");
    let Some(element) = html.select(&selector).next() else {
        return base.to_path_buf();
    };
    let Some(href) = element.value().attr("href") else {
        return base.to_path_buf();
    };
    if href.starts_with("data:")
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with(['/', '\\'])
        || crate::is_prefixed_path(href)
    {
        return base.to_path_buf();
    }

    let joined = base.join(href);
    if href.ends_with('/') {
        joined
    } else {
        joined
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| base.to_path_buf())
    }
}

pub(super) fn collect_scripts(html: &Html) -> Vec<Script> {
    let mut scripts = Vec::new();
    let mut inline = 0usize;

    for node in html.root_element().descendants() {
        let Some(element) = ElementRef::wrap(node) else {
            continue;
        };
        if element.value().name() == "script" {
            let code = element.text().collect::<String>().trim().to_string();
            if !code.is_empty() {
                scripts.push(Script {
                    name: format!("Script{}", scripts.len() + 1),
                    code,
                });
            }
        }
        for (key, value) in element.value().attrs() {
            if key.starts_with("on") && !value.trim().is_empty() {
                inline += 1;
                scripts.push(Script {
                    name: format!("Inline{inline}"),
                    code: value.to_string(),
                });
            }
        }
    }

    scripts
}

pub(super) fn inline_script(element: &ElementRef) -> Option<String> {
    let handlers = element
        .value()
        .attrs()
        .filter(|(key, value)| key.starts_with("on") && !value.trim().is_empty())
        .map(|(_, value)| value.to_string())
        .collect::<Vec<_>>();
    (!handlers.is_empty()).then(|| handlers.join(";"))
}

pub(super) fn element_text(element: &ElementRef) -> String {
    let mut text = String::new();
    collect_element_text(*element, &mut text);
    normalize_title(&text)
}

pub(super) fn parse_lang(html: &Html) -> Option<String> {
    html.root_element()
        .attr("lang")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

pub(super) fn parse_metadata(html: &Html) -> Metadata {
    let title_selector = Selector::parse("title").expect("valid selector");
    let meta_selector = Selector::parse("meta[name]").expect("valid selector");
    let mut metadata = Metadata::default();

    if let Some(element) = html.select(&title_selector).next() {
        let title = element.text().collect::<String>().trim().to_string();
        if !title.is_empty() {
            metadata.title = Some(title);
        }
    }

    for element in html.select(&meta_selector) {
        let value = element.value();
        let Some(name) = value.attr("name") else {
            continue;
        };
        let Some(content) = value.attr("content") else {
            continue;
        };
        let content = content.trim();
        if content.is_empty() {
            continue;
        }

        match name.to_ascii_lowercase().as_str() {
            "author" => metadata.author = Some(content.to_string()),
            "description" => metadata.subject = Some(content.to_string()),
            "keywords" => metadata.keywords = Some(content.to_string()),
            _ => {}
        }
    }

    metadata
}

pub(super) fn resolve_uri(href: &str, base: &Path) -> String {
    if href.starts_with('#')
        || href.starts_with("data:")
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with("mailto:")
        || href.starts_with("tel:")
        || href.starts_with("//")
    {
        return href.to_string();
    }
    base.join(href).to_string_lossy().into_owned()
}
