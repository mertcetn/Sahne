use super::*;
use wallpaper_scene::Color;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selector {
    Id(String),
    TagClass { tag: String, class: String },
    Class(String),
    Tag(String),
}
impl Selector {
    pub fn specificity(&self) -> u8 {
        match self {
            Self::Id(_) => 100,
            Self::TagClass { .. } => 11,
            Self::Class(_) => 10,
            Self::Tag(_) => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Percent(f32),
}
impl Length {
    pub fn resolve(self, reference: f32) -> f32 {
        match self {
            Self::Px(px) => px,
            Self::Percent(percent) => reference * (percent / 100.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JustifyContent {
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignItems {
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearGradient {
    pub angle_deg: f32,
    pub start: Color,
    pub end: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Property {
    Left(Length),
    Top(Length),
    Width(Length),
    Height(Length),
    FontSize(f32),
    Color(Color),
    BackgroundColor(Color),
    PositionAbsolute,
    Opacity(f32),
    Transform(Option<wallpaper_scene::hierarchy::Transform>),
    TransformOriginTopLeft,
    OverflowClip(bool),
    DisplayFlex,
    FlexDirection(FlexDirection),
    JustifyContent(JustifyContent),
    AlignItems(AlignItems),
    Gap(f32),
    BorderWidth(f32),
    BorderColor(Color),
    BorderRadius(f32),
    BackgroundGradient(LinearGradient),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    pub property: Property,
    pub span: Span,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub selector: Selector,
    pub declarations: Vec<Declaration>,
    pub span: Span,
}
#[derive(Debug)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
    pub declaration_count: usize,
}

pub fn parse(source: Source<'_>) -> Result<Stylesheet> {
    parse_mode(source, false)
}
pub fn parse_groups(source: Source<'_>) -> Result<Stylesheet> {
    parse_mode(source, true)
}
fn parse_mode(source: Source<'_>, groups: bool) -> Result<Stylesheet> {
    let masked = mask_comments(source, source.text, 0)?;
    let mut position = 0;
    let mut stylesheet = Stylesheet {
        rules: vec![],
        declaration_count: 0,
    };
    while position < masked.len() {
        while masked
            .as_bytes()
            .get(position)
            .is_some_and(|&byte| ascii_space(byte))
        {
            position += 1;
        }
        if position == masked.len() {
            break;
        }
        let start = position;
        let open = masked[position..]
            .find('{')
            .map(|index| index + position)
            .ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start,
                        end: masked.len(),
                    },
                )
            })?;
        let value = masked[start..open].trim_ascii();
        if value.starts_with("@keyframes") {
            let block_end = find_matching_brace(&masked, open).ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: open,
                        end: masked.len(),
                    },
                )
            })?;
            position = block_end + 1;
            continue;
        }
        let selectors = parse_selector_list(value).ok_or_else(|| {
            source.error(ErrorCode::UnsupportedSelector, Span { start, end: open })
        })?;
        let close = masked[open + 1..]
            .find('}')
            .map(|index| index + open + 1)
            .ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: open,
                        end: masked.len(),
                    },
                )
            })?;
        if stylesheet.rules.len() + selectors.len() > MAX_RULES {
            return Err(source.error(
                ErrorCode::BudgetExceeded,
                Span {
                    start,
                    end: close + 1,
                },
            ));
        }
        let declarations = parse_masked(source, &masked[open + 1..close], open + 1, groups)?;
        stylesheet.declaration_count += declarations.len() * selectors.len();
        if stylesheet.declaration_count > MAX_DECLARATIONS {
            return Err(source.error(
                ErrorCode::BudgetExceeded,
                Span {
                    start,
                    end: close + 1,
                },
            ));
        }
        for selector in selectors {
            stylesheet.rules.push(Rule {
                selector,
                declarations: declarations.clone(),
                span: Span {
                    start,
                    end: close + 1,
                },
            });
        }
        position = close + 1;
    }
    Ok(stylesheet)
}

/// Inline declarations preserve offsets into their enclosing HTML source.
pub fn declarations(source: Source<'_>, span: Span) -> Result<Vec<Declaration>> {
    declarations_mode(source, span, false)
}
pub fn declarations_groups(source: Source<'_>, span: Span) -> Result<Vec<Declaration>> {
    declarations_mode(source, span, true)
}
fn declarations_mode(source: Source<'_>, span: Span, groups: bool) -> Result<Vec<Declaration>> {
    let value = source
        .text
        .get(span.start..span.end)
        .ok_or_else(|| source.error(ErrorCode::Syntax, span))?;
    let masked = mask_comments(source, value, span.start)?;
    parse_masked(source, &masked, span.start, groups)
}
fn mask_comments(source: Source<'_>, input: &str, base: usize) -> Result<String> {
    if input.len() > MAX_SOURCE_BYTES {
        return Err(source.error(
            ErrorCode::BudgetExceeded,
            Span {
                start: base,
                end: base,
            },
        ));
    }
    let mut bytes = input.as_bytes().to_vec();
    let mut position = 0;
    while position < bytes.len() {
        if bytes[position..].starts_with(b"/*") {
            let end = input[position + 2..]
                .find("*/")
                .map(|index| position + index + 4)
                .ok_or_else(|| {
                    source.error(
                        ErrorCode::Syntax,
                        Span {
                            start: base + position,
                            end: base + input.len(),
                        },
                    )
                })?;
            for byte in &mut bytes[position..end] {
                if *byte != b'\n' && *byte != b'\r' {
                    *byte = b' ';
                }
            }
            position = end;
        } else {
            // Strings/escapes are outside this grammar; never mistake their content for comments.
            if matches!(bytes[position], b'\'' | b'"' | b'\\') {
                return Err(source.error(
                    ErrorCode::UnsupportedValue,
                    Span {
                        start: base + position,
                        end: base + position + 1,
                    },
                ));
            }
            position += 1;
        }
    }
    // Original UTF-8 remains intact outside whole comment ranges; inside is ASCII.
    Ok(String::from_utf8(bytes).unwrap())
}
fn parse_masked(
    source: Source<'_>,
    input: &str,
    base: usize,
    groups: bool,
) -> Result<Vec<Declaration>> {
    let mut declarations = vec![];
    let mut offset = 0;
    for part in input.split(';') {
        let leading = part.len() - part.trim_ascii_start().len();
        let value = part.trim_ascii();
        let span = Span {
            start: base + offset + leading,
            end: base + offset + part.len(),
        };
        offset += part.len() + 1;
        if value.is_empty() {
            continue;
        }
        if declarations.len() >= 32 {
            return Err(source.error(ErrorCode::BudgetExceeded, span));
        }
        let (name, value) = value
            .split_once(':')
            .ok_or_else(|| source.error(ErrorCode::Syntax, span))?;
        let name = name.trim_ascii();
        let value = value.trim_ascii();
        let fail = |code| source.error(code, span);
        if value.contains('!') || value.contains('{') || value.contains('}') {
            return Err(fail(ErrorCode::UnsupportedValue));
        }
        let property = match name {
            "left" => Property::Left(
                length(value, -32768.0, 32768.0, -1000.0, 1000.0)
                    .ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "top" => Property::Top(
                length(value, -32768.0, 32768.0, -1000.0, 1000.0)
                    .ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "width" => Property::Width(
                length(value, 0.0, 32768.0, 0.0, 1000.0)
                    .ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "height" => Property::Height(
                length(value, 0.0, 32768.0, 0.0, 1000.0)
                    .ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "font-size" => Property::FontSize(
                pixels(value, 1.0, 512.0).ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "color" => Property::Color(color(value).ok_or_else(|| fail(ErrorCode::InvalidColor))?),
            "background-color" => Property::BackgroundColor(
                color(value).ok_or_else(|| fail(ErrorCode::InvalidColor))?,
            ),
            "background-image" => Property::BackgroundGradient(
                linear_gradient(value).ok_or_else(|| fail(ErrorCode::UnsupportedValue))?,
            ),
            "display" if value == "flex" => Property::DisplayFlex,
            "display" => return Err(fail(ErrorCode::UnsupportedValue)),
            "flex-direction" => Property::FlexDirection(match value {
                "row" => FlexDirection::Row,
                "column" => FlexDirection::Column,
                _ => return Err(fail(ErrorCode::UnsupportedValue)),
            }),
            "justify-content" => Property::JustifyContent(match value {
                "flex-start" => JustifyContent::FlexStart,
                "center" => JustifyContent::Center,
                "flex-end" => JustifyContent::FlexEnd,
                "space-between" => JustifyContent::SpaceBetween,
                _ => return Err(fail(ErrorCode::UnsupportedValue)),
            }),
            "align-items" => Property::AlignItems(match value {
                "flex-start" => AlignItems::FlexStart,
                "center" => AlignItems::Center,
                "flex-end" => AlignItems::FlexEnd,
                "stretch" => AlignItems::Stretch,
                _ => return Err(fail(ErrorCode::UnsupportedValue)),
            }),
            "gap" => Property::Gap(
                pixels(value, 0.0, 4096.0).ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "border-width" => Property::BorderWidth(
                pixels(value, 0.0, 64.0).ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "border-color" => {
                Property::BorderColor(color(value).ok_or_else(|| fail(ErrorCode::InvalidColor))?)
            }
            "border-radius" => Property::BorderRadius(
                pixels(value, 0.0, 256.0).ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "position" if value == "absolute" => Property::PositionAbsolute,
            "position" => return Err(fail(ErrorCode::UnsupportedValue)),
            "opacity" if groups => Property::Opacity(
                number(value, 0.0, 1.0).ok_or_else(|| fail(ErrorCode::InvalidNumber))?,
            ),
            "transform" if groups => Property::Transform(
                transform(value).ok_or_else(|| fail(ErrorCode::UnsupportedValue))?,
            ),
            "transform-origin" if groups => {
                let mut parts = value.split_ascii_whitespace();
                if parts.next().and_then(|v| pixels(v, 0.0, 0.0)).is_none()
                    || parts.next().and_then(|v| pixels(v, 0.0, 0.0)).is_none()
                    || parts.next().is_some()
                {
                    return Err(fail(ErrorCode::UnsupportedValue));
                }
                Property::TransformOriginTopLeft
            }
            "overflow" if groups => Property::OverflowClip(match value {
                "visible" => false,
                "clip" => true,
                _ => return Err(fail(ErrorCode::UnsupportedValue)),
            }),
            _ => return Err(fail(ErrorCode::UnsupportedProperty)),
        };
        declarations.push(Declaration { property, span });
    }
    Ok(declarations)
}
fn pixels(value: &str, minimum: f32, maximum: f32) -> Option<f32> {
    let value = if value == "0" {
        value
    } else {
        value.strip_suffix("px")?
    };
    number(value, minimum, maximum)
}
fn number(value: &str, minimum: f32, maximum: f32) -> Option<f32> {
    if value.len() > 32 {
        return None;
    }
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    if unsigned.is_empty()
        || unsigned.ends_with('.')
        || unsigned.bytes().filter(|&byte| byte == b'.').count() > 1
        || !unsigned
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        || !unsigned.bytes().any(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let number = value.parse::<f32>().ok()?;
    (number.is_finite() && (minimum..=maximum).contains(&number)).then_some(number)
}
fn transform(value: &str) -> Option<Option<wallpaper_scene::hierarchy::Transform>> {
    if value == "none" {
        return Some(None);
    }
    if value.len() > 160 {
        return None;
    }
    let mut rest = value;
    let mut output = wallpaper_scene::hierarchy::Transform::default();
    let mut translated = false;
    let mut scaled = false;
    for _ in 0..2 {
        if rest.is_empty() {
            break;
        }
        let (name, body) = rest.split_once('(')?;
        let (args, tail) = body.split_once(')')?;
        let mut parts = args.split(',').map(str::trim_ascii);
        let first = parts.next()?;
        let second = parts.next();
        if parts.next().is_some() {
            return None;
        }
        match name {
            "translate" if !translated && !scaled => {
                output.translate = [
                    pixels(first, -32768.0, 32768.0)?,
                    pixels(second?, -32768.0, 32768.0)?,
                ];
                translated = true;
            }
            "scale" if !scaled => {
                let x = number(first, 0.0, 16.0)?;
                output.scale = [x, second.map_or(Some(x), |s| number(s, 0.0, 16.0))?];
                scaled = true;
            }
            _ => return None,
        }
        // CSS functions must be whitespace-separated in this restricted grammar.
        if !tail.is_empty() && !tail.as_bytes()[0].is_ascii_whitespace() {
            return None;
        }
        rest = tail.trim_ascii_start();
    }
    if !rest.is_empty() || !(translated || scaled) {
        return None;
    }
    Some(Some(output))
}
fn color(value: &str) -> Option<Color> {
    if value == "transparent" {
        return Some(Color([0; 4]));
    }
    let hex = value.strip_prefix('#')?;
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut rgba = [255; 4];
    match hex.len() {
        3 | 4 => {
            for (index, byte) in hex.bytes().enumerate() {
                rgba[index] = (byte as char).to_digit(16)? as u8 * 17;
            }
        }
        6 | 8 => {
            for (index, slot) in rgba.iter_mut().enumerate().take(hex.len() / 2) {
                *slot = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()?;
            }
        }
        _ => return None,
    }
    Some(Color(rgba))
}

fn length(value: &str, min_px: f32, max_px: f32, min_pct: f32, max_pct: f32) -> Option<Length> {
    if let Some(pct) = value.strip_suffix('%') {
        return number(pct, min_pct, max_pct).map(Length::Percent);
    }
    pixels(value, min_px, max_px).map(Length::Px)
}

fn parse_selector(value: &str) -> Option<Selector> {
    if let Some(id) = value.strip_prefix('#').filter(|id| identifier(id)) {
        return Some(Selector::Id(id.into()));
    }
    if let Some(class) = value.strip_prefix('.').filter(|class| identifier(class)) {
        return Some(Selector::Class(class.into()));
    }
    if let Some((tag, class)) = value.split_once('.')
        && is_allowed_tag(tag)
        && identifier(class)
    {
        return Some(Selector::TagClass {
            tag: tag.into(),
            class: class.into(),
        });
    }
    if is_allowed_tag(value) {
        return Some(Selector::Tag(value.into()));
    }
    None
}

fn parse_selector_list(value: &str) -> Option<Vec<Selector>> {
    let mut selectors = Vec::new();
    for part in value.split(',') {
        let trimmed = part.trim_ascii();
        if trimmed.is_empty() {
            return None;
        }
        selectors.push(parse_selector(trimmed)?);
    }
    (!selectors.is_empty()).then_some(selectors)
}

fn is_allowed_tag(tag: &str) -> bool {
    matches!(tag, "div" | "span" | "p" | "img")
}

fn find_matching_brace(input: &str, open_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, byte) in input.as_bytes()[open_index..].iter().enumerate() {
        match *byte {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(open_index + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn linear_gradient(value: &str) -> Option<LinearGradient> {
    let body = value.strip_prefix("linear-gradient(")?.strip_suffix(')')?;
    let mut parts = body.split(',').map(str::trim_ascii);
    let angle_raw = parts.next()?.strip_suffix("deg")?;
    let angle_deg = number(angle_raw, -360.0, 360.0)?;
    let start = color(parts.next()?)?;
    let end = color(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some(LinearGradient {
        angle_deg,
        start,
        end,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeStop {
    pub offset_percent: f32,
    pub opacity: Option<f32>,
    pub transform: Option<wallpaper_scene::hierarchy::Transform>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeRule {
    pub name: String,
    pub stops: Vec<KeyframeStop>,
}

/// Parses `@keyframes <name> { from|0% { ... } to|100% { ... } }` blocks from CSS.
pub fn parse_keyframes(source: Source<'_>) -> Result<Vec<KeyframeRule>> {
    let masked = mask_comments(source, source.text, 0)?;
    let mut position = 0;
    let mut rules = Vec::new();
    while position < masked.len() {
        while masked
            .as_bytes()
            .get(position)
            .is_some_and(|&byte| ascii_space(byte))
        {
            position += 1;
        }
        if position == masked.len() {
            break;
        }
        let start = position;
        let open = masked[position..]
            .find('{')
            .map(|index| index + position)
            .ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start,
                        end: masked.len(),
                    },
                )
            })?;
        let header = masked[start..open].trim_ascii();
        if let Some(name) = header.strip_prefix("@keyframes") {
            let name = name.trim_ascii();
            if !identifier(name) {
                return Err(source.error(ErrorCode::Syntax, Span { start, end: open }));
            }
            let close = find_matching_brace(&masked, open).ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: open,
                        end: masked.len(),
                    },
                )
            })?;
            if rules.len() >= MAX_RULES {
                return Err(source.error(
                    ErrorCode::BudgetExceeded,
                    Span {
                        start,
                        end: close + 1,
                    },
                ));
            }
            let stops = parse_keyframe_stops(source, &masked[open + 1..close], open + 1)?;
            rules.push(KeyframeRule {
                name: name.to_owned(),
                stops,
            });
            position = close + 1;
        } else {
            let close = find_matching_brace(&masked, open).ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: open,
                        end: masked.len(),
                    },
                )
            })?;
            position = close + 1;
        }
    }
    Ok(rules)
}

fn parse_keyframe_stops(source: Source<'_>, body: &str, base: usize) -> Result<Vec<KeyframeStop>> {
    let mut stops = Vec::new();
    let mut position = 0;
    let mut last_percent: Option<f32> = None;
    while position < body.len() {
        while body
            .as_bytes()
            .get(position)
            .is_some_and(|&byte| ascii_space(byte))
        {
            position += 1;
        }
        if position == body.len() {
            break;
        }
        let start = position;
        let open = body[position..]
            .find('{')
            .map(|index| index + position)
            .ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: base + start,
                        end: base + body.len(),
                    },
                )
            })?;
        let close = body[open + 1..]
            .find('}')
            .map(|index| index + open + 1)
            .ok_or_else(|| {
                source.error(
                    ErrorCode::Syntax,
                    Span {
                        start: base + open,
                        end: base + body.len(),
                    },
                )
            })?;
        let label = body[start..open].trim_ascii();
        let offset_percent = match label {
            "from" => 0.0,
            "to" => 100.0,
            _ => label
                .strip_suffix('%')
                .and_then(|v| number(v, 0.0, 100.0))
                .ok_or_else(|| {
                    source.error(
                        ErrorCode::UnsupportedValue,
                        Span {
                            start: base + start,
                            end: base + open,
                        },
                    )
                })?,
        };
        if last_percent.is_some_and(|prev| offset_percent <= prev) {
            return Err(source.error(
                ErrorCode::UnsupportedValue,
                Span {
                    start: base + start,
                    end: base + open,
                },
            ));
        }
        last_percent = Some(offset_percent);
        if stops.len() >= wallpaper_scene::animation::MAX_KEYS {
            return Err(source.error(
                ErrorCode::BudgetExceeded,
                Span {
                    start: base + start,
                    end: base + close + 1,
                },
            ));
        }
        let decls = parse_masked(source, &body[open + 1..close], base + open + 1, true)?;
        let mut opacity = None;
        let mut transform_val = None;
        for decl in decls {
            match decl.property {
                Property::Opacity(v) => opacity = Some(v),
                Property::Transform(Some(t)) => transform_val = Some(t),
                _ => return Err(source.error(ErrorCode::UnsupportedProperty, decl.span)),
            }
        }
        stops.push(KeyframeStop {
            offset_percent,
            opacity,
            transform: transform_val,
        });
        position = close + 1;
    }
    if stops.len() < 2 {
        return Err(source.error(
            ErrorCode::Syntax,
            Span {
                start: base,
                end: base + body.len(),
            },
        ));
    }
    Ok(stops)
}
