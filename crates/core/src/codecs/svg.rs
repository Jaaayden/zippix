use resvg::tiny_skia::{Pixmap, Transform};
use usvg::{Options, Resolvers, Tree};

use crate::{DecodedImage, ZippixError};

pub fn svg_dimensions(input: &[u8]) -> Result<(u32, u32), ZippixError> {
    let opt = Options::default();
    let resolvers = Resolvers::default();
    let tree = Tree::from_data(input, &opt, &resolvers)
        .map_err(|e| ZippixError::Decode(format!("SVG parse failed: {e}")))?;
    let size = tree.size();
    Ok((size.width().round().max(1.0) as u32, size.height().round().max(1.0) as u32))
}

pub fn render_to_rgba(
    input: &[u8],
    target_width: Option<u32>,
    target_height: Option<u32>,
) -> Result<DecodedImage, ZippixError> {
    let opt = Options::default();
    let resolvers = Resolvers::default();
    let tree = Tree::from_data(input, &opt, &resolvers)
        .map_err(|e| ZippixError::Decode(format!("SVG parse failed: {e}")))?;
    let orig = tree.size();
    let ow = orig.width().max(1.0);
    let oh = orig.height().max(1.0);

    let (w, h) = match (target_width.filter(|&v| v > 0), target_height.filter(|&v| v > 0)) {
        (Some(tw), Some(th)) => (tw, th),
        (Some(tw), None) => (tw, (oh * (tw as f32 / ow)).round().max(1.0) as u32),
        (None, Some(th)) => ((ow * (th as f32 / oh)).round().max(1.0) as u32, th),
        (None, None) => (ow.round().max(1.0) as u32, oh.round().max(1.0) as u32),
    };

    let mut pixmap = Pixmap::new(w, h)
        .ok_or_else(|| ZippixError::Decode("SVG render dimensions too large or invalid".into()))?;
    let sx = w as f32 / ow;
    let sy = h as f32 / oh;
    let transform = Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia produces premultiplied RGBA; convert back to straight RGBA8
    let mut rgba = pixmap.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = (px[0] as f32 / af).round().clamp(0.0, 255.0) as u8;
            px[1] = (px[1] as f32 / af).round().clamp(0.0, 255.0) as u8;
            px[2] = (px[2] as f32 / af).round().clamp(0.0, 255.0) as u8;
        }
    }

    Ok(DecodedImage {
        width: w,
        height: h,
        rgba,
    })
}

/// Fast pure-Rust SVG optimizer: strips XML comments, editor metadata, unnecessary
/// whitespace, empty groups, and rounds numeric coordinates based on strength (0..=10).
pub fn optimize_svg(input: &[u8], strength: u8) -> Result<Vec<u8>, ZippixError> {
    let text = std::str::from_utf8(input)
        .map_err(|e| ZippixError::Decode(format!("SVG is not valid UTF-8: {e}")))?;
    let doc = roxmltree::Document::parse(text)
        .map_err(|e| ZippixError::Decode(format!("SVG XML parse failed: {e}")))?;

    let decimals: usize = match strength {
        0 => 4,
        1..=2 => 3,
        3..=5 => 2,
        6..=8 => 1,
        _ => 0,
    };
    let strip_meta = strength >= 1;
    let root = doc.root_element();

    let mut out = String::with_capacity(text.len());
    write_node(&root, &mut out, decimals, strip_meta);
    Ok(out.into_bytes())
}

fn is_editor_ns(ns: Option<&str>) -> bool {
    let Some(ns) = ns else { return false };
    ns.contains("inkscape")
        || ns.contains("sodipodi")
        || ns.contains("adobe")
        || ns.contains("sketch")
        || ns.contains("figma")
        || ns.contains("serif.com")
}

fn write_node(node: &roxmltree::Node<'_, '_>, out: &mut String, decimals: usize, strip_meta: bool) {
    match node.node_type() {
        roxmltree::NodeType::Element => {
            let tag = node.tag_name();
            let local = tag.name();
            if strip_meta
                && (local == "metadata"
                    || local == "title"
                    || local == "desc"
                    || is_editor_ns(tag.namespace()))
            {
                return;
            }
            // Skip empty non-visual <g> groups
            if local == "g" && !node.has_children() && node.attributes().len() == 0 {
                return;
            }

            let prefix = tag.namespace().and_then(|ns| {
                node.lookup_prefix(ns)
            });
            out.push('<');
            if let Some(p) = prefix {
                out.push_str(p);
                out.push(':');
            }
            out.push_str(local);

            // Preserve only namespace declarations newly introduced or overridden on this element.
            let parent = node.parent();
            for ns in node.namespaces() {
                let uri = ns.uri();
                if strip_meta && is_editor_ns(Some(uri)) {
                    continue;
                }
                let inherited = parent.is_some_and(|p| {
                    p.namespaces()
                        .any(|pn| pn.name() == ns.name() && pn.uri() == uri)
                });
                if inherited {
                    continue;
                }
                match ns.name() {
                    Some(name) => {
                        out.push_str(" xmlns:");
                        out.push_str(name);
                    }
                    None => out.push_str(" xmlns"),
                }
                out.push_str("=\"");
                push_escaped_attr(out, uri);
                out.push('"');
            }

            for attr in node.attributes() {
                if strip_meta && is_editor_ns(attr.namespace()) {
                    continue;
                }
                if strip_meta && attr.name() == "data-name" {
                    continue;
                }
                out.push(' ');
                if let Some(ns) = attr.namespace() {
                    if let Some(p) = node.lookup_prefix(ns) {
                        out.push_str(p);
                        out.push(':');
                    }
                }
                out.push_str(attr.name());
                out.push_str("=\"");
                let val = attr.value().trim();
                let compacted = if attr.name() == "d"
                    || attr.name() == "points"
                    || attr.name() == "viewBox"
                {
                    minify_numeric_list(val, decimals)
                } else if matches!(attr.name(), "x" | "y" | "x1" | "y1" | "x2" | "y2" | "cx" | "cy" | "r" | "rx" | "ry" | "width" | "height" | "stroke-width") {
                    minify_single_number(val, decimals)
                } else {
                    val.to_string()
                };
                push_escaped_attr(out, &compacted);
                out.push('"');
            }

            let children: Vec<_> = node.children().collect();
            let has_effective = children.iter().any(|c| match c.node_type() {
                roxmltree::NodeType::Element => true,
                roxmltree::NodeType::Text => !c.text().unwrap_or("").trim().is_empty(),
                _ => false,
            });

            if !has_effective {
                out.push_str("/>");
            } else {
                out.push('>');
                for child in children {
                    write_node(&child, out, decimals, strip_meta);
                }
                out.push_str("</");
                if let Some(p) = prefix {
                    out.push_str(p);
                    out.push(':');
                }
                out.push_str(local);
                out.push('>');
            }
        }
        roxmltree::NodeType::Text => {
            if let Some(t) = node.text() {
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    push_escaped_text(out, trimmed);
                }
            }
        }
        _ => {
            // Strip comments and processing instructions
        }
    }
}

fn push_escaped_attr(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn push_escaped_text(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn format_num(v: f64, decimals: usize) -> String {
    if decimals == 0 {
        let r = v.round();
        return format!("{}", r as i64);
    }
    let s = format!("{:.*}", decimals, v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn minify_single_number(s: &str, decimals: usize) -> String {
    if let Ok(v) = s.parse::<f64>() {
        format_num(v, decimals)
    } else {
        s.to_string()
    }
}

fn minify_numeric_list(s: &str, decimals: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut prev_was_space = true;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() || ch == ',' {
            if !prev_was_space && !out.is_empty() {
                out.push(' ');
                prev_was_space = true;
            }
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            if out.ends_with(' ') {
                out.pop();
            }
            out.push(ch);
            prev_was_space = true;
            i += 1;
            continue;
        }
        if ch == '-' || ch == '+' || ch == '.' || ch.is_ascii_digit() {
            let start = i;
            if ch == '-' || ch == '+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < chars.len() {
                let c = chars[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if (c == 'e' || c == 'E') && i > start {
                    i += 1;
                    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            let token: String = chars[start..i].iter().collect();
            if let Ok(v) = token.parse::<f64>() {
                let formatted = format_num(v, decimals);
                if formatted.starts_with('-') && out.ends_with(' ') {
                    out.pop();
                }
                out.push_str(&formatted);
            } else {
                out.push_str(&token);
            }
            prev_was_space = false;
            continue;
        }
        out.push(ch);
        prev_was_space = false;
        i += 1;
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}
