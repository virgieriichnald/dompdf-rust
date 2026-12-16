use super::*;

impl Collector {
    pub(in crate::layout) fn load_image_index(&mut self, src: &str) -> Option<usize> {
        let key = src.to_string();
        if let Some(cached) = self.image_cache.get(&key) {
            return *cached;
        }

        let loaded = read_bytes(src, &self.base, &self.policy)
            .and_then(|bytes| {
                if self
                    .image_byte_limit
                    .is_some_and(|limit| bytes.len() > limit)
                {
                    return None;
                }
                if src.to_ascii_lowercase().ends_with(".svg") {
                    String::from_utf8(bytes)
                        .ok()
                        .and_then(|text| render_svg(&text))
                } else {
                    load_image_bytes(&bytes)
                }
            })
            .map(|asset| {
                self.images.push(asset);
                self.images.len() - 1
            });
        self.image_cache.insert(key, loaded);
        loaded
    }

    pub(in crate::layout) fn push_image(
        &mut self,
        src: &str,
        alt: &str,
        attr_width: Option<f32>,
        attr_height: Option<f32>,
        style: &Style,
    ) {
        let index = match self.load_image_index(src) {
            Some(index) => index,
            // Like dompdf, a missing or unreadable image shows the broken-image
            // placeholder at the same size. Fall back to the alt text only when the
            // placeholder itself cannot be decoded.
            None => match self.broken_image_index() {
                Some(index) => index,
                None => {
                    self.push_text(alt, style);
                    return;
                }
            },
        };

        self.push_image_item(index, attr_width, attr_height, style);
    }

    pub(in crate::layout) fn broken_image_index(&mut self) -> Option<usize> {
        const KEY: &str = "\u{0}broken-image";
        if let Some(cached) = self.image_cache.get(KEY) {
            return *cached;
        }
        let loaded = load_image_bytes(BROKEN_IMAGE_PNG).map(|asset| {
            self.images.push(asset);
            self.images.len() - 1
        });
        self.image_cache.insert(KEY.to_string(), loaded);
        loaded
    }

    pub(in crate::layout) fn push_image_item(
        &mut self,
        index: usize,
        attr_width: Option<f32>,
        attr_height: Option<f32>,
        style: &Style,
    ) {
        let asset = &self.images[index];
        let natural_width = asset.width as f32 * self.px_scale;
        let natural_height = asset.height as f32 * self.px_scale;
        let (width, height) = match (attr_width, attr_height) {
            (Some(width), Some(height)) => (width, height),
            (Some(width), None) => (width, width * natural_height / natural_width),
            (None, Some(height)) => (height * natural_width / natural_height, height),
            (None, None) => (natural_width, natural_height),
        };

        let line_height = height.max(self.text_line_height(style));
        self.prepare_line(line_height);
        if !self.current.is_empty() && self.width + width > self.line_max_width {
            self.flush_line();
            self.prepare_line(line_height);
        }

        self.current.push(InlineItem::Image(ImageItem {
            image: index,
            width,
            height,
            link: self.link.clone(),
            visible: !style.visibility_hidden,
        }));
        self.width += width;
        self.height = self
            .height
            .max(height)
            .max(self.text_line_height(style));
    }

    pub(in crate::layout) fn push_form_item(&mut self, control: FormControl, width: f32, height: f32, style: &Style) {
        let line_height = height.max(self.text_line_height(style));
        self.prepare_line(line_height);
        if !self.current.is_empty() && self.width + width > self.line_max_width {
            self.flush_line();
            self.prepare_line(line_height);
        }
        self.current.push(InlineItem::Form(FormItem {
            control,
            width,
            height,
            visible: !style.visibility_hidden,
        }));
        self.width += width;
        self.height = self
            .height
            .max(height)
            .max(self.text_line_height(style));
    }
}
