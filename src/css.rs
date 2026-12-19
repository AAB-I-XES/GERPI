use crate::html::DomNode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

#[derive(Debug, Clone)]
pub struct Style {
    pub color: Color,
    pub background: Option<Color>,
    pub font_size: i32,
    pub margin_bottom: i32,
    pub display: DisplayMode,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub flex_direction: FlexDirection,
    pub gap: i32,
    pub grid_columns: usize,
    pub font_family: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    Block,
    Inline,
    Flex,
    Grid,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontSource {
    pub family: String,
    pub source: String,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: Color([30, 34, 40, 255]),
            background: None,
            font_size: 14,
            margin_bottom: 8,
            display: DisplayMode::Block,
            width: None,
            height: None,
            flex_direction: FlexDirection::Row,
            gap: 0,
            grid_columns: 1,
            font_family: None,
        }
    }
}

#[derive(Debug, Clone)]
struct Rule {
    selector: String,
    declarations: Vec<(String, String)>,
    order: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Stylesheet {
    rules: Vec<Rule>,
}

impl Stylesheet {
    pub fn from_html(html: &str) -> Self {
        let mut sheet = Self::default();
        let mut rest = html;
        while let Some(start) = rest.find("<style") {
            let Some(open_end) = rest[start..].find('>') else {
                break;
            };
            let content_start = start + open_end + 1;
            let Some(close_offset) = rest[content_start..].find("</style>") else {
                break;
            };
            sheet.append_css(&rest[content_start..content_start + close_offset]);
            rest = &rest[content_start + close_offset + 8..];
        }

        sheet
    }

    pub fn from_css(css: &str) -> Self {
        let mut sheet = Self::default();
        sheet.parse_rules(css);
        sheet
    }

    pub fn font_sources(document: &str) -> Vec<FontSource> {
        let lower = document.to_ascii_lowercase();
        let mut sources = Vec::new();
        let mut cursor = 0;
        while let Some(start_offset) = lower[cursor..].find("@font-face") {
            let start = cursor + start_offset;
            let Some(open_offset) = document[start..].find('{') else {
                break;
            };
            let declarations_start = start + open_offset + 1;
            let Some(close_offset) = document[declarations_start..].find('}') else {
                break;
            };
            let declarations = &document[declarations_start..declarations_start + close_offset];
            let mut family = None;
            let mut source = None;
            for declaration in declarations.split(';') {
                let Some((property, value)) = declaration.split_once(':') else {
                    continue;
                };
                match property.trim().to_ascii_lowercase().as_str() {
                    "font-family" => {
                        family = Some(
                            value
                                .trim()
                                .trim_matches(|character| character == '\'' || character == '"')
                                .to_string(),
                        );
                    }
                    "src" => source = Self::parse_font_url(value),
                    _ => {}
                }
            }
            if let (Some(family), Some(source)) = (family, source) {
                if !family.is_empty() && !source.is_empty() {
                    sources.push(FontSource { family, source });
                }
            }
            cursor = declarations_start + close_offset + 1;
        }
        sources
    }

    fn append_css(&mut self, css: &str) {
        let offset = self.rules.len();
        let mut parsed = Self::from_css(css);
        for rule in &mut parsed.rules {
            rule.order += offset;
        }
        self.rules.extend(parsed.rules);
    }

    fn parse_font_url(value: &str) -> Option<String> {
        let lower = value.to_ascii_lowercase();
        let start = lower.find("url(")? + 4;
        let end = value[start..].find(')')? + start;
        Some(
            value[start..end]
                .trim()
                .trim_matches(|character| character == '\'' || character == '"')
                .to_string(),
        )
    }

    fn parse_rules(&mut self, css: &str) {
        for block in css.split('}') {
            let Some((selector, declarations)) = block.split_once('{') else {
                continue;
            };
            let declarations: Vec<(String, String)> = declarations
                .split(';')
                .filter_map(|declaration| {
                    let (property, value) = declaration.split_once(':')?;
                    Some((
                        property.trim().to_ascii_lowercase(),
                        value.trim().to_string(),
                    ))
                })
                .collect();
            for selector in selector.split(',') {
                let selector = selector.trim();
                if !selector.is_empty() {
                    let order = self.rules.len();
                    self.rules.push(Rule {
                        selector: selector.to_string(),
                        declarations: declarations.clone(),
                        order,
                    });
                }
            }
        }
    }

    pub fn computed_style(
        &self,
        node: &DomNode,
        ancestors: &[&DomNode],
        inherited: &Style,
    ) -> Style {
        let mut style = Style {
            color: inherited.color,
            font_size: inherited.font_size,
            font_family: inherited.font_family.clone(),
            ..Style::default()
        };
        if node.tag == "h1" {
            style.font_size = 24;
            style.margin_bottom = 12;
        } else if node.tag == "h2" {
            style.font_size = 20;
            style.margin_bottom = 10;
        }

        let mut matching_rules = self
            .rules
            .iter()
            .filter_map(|rule| {
                let specificity = selector_specificity(&rule.selector)?;
                matches_selector(&rule.selector, node, ancestors).then_some((
                    specificity,
                    rule.order,
                    rule,
                ))
            })
            .collect::<Vec<_>>();
        matching_rules.sort_by_key(|(specificity, order, _)| (*specificity, *order));
        for (_, _, rule) in matching_rules {
            apply_declarations(&mut style, &rule.declarations);
        }
        if let Some(inline) = node.attributes.get("style") {
            let declarations = inline
                .split(';')
                .filter_map(|item| {
                    let (property, value) = item.split_once(':')?;
                    Some((
                        property.trim().to_ascii_lowercase(),
                        value.trim().to_string(),
                    ))
                })
                .collect::<Vec<_>>();
            apply_declarations(&mut style, &declarations);
        }
        style
    }
}

fn selector_specificity(selector: &str) -> Option<(u32, u32, u32)> {
    let tokens = selector.replace('>', " > ");
    let mut ids = 0;
    let mut classes = 0;
    let mut elements = 0;
    let mut has_compound = false;
    for token in tokens.split_whitespace().filter(|token| *token != ">") {
        has_compound = true;
        let mut chars = token.chars().peekable();
        let mut element = String::new();
        while let Some(character) = chars.next() {
            match character {
                '#' => {
                    if chars.peek().is_none() {
                        return None;
                    }
                    ids += 1;
                    while chars
                        .peek()
                        .is_some_and(|next| *next != '#' && *next != '.')
                    {
                        chars.next();
                    }
                }
                '.' => {
                    if chars.peek().is_none() {
                        return None;
                    }
                    classes += 1;
                    while chars
                        .peek()
                        .is_some_and(|next| *next != '#' && *next != '.')
                    {
                        chars.next();
                    }
                }
                _ => element.push(character),
            }
        }
        if !element.is_empty() && element != "*" {
            elements += 1;
        }
    }
    has_compound.then_some((ids, classes, elements))
}

fn matches_selector(selector: &str, node: &DomNode, ancestors: &[&DomNode]) -> bool {
    let tokens = selector.replace('>', " > ");
    let tokens = tokens.split_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() || tokens.iter().any(|token| *token == "+") {
        return false;
    }

    let mut token_index = tokens.len() - 1;
    if !matches_compound(tokens[token_index], node) {
        return false;
    }
    let mut ancestor_index = ancestors.len();

    while token_index > 0 {
        token_index -= 1;
        let combinator = if tokens[token_index] == ">" {
            token_index = match token_index.checked_sub(1) {
                Some(index) => index,
                None => return false,
            };
            ">"
        } else {
            " "
        };
        let selector_part = tokens[token_index];

        if combinator == ">" {
            if ancestor_index == 0
                || !matches_compound(selector_part, ancestors[ancestor_index - 1])
            {
                return false;
            }
            ancestor_index -= 1;
        } else {
            let Some(index) = (0..ancestor_index)
                .rev()
                .find(|index| matches_compound(selector_part, ancestors[*index]))
            else {
                return false;
            };
            ancestor_index = index;
        }
        if token_index == 0 {
            break;
        }
    }
    true
}

fn matches_compound(selector: &str, node: &DomNode) -> bool {
    if node.is_text() {
        return false;
    }
    let mut chars = selector.chars().peekable();
    let mut element = String::new();
    let mut conditions = Vec::new();
    while let Some(character) = chars.next() {
        match character {
            '#' | '.' => {
                let mut value = String::new();
                while chars
                    .peek()
                    .is_some_and(|next| *next != '#' && *next != '.')
                {
                    value.push(chars.next().unwrap());
                }
                if value.is_empty() {
                    return false;
                }
                conditions.push((character, value));
            }
            _ => element.push(character),
        }
    }
    if !element.is_empty() && element != "*" && !element.eq_ignore_ascii_case(&node.tag) {
        return false;
    }
    conditions.into_iter().all(|(kind, value)| match kind {
        '#' => node.attributes.get("id").is_some_and(|id| id == &value),
        '.' => node
            .attributes
            .get("class")
            .is_some_and(|classes| classes.split_whitespace().any(|class| class == value)),
        _ => false,
    })
}

fn apply_declarations(style: &mut Style, declarations: &[(String, String)]) {
    for (property, value) in declarations {
        match property.as_str() {
            "color" => {
                if let Some(color) = parse_color(value) {
                    style.color = color;
                }
            }
            "background" | "background-color" => style.background = parse_color(value),
            "font-size" => {
                if let Some(size) = value.strip_suffix("px").and_then(|v| v.trim().parse().ok()) {
                    style.font_size = size;
                }
            }
            "margin-bottom" => {
                if let Some(margin) = value.strip_suffix("px").and_then(|v| v.trim().parse().ok()) {
                    style.margin_bottom = margin;
                }
            }
            "display" => {
                style.display = match value.trim().to_ascii_lowercase().as_str() {
                    "none" => DisplayMode::None,
                    "inline" => DisplayMode::Inline,
                    "flex" => DisplayMode::Flex,
                    "grid" => DisplayMode::Grid,
                    _ => DisplayMode::Block,
                };
            }
            "width" => style.width = parse_length(value),
            "height" => style.height = parse_length(value),
            "flex-direction" => {
                style.flex_direction = if value.trim().eq_ignore_ascii_case("column") {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                };
            }
            "gap" => style.gap = parse_length(value).unwrap_or(0),
            "grid-template-columns" => {
                let columns = value.split_whitespace().count();
                style.grid_columns = columns.max(1);
            }
            "font-family" => style.font_family = Some(value.trim().trim_matches('"').to_string()),
            _ => {}
        }
    }
}

fn parse_length(value: &str) -> Option<i32> {
    value
        .trim()
        .strip_suffix("px")
        .and_then(|value| value.trim().parse().ok())
}

fn parse_color(value: &str) -> Option<Color> {
    let value = value.trim().to_ascii_lowercase();
    let color = match value.as_str() {
        "black" => [0, 0, 0, 255],
        "white" => [255, 255, 255, 255],
        "red" => [220, 40, 40, 255],
        "green" => [30, 150, 80, 255],
        "blue" => [40, 90, 210, 255],
        "gray" | "grey" => [110, 115, 125, 255],
        value if value.starts_with('#') && value.len() == 7 => {
            let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&value[range], 16).ok();
            [parse(1..3)?, parse(3..5)?, parse(5..7)?, 255]
        }
        _ => return None,
    };
    Some(Color(color))
}

#[cfg(test)]
mod tests {
    use super::Stylesheet;
    use crate::html::parse;

    #[test]
    fn applies_tag_class_and_inline_styles() {
        let sheet =
            Stylesheet::from_html("<style>p { color: red; } .note { font-size: 20px; }</style>");
        let dom = parse(r#"<p class="note" style="margin-bottom: 4px">Hello</p>"#);
        let paragraph = &dom.children[0].children[0];
        let style = sheet.computed_style(paragraph, &[], &crate::css::Style::default());
        assert_eq!(style.color.0, [220, 40, 40, 255]);
        assert_eq!(style.font_size, 20);
        assert_eq!(style.margin_bottom, 4);
    }

    #[test]
    fn cascade_respects_specificity_and_inline_styles() {
        let sheet =
            Stylesheet::from_css("p { color: red } .note { color: blue } #target { color: green }");
        let dom = parse(r#"<p id="target" class="note" style="color: white">Text</p>"#);
        let paragraph = &dom.children[0].children[0];
        assert_eq!(
            sheet
                .computed_style(paragraph, &[], &crate::css::Style::default())
                .color
                .0,
            [255, 255, 255, 255]
        );

        let without_inline = parse(r#"<p id="target" class="note">Text</p>"#);
        let paragraph = &without_inline.children[0].children[0];
        assert_eq!(
            sheet
                .computed_style(paragraph, &[], &crate::css::Style::default())
                .color
                .0,
            [30, 150, 80, 255]
        );
    }

    #[test]
    fn matches_descendant_and_child_selectors() {
        let sheet = Stylesheet::from_css("main p { color: red } main > p { font-size: 22px }");
        let dom = parse("<main><section><p>Nested</p></section><p>Direct</p></main>");
        let main = &dom.children[0].children[0];
        let section = &main.children[0];
        let nested = &section.children[0];
        let direct = &main.children[1];

        let main_style = sheet.computed_style(main, &[], &crate::css::Style::default());
        let section_style = sheet.computed_style(section, &[main], &main_style);
        let nested_style = sheet.computed_style(nested, &[main, section], &section_style);
        assert_eq!(nested_style.color.0, [220, 40, 40, 255]);
        assert_eq!(nested_style.font_size, 14);

        let direct_style = sheet.computed_style(direct, &[main], &main_style);
        assert_eq!(direct_style.font_size, 22);
    }

    #[test]
    fn inherits_text_color_and_font_size() {
        let sheet = Stylesheet::from_css(".parent { color: blue; font-size: 20px }");
        let dom = parse(r#"<div class="parent"><p>Text</p></div>"#);
        let parent = &dom.children[0].children[0];
        let child = &parent.children[0];
        let parent_style = sheet.computed_style(parent, &[], &crate::css::Style::default());
        let child_style = sheet.computed_style(child, &[parent], &parent_style);
        assert_eq!(child_style.color, parent_style.color);
        assert_eq!(child_style.font_size, 20);
    }

    #[test]
    fn discovers_font_face_sources() {
        let sources = Stylesheet::font_sources(
            r#"<style>@font-face { font-family: "Demo"; src: url("../demo.ttf") format("truetype"); }</style>"#,
        );
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].family, "Demo");
        assert_eq!(sources[0].source, "../demo.ttf");
    }

    #[test]
    fn rendering_fixture_combines_internal_and_external_styles() {
        let html = include_str!("../tests/fixtures/rendering.html");
        let external_css = include_str!("../tests/fixtures/rendering.css");
        let document = parse(html);
        let mut stylesheet = Stylesheet::from_html(html);
        stylesheet.append_css(external_css);

        let external = document.find_first(".external-style").unwrap();
        let external_style =
            stylesheet.computed_style(external, &[], &crate::css::Style::default());
        assert_eq!(external_style.color.0, [40, 90, 210, 255]);
        assert_eq!(external_style.font_size, 17);

        let font_sources = Stylesheet::font_sources(external_css);
        assert_eq!(font_sources[0].family, "FixtureFont");
    }
}
