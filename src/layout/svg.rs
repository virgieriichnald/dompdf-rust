use super::*;

pub(super) fn load_image_bytes(bytes: &[u8]) -> Option<ImageAsset> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    let rgba = image.into_raw();
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    let mut alpha = Vec::with_capacity(width as usize * height as usize);
    let mut has_alpha = false;

    for channel in rgba.as_chunks::<4>().0 {
        pixels.extend_from_slice(&channel[..3]);
        alpha.push(channel[3]);
        has_alpha |= channel[3] != 255;
    }

    Some(ImageAsset {
        width,
        height,
        pixels,
        alpha: has_alpha.then_some(alpha),
        vector: None,
    })
}

// Caps inline SVG canvas size so a hostile width/height cannot force a huge allocation.
pub(super) const MAX_SVG_SIDE: u32 = 16_384;
pub(super) const MAX_SVG_PIXELS: u64 = 64 * 1024 * 1024;

/// usvg options with string hrefs disabled, so inline SVG cannot read local files.
/// Data URIs still decode through the default resolver.
pub(super) fn svg_options() -> resvg::usvg::Options<'static> {
    let mut options = resvg::usvg::Options::default();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options
}

pub(super) fn render_svg(svg: &str) -> Option<ImageAsset> {
    let options = svg_options();
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let width = tree.size().width().max(1.0) as u32;
    let height = tree.size().height().max(1.0) as u32;
    if width == 0
        || height == 0
        || width > MAX_SVG_SIDE
        || height > MAX_SVG_SIDE
        || width as u64 * height as u64 > MAX_SVG_PIXELS
    {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let mut asset = load_image_bytes(&pixmap.encode_png().ok()?)?;
    asset.vector = Some(vector_svg(&tree));
    Some(asset)
}

/// Converts an SVG tree into paths. Gradients use their first stop colour, and
/// clip paths, masks, filters, images and text are not drawn, so the result
/// approximates the raster output.
pub(super) fn vector_svg(tree: &resvg::usvg::Tree) -> VectorImage {
    let size = tree.size();
    let mut paths = Vec::new();
    collect_vector_paths(tree.root(), 1.0, &mut paths);
    VectorImage {
        width: size.width(),
        height: size.height(),
        paths,
    }
}

pub(super) fn collect_vector_paths(
    group: &resvg::usvg::Group,
    parent_alpha: f32,
    paths: &mut Vec<VectorPath>,
) {
    use resvg::usvg::Node;

    let alpha = parent_alpha * group.opacity().get();
    for node in group.children() {
        match node {
            Node::Group(child) => collect_vector_paths(child, alpha, paths),
            Node::Path(path) => {
                if let Some(vector) = vector_path(path, alpha) {
                    paths.push(vector);
                }
            }
            Node::Image(_) | Node::Text(_) => {}
        }
    }
}

pub(super) fn vector_path(path: &resvg::usvg::Path, group_alpha: f32) -> Option<VectorPath> {
    use resvg::usvg::FillRule;

    if !path.is_visible() {
        return None;
    }
    let transform = path.abs_transform();
    let mut segments = Vec::new();
    let mut current = [0.0f32; 2];
    let mut start = [0.0f32; 2];
    let map = |x: f32, y: f32| -> [f32; 2] {
        [
            transform.sx * x + transform.kx * y + transform.tx,
            transform.ky * x + transform.sy * y + transform.ty,
        ]
    };
    for segment in path.data().segments() {
        use resvg::tiny_skia::PathSegment;
        match segment {
            PathSegment::MoveTo(point) => {
                current = map(point.x, point.y);
                start = current;
                segments.push(VectorSegment::Move(current));
            }
            PathSegment::LineTo(point) => {
                current = map(point.x, point.y);
                segments.push(VectorSegment::Line(current));
            }
            PathSegment::QuadTo(control, end) => {
                // Elevate the quadratic curve to a cubic one.
                let control = map(control.x, control.y);
                let end = map(end.x, end.y);
                let first = [
                    current[0] + 2.0 / 3.0 * (control[0] - current[0]),
                    current[1] + 2.0 / 3.0 * (control[1] - current[1]),
                ];
                let second = [
                    end[0] + 2.0 / 3.0 * (control[0] - end[0]),
                    end[1] + 2.0 / 3.0 * (control[1] - end[1]),
                ];
                segments.push(VectorSegment::Cubic(first, second, end));
                current = end;
            }
            PathSegment::CubicTo(first, second, end) => {
                let first = map(first.x, first.y);
                let second = map(second.x, second.y);
                let end = map(end.x, end.y);
                segments.push(VectorSegment::Cubic(first, second, end));
                current = end;
            }
            PathSegment::Close => {
                segments.push(VectorSegment::Close);
                current = start;
            }
        }
    }
    if segments.is_empty() {
        return None;
    }

    let scale = (transform.sx * transform.sy - transform.kx * transform.ky)
        .abs()
        .sqrt();
    let fill = path
        .fill()
        .and_then(|fill| vector_paint(fill.paint(), fill.opacity().get() * group_alpha));
    let even_odd = path
        .fill()
        .is_some_and(|fill| fill.rule() == FillRule::EvenOdd);
    let stroke = path.stroke().and_then(|stroke| {
        vector_paint(stroke.paint(), stroke.opacity().get() * group_alpha)
            .map(|paint| (paint, stroke.width().get() * scale))
    });
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    Some(VectorPath {
        segments,
        fill,
        even_odd,
        stroke,
    })
}

pub(super) fn vector_paint(paint: &resvg::usvg::Paint, alpha: f32) -> Option<VectorPaint> {
    use resvg::usvg::Paint;

    let color = match paint {
        Paint::Color(color) => *color,
        Paint::LinearGradient(gradient) => gradient.stops().first()?.color(),
        Paint::RadialGradient(gradient) => gradient.stops().first()?.color(),
        Paint::Pattern(_) => return None,
    };
    Some(VectorPaint {
        color: [
            color.red as f32 / 255.0,
            color.green as f32 / 255.0,
            color.blue as f32 / 255.0,
        ],
        alpha: alpha.clamp(0.0, 1.0),
    })
}
