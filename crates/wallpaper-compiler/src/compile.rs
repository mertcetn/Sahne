use super::*;
use css::{
    AlignItems, Declaration, FlexDirection, JustifyContent, Length, LinearGradient, Property, Rule,
    Selector,
};
use std::collections::BTreeMap;
use wallpaper_format::Package;
use wallpaper_media::{RgbaImage, decode_png, validate_assets};
use wallpaper_scene::hierarchy::{
    self, Hierarchy, Layer, LayerContent, Transform, ValidatedHierarchy,
};
use wallpaper_scene::{Color, Content, Node, Rect, SCENE_VERSION, Scene, ValidatedScene};

#[derive(Clone, Copy)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub background: Color,
}

/// Validated box decoration metadata (rounding, border, linear gradient) per node/group ID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxDecoration {
    pub border_radius: f32,
    pub border_width: f32,
    pub border_color: Color,
    pub gradient: Option<LinearGradient>,
}

/// Static output plus retained-source references. These IDs are NOT live host authority.
#[derive(Debug)]
pub struct Compiled {
    scene: ValidatedScene,
    symbols: BTreeMap<String, Vec<u32>>,
    script: Option<RelativePath>,
    images: BTreeMap<u32, RgbaImage>,
    decorations: BTreeMap<u32, BoxDecoration>,
}
impl Compiled {
    pub fn scene(&self) -> &ValidatedScene {
        &self.scene
    }
    pub fn into_scene(self) -> ValidatedScene {
        self.scene
    }
    pub fn symbols(&self) -> &BTreeMap<String, Vec<u32>> {
        &self.symbols
    }
    /// Candidate flat-scene mutation targets. The session owner grants authority.
    pub fn script_targets(&self) -> BTreeMap<String, u32> {
        let nodes: BTreeMap<_, _> = self
            .scene
            .scene()
            .nodes
            .iter()
            .map(|node| (node.id, &node.content))
            .collect();
        self.symbols
            .iter()
            .filter_map(|(name, ids)| {
                let mut text = ids
                    .iter()
                    .filter(|id| matches!(nodes.get(*id), Some(Content::Text { .. })));
                let target = match (text.next(), text.next(), ids.as_slice()) {
                    (Some(id), None, _) => id,
                    (None, None, [id])
                        if matches!(nodes.get(id), Some(Content::Rectangle { .. })) =>
                    {
                        id
                    }
                    _ => return None,
                };
                Some((name.clone(), *target))
            })
            .collect()
    }
    pub fn images(&self) -> &BTreeMap<u32, RgbaImage> {
        &self.images
    }
    /// Deferred source association only; no script is interpreted by this compiler.
    pub fn script(&self) -> Option<&RelativePath> {
        self.script.as_ref()
    }
    pub fn decorations(&self) -> &BTreeMap<u32, BoxDecoration> {
        &self.decorations
    }
}

/// Explicit opt-in v2 output. Author IDs refer to groups, never generated draw IDs.
#[derive(Debug)]
pub struct CompiledGroups {
    scene: ValidatedHierarchy,
    symbols: BTreeMap<String, u32>,
    script: Option<RelativePath>,
    images: BTreeMap<u32, RgbaImage>,
    decorations: BTreeMap<u32, BoxDecoration>,
}
impl CompiledGroups {
    pub fn scene(&self) -> &ValidatedHierarchy {
        &self.scene
    }
    pub fn symbols(&self) -> &BTreeMap<String, u32> {
        &self.symbols
    }
    pub fn script(&self) -> Option<&RelativePath> {
        self.script.as_ref()
    }
    pub fn images(&self) -> &BTreeMap<u32, RgbaImage> {
        &self.images
    }
    pub fn decorations(&self) -> &BTreeMap<u32, BoxDecoration> {
        &self.decorations
    }
}
enum Compilation {
    Flat(Compiled),
    Groups(CompiledGroups),
}

#[derive(Clone, Copy)]
struct Style {
    x: Length,
    y: Length,
    width: Option<Length>,
    height: Option<Length>,
    resolved_x: f32,
    resolved_y: f32,
    resolved_width: f32,
    resolved_height: f32,
    foreground: Color,
    background: Color,
    font_size: f32,
    rank: [u8; 21],
    transform: Option<Transform>,
    origin_top_left: bool,
    opacity: f32,
    clip: bool,
    display_flex: bool,
    flex_direction: FlexDirection,
    justify_content: JustifyContent,
    align_items: AlignItems,
    gap: f32,
    border_width: f32,
    border_color: Color,
    border_radius: f32,
    gradient: Option<LinearGradient>,
}
impl Style {
    fn new(parent: Option<Self>) -> Self {
        Self {
            x: Length::Px(0.0),
            y: Length::Px(0.0),
            width: None,
            height: None,
            resolved_x: 0.0,
            resolved_y: 0.0,
            resolved_width: 0.0,
            resolved_height: 0.0,
            foreground: parent.map_or(Color([255; 4]), |style| style.foreground),
            background: Color([0; 4]),
            font_size: parent.map_or(16.0, |style| style.font_size),
            rank: [0; 21],
            transform: None,
            origin_top_left: false,
            opacity: 1.0,
            clip: false,
            display_flex: false,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::FlexStart,
            gap: 0.0,
            border_width: 0.0,
            border_color: Color([0; 4]),
            border_radius: 0.0,
            gradient: None,
        }
    }
    fn apply(&mut self, declaration: &Declaration, specificity: u8) {
        let index = match declaration.property {
            Property::Left(_) => 0,
            Property::Top(_) => 1,
            Property::Width(_) => 2,
            Property::Height(_) => 3,
            Property::Color(_) => 4,
            Property::BackgroundColor(_) => 5,
            Property::FontSize(_) => 6,
            Property::PositionAbsolute => 7,
            Property::Opacity(_) => 8,
            Property::Transform(_) => 9,
            Property::TransformOriginTopLeft => 10,
            Property::OverflowClip(_) => 11,
            Property::DisplayFlex => 12,
            Property::FlexDirection(_) => 13,
            Property::JustifyContent(_) => 14,
            Property::AlignItems(_) => 15,
            Property::Gap(_) => 16,
            Property::BorderWidth(_) => 17,
            Property::BorderColor(_) => 18,
            Property::BorderRadius(_) => 19,
            Property::BackgroundGradient(_) => 20,
        };
        if specificity < self.rank[index] {
            return;
        }
        self.rank[index] = specificity;
        match declaration.property {
            Property::Left(value) => self.x = value,
            Property::Top(value) => self.y = value,
            Property::Width(value) => self.width = Some(value),
            Property::Height(value) => self.height = Some(value),
            Property::Color(value) => self.foreground = value,
            Property::BackgroundColor(value) => self.background = value,
            Property::FontSize(value) => self.font_size = value,
            Property::PositionAbsolute => {}
            Property::Opacity(value) => self.opacity = value,
            Property::Transform(value) => self.transform = value,
            Property::TransformOriginTopLeft => self.origin_top_left = true,
            Property::OverflowClip(value) => self.clip = value,
            Property::DisplayFlex => self.display_flex = true,
            Property::FlexDirection(value) => self.flex_direction = value,
            Property::JustifyContent(value) => self.justify_content = value,
            Property::AlignItems(value) => self.align_items = value,
            Property::Gap(value) => self.gap = value,
            Property::BorderWidth(value) => self.border_width = value,
            Property::BorderColor(value) => self.border_color = value,
            Property::BorderRadius(value) => self.border_radius = value,
            Property::BackgroundGradient(value) => self.gradient = Some(value),
        }
    }
}

pub fn compile(package: &Package, viewport: Viewport) -> Result<Compiled> {
    match compile_internal(package, viewport, false)? {
        Compilation::Flat(value) => Ok(value),
        _ => unreachable!(),
    }
}
/// Explicit v2 compilation; the default flat compilation path remains separate.
pub fn compile_groups(package: &Package, viewport: Viewport) -> Result<CompiledGroups> {
    match compile_internal(package, viewport, true)? {
        Compilation::Groups(value) => Ok(value),
        _ => unreachable!(),
    }
}
/// Explicit typed author-ID binding; CSS animation syntax remains unsupported.
pub fn compile_animated(
    package: &Package,
    viewport: Viewport,
    spec: animation::Spec,
) -> animation::Result<animation::CompiledAnimation> {
    let compiled = compile_groups(package, viewport).map_err(animation::Error::Source)?;
    animation::bind(
        compiled.scene,
        compiled.symbols,
        compiled.script,
        compiled.images,
        spec,
    )
}
fn compile_internal(package: &Package, viewport: Viewport, groups: bool) -> Result<Compilation> {
    let entry = package.manifest().entry();
    let text = package.require_text(entry, ".html", "entry").map_err(|_| {
        Source {
            path: entry,
            text: "",
        }
        .error(ErrorCode::MissingResource, Span { start: 0, end: 0 })
    })?;
    let source = Source { path: entry, text };
    let mut scene = Scene {
        version: SCENE_VERSION,
        width: viewport.width,
        height: viewport.height,
        background: viewport.background,
        resources: vec![],
        nodes: vec![],
    };
    scene.clone().validate().map_err(|error| {
        source.error(
            ErrorCode::SceneValidation(error.code),
            Span { start: 0, end: 0 },
        )
    })?;
    let document = html::parse(source)?;
    let mut rules: Vec<Rule> = vec![];
    let mut total_css_bytes = 0usize;
    let mut declarations = 0usize;
    for reference in &document.stylesheets {
        let file = package
            .file(&reference.path)
            .ok_or_else(|| source.error(ErrorCode::MissingResource, reference.span))?;
        let text = file
            .utf8()
            .map_err(|_| source.error(ErrorCode::InvalidReference, reference.span))?;
        total_css_bytes += text.len();
        if total_css_bytes > MAX_SOURCE_BYTES {
            return Err(source.error(ErrorCode::BudgetExceeded, reference.span));
        }
        let css_source = Source {
            path: &reference.path,
            text,
        };
        let sheet = if groups {
            css::parse_groups(css_source)
        } else {
            css::parse(css_source)
        }?;
        declarations += sheet.declaration_count;
        if rules.len() + sheet.rules.len() > MAX_RULES || declarations > MAX_DECLARATIONS {
            return Err(source.error(ErrorCode::BudgetExceeded, reference.span));
        }
        rules.extend(sheet.rules);
    }
    let mut styles: Vec<Style> = Vec::with_capacity(document.elements.len());
    for element in &document.elements {
        let parent = element.parent.map(|parent| styles[parent]);
        let mut style = Style::new(parent);
        let tag = match element.kind {
            html::Kind::Div => "div",
            html::Kind::Span => "span",
            html::Kind::Image => "img",
        };
        for rule in &rules {
            let matched = match &rule.selector {
                Selector::Id(id) => element.id.as_ref() == Some(id),
                Selector::Class(class) => element.classes.contains(class),
                Selector::Tag(rule_tag) => rule_tag == tag,
                Selector::TagClass {
                    tag: rule_tag,
                    class,
                } => rule_tag == tag && element.classes.contains(class),
            };
            if matched {
                for declaration in &rule.declarations {
                    style.apply(declaration, rule.selector.specificity());
                }
            }
        }
        if let Some((_, span)) = &element.inline_style {
            let inline = if groups {
                css::declarations_groups(source, *span)
            } else {
                css::declarations(source, *span)
            }?;
            declarations += inline.len();
            if declarations > MAX_DECLARATIONS {
                return Err(source.error(ErrorCode::BudgetExceeded, *span));
            }
            for declaration in &inline {
                style.apply(declaration, 255);
            }
        }
        if groups && style.transform.is_some() && !style.origin_top_left {
            return Err(source.error(ErrorCode::MissingTransformOrigin, element.span));
        }
        let ref_width = parent.map_or(viewport.width as f32, |p| p.resolved_width);
        let ref_height = parent.map_or(viewport.height as f32, |p| p.resolved_height);
        let stretch_width = parent.is_some_and(|p| {
            p.display_flex
                && p.flex_direction == FlexDirection::Column
                && p.align_items == AlignItems::Stretch
        });
        let stretch_height = parent.is_some_and(|p| {
            p.display_flex
                && p.flex_direction == FlexDirection::Row
                && p.align_items == AlignItems::Stretch
        });
        style.resolved_width = match style.width {
            Some(width) => width.resolve(ref_width),
            None if stretch_width => ref_width,
            None => return Err(source.error(ErrorCode::MissingDimensions, element.span)),
        };
        style.resolved_height = match style.height {
            Some(height) => height.resolve(ref_height),
            None if stretch_height => ref_height,
            None => return Err(source.error(ErrorCode::MissingDimensions, element.span)),
        };
        style.resolved_x = style.x.resolve(ref_width);
        style.resolved_y = style.y.resolve(ref_height);
        if !groups {
            style.resolved_x += parent.map_or(0.0, |p| p.resolved_x);
            style.resolved_y += parent.map_or(0.0, |p| p.resolved_y);
        }
        styles.push(style);
    }

    apply_flex_layout(&document.elements, &mut styles, groups);

    let mut origins = vec![];
    let mut symbols = BTreeMap::new();
    let mut images = BTreeMap::new();
    let mut image_paths = BTreeMap::new();
    let mut remaining_image_bytes = wallpaper_scene::MAX_DECODED_IMAGE_BYTES;
    let mut layers = vec![];
    let mut group_ids = vec![];
    let mut group_symbols = BTreeMap::new();
    let mut decorations = BTreeMap::new();
    for (index, element) in document.elements.iter().enumerate() {
        let style = styles[index];
        let width = style.resolved_width;
        let height = style.resolved_height;
        let bounds = Rect {
            x: style.resolved_x,
            y: style.resolved_y,
            width,
            height,
        };
        let first = scene.nodes.len();
        let group_id = if groups {
            if style.transform.is_some() && !style.origin_top_left {
                return Err(source.error(ErrorCode::MissingTransformOrigin, element.span));
            }
            if layers.len() >= wallpaper_scene::MAX_NODES {
                return Err(source.error(ErrorCode::BudgetExceeded, element.span));
            }
            let id = layers.len() as u32 + 1;
            layers.push(Layer {
                id,
                parent: element.parent.map_or(0, |i| group_ids[i]),
                bounds,
                content: LayerContent::Group {
                    transform: style.transform.unwrap_or_default(),
                    opacity: style.opacity,
                    clip: style.clip,
                },
            });
            origins.push(index);
            group_ids.push(id);
            id
        } else {
            0
        };
        let mut emit_rect = |rect_bounds: Rect, content| -> Result<u32> {
            if (if groups {
                layers.len()
            } else {
                scene.nodes.len()
            }) >= wallpaper_scene::MAX_NODES
            {
                return Err(source.error(ErrorCode::BudgetExceeded, element.span));
            }
            let emitted_id = if groups {
                let id = layers.len() as u32 + 1;
                layers.push(Layer {
                    id,
                    parent: group_id,
                    bounds: Rect {
                        x: rect_bounds.x - bounds.x,
                        y: rect_bounds.y - bounds.y,
                        width: rect_bounds.width,
                        height: rect_bounds.height,
                    },
                    content: LayerContent::Draw(content),
                });
                id
            } else {
                let id = scene.nodes.len() as u32 + 1;
                scene.nodes.push(Node {
                    id,
                    bounds: rect_bounds,
                    content,
                });
                id
            };
            origins.push(index);
            Ok(emitted_id)
        };
        let mut emit = |content| -> Result<()> {
            emit_rect(bounds, content)?;
            Ok(())
        };
        let has_border = style.border_width > 0.0 && style.border_color.0[3] != 0;
        let has_decoration = style.border_radius > 0.0 || has_border || style.gradient.is_some();
        match element.kind {
            html::Kind::Div => {
                if has_border {
                    let border_id = emit_rect(
                        bounds,
                        Content::Rectangle {
                            color: style.border_color,
                        },
                    )?;
                    let inset = style.border_width;
                    let inner_w = (width - inset * 2.0).max(0.0);
                    let inner_h = (height - inset * 2.0).max(0.0);
                    if style.background.0[3] != 0 && inner_w > 0.0 && inner_h > 0.0 {
                        emit_rect(
                            Rect {
                                x: bounds.x + inset,
                                y: bounds.y + inset,
                                width: inner_w,
                                height: inner_h,
                            },
                            Content::Rectangle {
                                color: style.background,
                            },
                        )?;
                    }
                    if has_decoration {
                        decorations.insert(
                            if groups { group_id } else { border_id },
                            BoxDecoration {
                                border_radius: style.border_radius,
                                border_width: style.border_width,
                                border_color: style.border_color,
                                gradient: style.gradient,
                            },
                        );
                    }
                } else {
                    let node_id = emit_rect(
                        bounds,
                        Content::Rectangle {
                            color: style.background,
                        },
                    )?;
                    if has_decoration {
                        decorations.insert(
                            if groups { group_id } else { node_id },
                            BoxDecoration {
                                border_radius: style.border_radius,
                                border_width: style.border_width,
                                border_color: style.border_color,
                                gradient: style.gradient,
                            },
                        );
                    }
                }
            }
            html::Kind::Span => {
                if style.background.0[3] != 0 {
                    emit(Content::Rectangle {
                        color: style.background,
                    })?;
                }
                emit(Content::Text {
                    text: element.text.clone(),
                    font_size: style.font_size,
                    color: style.foreground,
                })?;
            }
            html::Kind::Image => {
                let path = element
                    .image
                    .as_ref()
                    .ok_or_else(|| source.error(ErrorCode::InvalidReference, element.span))?;
                let file = package
                    .file(path)
                    .ok_or_else(|| source.error(ErrorCode::MissingResource, element.span))?;
                if !path.as_str().ends_with(".png") {
                    return Err(source.error(ErrorCode::InvalidReference, element.span));
                }
                let resource = if let Some(&id) = image_paths.get(path.as_str()) {
                    id
                } else {
                    if images.len() >= wallpaper_scene::MAX_RESOURCES {
                        return Err(source.error(ErrorCode::BudgetExceeded, element.span));
                    }
                    let image = decode_png(file.bytes(), remaining_image_bytes)
                        .map_err(|error| source.error(ErrorCode::Image(error), element.span))?;
                    remaining_image_bytes -= image.pixels().len() as u64;
                    let id = images.len() as u32 + 1;
                    scene.resources.push(wallpaper_scene::ImageResource {
                        id,
                        width: image.width(),
                        height: image.height(),
                    });
                    images.insert(id, image);
                    image_paths.insert(path.as_str().to_owned(), id);
                    id
                };
                if style.background.0[3] != 0 {
                    emit(Content::Rectangle {
                        color: style.background,
                    })?;
                }
                emit(Content::Image { resource })?;
            }
        }
        if let Some(id) = &element.id {
            if groups {
                group_symbols.insert(id.clone(), group_id);
            } else {
                symbols.insert(
                    id.clone(),
                    scene.nodes[first..].iter().map(|node| node.id).collect(),
                );
            }
        }
    }
    let scene_error = |error: wallpaper_scene::SceneError| {
        let span = match error.context {
            wallpaper_scene::Context::Node(index) => origins
                .get(index)
                .map(|&index| document.elements[index].span),
            _ => None,
        }
        .unwrap_or(Span { start: 0, end: 0 });
        source.error(ErrorCode::SceneValidation(error.code), span)
    };
    if groups {
        let scene = Hierarchy {
            version: hierarchy::VERSION,
            width: scene.width,
            height: scene.height,
            background: scene.background,
            resources: scene.resources,
            layers,
        }
        .validate()
        .map_err(scene_error)?;
        wallpaper_media::validate_hierarchy_assets(&scene, &images)
            .map_err(|error| source.error(ErrorCode::Image(error), Span { start: 0, end: 0 }))?;
        return Ok(Compilation::Groups(CompiledGroups {
            scene,
            images,
            symbols: group_symbols,
            script: package.manifest().script().cloned(),
            decorations,
        }));
    }
    let scene = scene.validate().map_err(scene_error)?;
    validate_assets(&scene, &images)
        .map_err(|error| source.error(ErrorCode::Image(error), Span { start: 0, end: 0 }))?;
    Ok(Compilation::Flat(Compiled {
        scene,
        images,
        symbols,
        script: package.manifest().script().cloned(),
        decorations,
    }))
}

fn apply_flex_layout(elements: &[html::Element], styles: &mut [Style], groups: bool) {
    for parent_idx in 0..elements.len() {
        let parent_style = styles[parent_idx];
        if !parent_style.display_flex {
            continue;
        }
        let child_indices: Vec<usize> = elements
            .iter()
            .enumerate()
            .filter_map(|(idx, el)| (el.parent == Some(parent_idx)).then_some(idx))
            .collect();
        if child_indices.is_empty() {
            continue;
        }
        let is_row = parent_style.flex_direction == FlexDirection::Row;
        let parent_main = if is_row {
            parent_style.resolved_width
        } else {
            parent_style.resolved_height
        };
        let parent_cross = if is_row {
            parent_style.resolved_height
        } else {
            parent_style.resolved_width
        };
        let gap = parent_style.gap;
        let total_gaps = gap * (child_indices.len().saturating_sub(1) as f32);
        let total_main: f32 = child_indices
            .iter()
            .map(|&idx| {
                if is_row {
                    styles[idx].resolved_width
                } else {
                    styles[idx].resolved_height
                }
            })
            .sum::<f32>()
            + total_gaps;
        let free_space = (parent_main - total_main).max(0.0);

        let (mut cursor, extra_gap) = match parent_style.justify_content {
            JustifyContent::FlexStart => (0.0, gap),
            JustifyContent::Center => (free_space / 2.0, gap),
            JustifyContent::FlexEnd => (free_space, gap),
            JustifyContent::SpaceBetween => {
                if child_indices.len() > 1 {
                    (0.0, gap + free_space / ((child_indices.len() - 1) as f32))
                } else {
                    (0.0, gap)
                }
            }
        };

        let origin_x = if groups { 0.0 } else { parent_style.resolved_x };
        let origin_y = if groups { 0.0 } else { parent_style.resolved_y };

        for &child_idx in &child_indices {
            let child = styles[child_idx];
            let child_main = if is_row {
                child.resolved_width
            } else {
                child.resolved_height
            };
            let child_cross = if is_row {
                child.resolved_height
            } else {
                child.resolved_width
            };
            let cross_pos = match parent_style.align_items {
                AlignItems::FlexStart | AlignItems::Stretch => 0.0,
                AlignItems::Center => ((parent_cross - child_cross) / 2.0).max(0.0),
                AlignItems::FlexEnd => (parent_cross - child_cross).max(0.0),
            };
            let new_x = origin_x + if is_row { cursor } else { cross_pos };
            let new_y = origin_y + if is_row { cross_pos } else { cursor };
            let dx = new_x - styles[child_idx].resolved_x;
            let dy = new_y - styles[child_idx].resolved_y;
            styles[child_idx].resolved_x = new_x;
            styles[child_idx].resolved_y = new_y;
            if !groups && (dx != 0.0 || dy != 0.0) {
                shift_descendants(elements, styles, child_idx, dx, dy);
            }
            cursor += child_main + extra_gap;
        }
    }
}

fn shift_descendants(
    elements: &[html::Element],
    styles: &mut [Style],
    ancestor: usize,
    dx: f32,
    dy: f32,
) {
    for (idx, el) in elements.iter().enumerate() {
        let mut cur = el.parent;
        while let Some(p) = cur {
            if p == ancestor {
                styles[idx].resolved_x += dx;
                styles[idx].resolved_y += dy;
                break;
            }
            cur = elements[p].parent;
        }
    }
}
