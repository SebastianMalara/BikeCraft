//! A small mutable SVG tree for the drawing post-processing Studio does with the
//! browser DOM (`drawing-parts.js`, `tube-shades.js`, `standard-dimensions.js`,
//! `studio.js: drawingExportVariant`): parse, select with the CSS subset those
//! modules use, edit attributes, insert and remove nodes, serialize, and the
//! geometry boxes `getBoundingClientRect` gives for shapes.

use bikecraft_core::{CoreError, CoreResult};
use std::fmt::Write;

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
const SVG_NS: &str = "http://www.w3.org/2000/svg";

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    Element(Element),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

/// Child indices from the root to an element.
pub(crate) type Path = Vec<usize>;

impl Element {
    pub fn new(name: &str, attrs: &[(&str, &str)]) -> Self {
        Self {
            name: name.into(),
            attrs: attrs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
            children: Vec::new(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.attrs.iter().any(|(k, _)| k == name)
    }

    /// `setAttribute`: an existing attribute keeps its place, a new one goes last.
    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v = value,
            None => self.attrs.push((name.into(), value)),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.attrs.retain(|(k, _)| k != name);
    }

    /// `toggleAttribute(name, force)`.
    pub fn toggle(&mut self, name: &str, force: bool) {
        if force {
            if !self.has(name) {
                self.set(name, "");
            }
        } else {
            self.remove(name);
        }
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            match child {
                Node::Text(text) => out.push_str(text),
                Node::Element(element) => out.push_str(&element.text()),
            }
        }
        out
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.children = if text.is_empty() {
            Vec::new()
        } else {
            vec![Node::Text(text)]
        };
    }

    pub fn at(&self, path: &[usize]) -> &Element {
        path.iter()
            .fold(self, |element, &i| match &element.children[i] {
                Node::Element(child) => child,
                Node::Text(_) => unreachable!("paths point at elements"),
            })
    }

    pub fn at_mut(&mut self, path: &[usize]) -> &mut Element {
        path.iter()
            .fold(self, |element, &i| match &mut element.children[i] {
                Node::Element(child) => child,
                Node::Text(_) => unreachable!("paths point at elements"),
            })
    }

    /// Every element below this one (not itself) matching `selector`, in
    /// document order.
    pub fn select(&self, selector: &Selector) -> Vec<Path> {
        let mut out = Vec::new();
        let mut ancestors = vec![self];
        let mut path = Vec::new();
        collect(self, selector, &mut ancestors, &mut path, &mut out);
        out
    }

    pub fn select_str(&self, selector: &str) -> Vec<Path> {
        self.select(&Selector::parse(selector))
    }

    /// Remove the elements at `paths` (any order; descendants of removed
    /// elements may be listed too).
    pub fn remove_all(&mut self, mut paths: Vec<Path>) {
        paths.sort();
        paths.dedup();
        for path in paths.iter().rev() {
            let (last, parent) = path.split_last().expect("not the root");
            self.at_mut(parent).children.remove(*last);
        }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        write_element(self, &mut out);
        out
    }
}

fn collect<'a>(
    element: &'a Element,
    selector: &Selector,
    ancestors: &mut Vec<&'a Element>,
    path: &mut Vec<usize>,
    out: &mut Vec<Path>,
) {
    for (i, child) in element.children.iter().enumerate() {
        let Node::Element(child) = child else {
            continue;
        };
        path.push(i);
        if selector.matches(child, ancestors) {
            out.push(path.clone());
        }
        ancestors.push(child);
        collect(child, selector, ancestors, path, out);
        ancestors.pop();
        path.pop();
    }
}

fn escape(text: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn write_element(element: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&element.name);
    for (key, value) in &element.attrs {
        write!(out, " {key}=\"{}\"", escape(value, true)).unwrap();
    }
    if element.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for child in &element.children {
        match child {
            Node::Text(text) => out.push_str(&escape(text, false)),
            Node::Element(child) => write_element(child, out),
        }
    }
    write!(out, "</{}>", element.name).unwrap();
}

fn qualified(namespace: Option<&str>, name: &str) -> String {
    match namespace {
        Some(XML_NS) => format!("xml:{name}"),
        Some(XLINK_NS) => format!("xlink:{name}"),
        _ => name.into(),
    }
}

fn convert(node: roxmltree::Node) -> Element {
    let mut element = Element {
        name: node.tag_name().name().into(),
        ..Element::default()
    };
    let parent_namespaces: Vec<_> = node
        .parent_element()
        .map(|p| p.namespaces().map(|n| (n.name(), n.uri())).collect())
        .unwrap_or_default();
    for namespace in node.namespaces() {
        let pair = (namespace.name(), namespace.uri());
        if parent_namespaces.contains(&pair) || namespace.uri() == XML_NS {
            continue;
        }
        let key = namespace
            .name()
            .map_or_else(|| "xmlns".to_string(), |prefix| format!("xmlns:{prefix}"));
        element.attrs.push((key, namespace.uri().into()));
    }
    for attribute in node.attributes() {
        element.attrs.push((
            qualified(attribute.namespace(), attribute.name()),
            attribute.value().into(),
        ));
    }
    for child in node.children() {
        if child.is_element() {
            element.children.push(Node::Element(convert(child)));
        } else if child.is_text() {
            let text = child.text().unwrap_or_default();
            if let Some(Node::Text(previous)) = element.children.last_mut() {
                previous.push_str(text);
            } else {
                element.children.push(Node::Text(text.into()));
            }
        }
    }
    element
}

/// Parse an SVG document into its root element.
pub(crate) fn parse(svg: &str) -> CoreResult<Element> {
    let document = roxmltree::Document::parse(svg).map_err(|error| {
        CoreError::new(
            "validation_error",
            "/payload/svg",
            format!("Invalid SVG: {error}"),
        )
    })?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace().is_some_and(|ns| ns != SVG_NS)
    {
        return Err(CoreError::new(
            "validation_error",
            "/payload/svg",
            "Expected an SVG drawing",
        ));
    }
    Ok(convert(root))
}

// ---------------------------------------------------------------------------
// Selectors: the subset the Studio modules use. A list of complex selectors
// separated by commas; a complex selector is compounds joined by descendant
// combinators; a compound is an optional tag, attribute tests and `:not()`.

#[derive(Clone, Debug)]
pub(crate) struct Selector(Vec<Vec<Compound>>);

#[derive(Clone, Debug, Default)]
struct Compound {
    tag: Option<String>,
    tests: Vec<Test>,
}

#[derive(Clone, Debug)]
enum Test {
    Has(String),
    Equals(String, String),
    Prefix(String, String),
    Not(Box<Compound>),
}

impl Compound {
    fn matches(&self, element: &Element) -> bool {
        self.tag.as_ref().is_none_or(|tag| *tag == element.name)
            && self.tests.iter().all(|test| match test {
                Test::Has(name) => element.has(name),
                Test::Equals(name, value) => element.get(name) == Some(value.as_str()),
                Test::Prefix(name, value) => element
                    .get(name)
                    .is_some_and(|v| v.starts_with(value.as_str())),
                Test::Not(inner) => !inner.matches(element),
            })
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn word(&mut self) -> String {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b':'))
        {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.at]).into()
    }

    fn compound(&mut self) -> Compound {
        let mut compound = Compound::default();
        if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            compound.tag = Some(self.word());
        }
        loop {
            match self.peek() {
                Some(b'[') => {
                    self.at += 1;
                    let name = self.word();
                    let prefix = self.peek() == Some(b'^');
                    if prefix {
                        self.at += 1;
                    }
                    if self.peek() == Some(b'=') {
                        self.at += 1;
                        let value = match self.peek() {
                            Some(quote @ (b'"' | b'\'')) => {
                                self.at += 1;
                                let start = self.at;
                                while self.peek() != Some(quote) {
                                    self.at += 1;
                                }
                                let value =
                                    String::from_utf8_lossy(&self.text[start..self.at]).into();
                                self.at += 1;
                                value
                            }
                            _ => self.word(),
                        };
                        compound.tests.push(if prefix {
                            Test::Prefix(name, value)
                        } else {
                            Test::Equals(name, value)
                        });
                    } else {
                        compound.tests.push(Test::Has(name));
                    }
                    assert_eq!(self.peek(), Some(b']'), "selector attribute");
                    self.at += 1;
                }
                Some(b':') => {
                    self.at += 1;
                    assert_eq!(self.word(), "not", "selector pseudo-class");
                    assert_eq!(self.peek(), Some(b'('));
                    self.at += 1;
                    let inner = self.compound();
                    assert_eq!(self.peek(), Some(b')'));
                    self.at += 1;
                    compound.tests.push(Test::Not(Box::new(inner)));
                }
                _ => return compound,
            }
        }
    }
}

impl Selector {
    /// Parse a selector of the supported subset; panics on anything else, as the
    /// selectors are constants of this crate.
    pub fn parse(text: &str) -> Self {
        let mut reader = Reader {
            text: text.as_bytes(),
            at: 0,
        };
        let mut list = vec![Vec::new()];
        loop {
            while reader.peek() == Some(b' ') {
                reader.at += 1;
            }
            match reader.peek() {
                None => break,
                Some(b',') => {
                    reader.at += 1;
                    list.push(Vec::new());
                }
                Some(_) => {
                    let compound = reader.compound();
                    assert!(
                        compound.tag.is_some() || !compound.tests.is_empty(),
                        "unsupported selector {text}"
                    );
                    list.last_mut().unwrap().push(compound);
                }
            }
        }
        Self(list)
    }

    /// Whether `element` matches, given its ancestors (root first, parent last).
    pub fn matches(&self, element: &Element, ancestors: &[&Element]) -> bool {
        self.0.iter().any(|complex| {
            let Some((last, rest)) = complex.split_last() else {
                return false;
            };
            if !last.matches(element) {
                return false;
            }
            // Descendant combinators: match the remaining compounds right to left
            // against the ancestors, nearest first (greedy is exact for this case).
            let mut remaining = rest.iter().rev().peekable();
            for ancestor in ancestors.iter().rev() {
                if let Some(compound) = remaining.peek() {
                    if compound.matches(ancestor) {
                        remaining.next();
                    }
                }
            }
            remaining.peek().is_none()
        })
    }
}

// ---------------------------------------------------------------------------
// Geometry: affine transforms and the object bounding boxes of shapes.

/// An affine transform `[a, b, c, d, e, f]` (SVG matrix order).
pub(crate) type Matrix = [f64; 6];

pub(crate) const IDENTITY: Matrix = [1., 0., 0., 1., 0., 0.];

pub(crate) fn multiply(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

pub(crate) fn apply(m: Matrix, [x, y]: [f64; 2]) -> [f64; 2] {
    [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
}

fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.') {
            let start = i;
            i += 1;
            let mut dot = c == b'.';
            let mut exponent = false;
            while i < bytes.len() {
                let d = bytes[i];
                if d.is_ascii_digit() {
                    i += 1;
                } else if d == b'.' && !dot && !exponent {
                    dot = true;
                    i += 1;
                } else if matches!(d, b'e' | b'E') && !exponent {
                    exponent = true;
                    i += 1;
                    if i < bytes.len() && matches!(bytes[i], b'-' | b'+') {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            if let Ok(value) = text[start..i].parse() {
                out.push(value);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parse an SVG `transform` attribute.
pub(crate) fn transform(text: &str) -> Matrix {
    let mut matrix = IDENTITY;
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let name = rest[..open]
            .trim_matches(|c: char| c.is_whitespace() || c == ',')
            .to_string();
        let Some(close) = rest[open..].find(')') else {
            break;
        };
        let args = numbers(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
        let arg = |i: usize, fallback: f64| args.get(i).copied().unwrap_or(fallback);
        let step = match name.as_str() {
            "translate" => [1., 0., 0., 1., arg(0, 0.), arg(1, 0.)],
            "scale" => [arg(0, 1.), 0., 0., arg(1, arg(0, 1.)), 0., 0.],
            "rotate" => {
                let (sin, cos) = arg(0, 0.).to_radians().sin_cos();
                let (cx, cy) = (arg(1, 0.), arg(2, 0.));
                let rotation = [cos, sin, -sin, cos, 0., 0.];
                multiply(
                    multiply([1., 0., 0., 1., cx, cy], rotation),
                    [1., 0., 0., 1., -cx, -cy],
                )
            }
            "matrix" if args.len() == 6 => [args[0], args[1], args[2], args[3], args[4], args[5]],
            "skewX" => [1., 0., arg(0, 0.).to_radians().tan(), 1., 0., 0.],
            "skewY" => [1., arg(0, 0.).to_radians().tan(), 0., 1., 0., 0.],
            _ => IDENTITY,
        };
        matrix = multiply(matrix, step);
    }
    matrix
}

/// An axis-aligned box in some coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<Self> {
        let mut out: Option<Self> = None;
        for [x, y] in points {
            out = Some(match out {
                None => Self {
                    left: x,
                    top: y,
                    right: x,
                    bottom: y,
                },
                Some(r) => Self {
                    left: r.left.min(x),
                    top: r.top.min(y),
                    right: r.right.max(x),
                    bottom: r.bottom.max(y),
                },
            });
        }
        out
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn corners(self) -> [[f64; 2]; 4] {
        [
            [self.left, self.top],
            [self.right, self.top],
            [self.right, self.bottom],
            [self.left, self.bottom],
        ]
    }

    /// The box around this box mapped through `m` (`getBoundingClientRect`).
    pub fn mapped(self, m: Matrix) -> Self {
        Self::around(self.corners().map(|p| apply(m, p))).expect("four corners")
    }
}

fn attr_number(element: &Element, name: &str) -> f64 {
    element
        .get(name)
        .and_then(|v| v.trim().trim_end_matches("px").parse().ok())
        .unwrap_or(0.)
}

/// Extremes of a cubic Bézier along one axis (the parameters in (0, 1)).
fn cubic_extremes(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = -p0 + 3. * p1 - 3. * p2 + p3;
    let b = 2. * (p0 - 2. * p1 + p2);
    let c = p1 - p0;
    let mut roots = Vec::new();
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            roots.push(-c / b);
        }
    } else {
        let disc = b * b - 4. * a * c;
        if disc >= 0. {
            let s = disc.sqrt();
            roots.push((-b + s) / (2. * a));
            roots.push((-b - s) / (2. * a));
        }
    }
    roots.into_iter().filter(|t| *t > 0. && *t < 1.).collect()
}

fn cubic_at(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let u = 1. - t;
    std::array::from_fn(|i| {
        u * u * u * p0[i] + 3. * u * u * t * p1[i] + 3. * u * t * t * p2[i] + t * t * t * p3[i]
    })
}

#[allow(clippy::too_many_arguments)]
fn arc_points(
    from: [f64; 2],
    mut rx: f64,
    mut ry: f64,
    rotation: f64,
    large: bool,
    sweep: bool,
    to: [f64; 2],
    out: &mut Vec<[f64; 2]>,
) {
    out.push(to);
    if rx == 0. || ry == 0. || from == to {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    let (sin, cos) = rotation.to_radians().sin_cos();
    let dx = (from[0] - to[0]) / 2.;
    let dy = (from[1] - to[1]) / 2.;
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1. {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut factor = (num / den).max(0.).sqrt();
    if large == sweep {
        factor = -factor;
    }
    let cx1 = factor * rx * y1 / ry;
    let cy1 = -factor * ry * x1 / rx;
    let cx = cos * cx1 - sin * cy1 + (from[0] + to[0]) / 2.;
    let cy = sin * cx1 + cos * cy1 + (from[1] + to[1]) / 2.;
    let angle = |ux: f64, uy: f64| uy.atan2(ux);
    let start = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - start;
    let tau = std::f64::consts::TAU;
    if sweep && delta < 0. {
        delta += tau;
    } else if !sweep && delta > 0. {
        delta -= tau;
    }
    let point = |t: f64| {
        let (s, c) = t.sin_cos();
        [
            cx + rx * c * cos - ry * s * sin,
            cy + rx * c * sin + ry * s * cos,
        ]
    };
    // Axis extremes: where d/dt of x or y vanishes.
    let tx = (-ry * sin).atan2(rx * cos);
    let ty = (ry * cos).atan2(rx * sin);
    for base in [tx, ty] {
        for k in -4..=4 {
            let t = base + f64::from(k) * std::f64::consts::PI;
            let offset = (t - start) / delta;
            if offset > 0. && offset < 1. {
                out.push(point(t));
            }
        }
    }
}

/// The points whose box is the tight box of path data `d`.
fn path_points(d: &str) -> Vec<[f64; 2]> {
    let bytes = d.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut current = [0., 0.];
    let mut start = [0., 0.];
    let mut command = b'M';
    let mut last_control: Option<[f64; 2]> = None;
    let mut last_quad: Option<[f64; 2]> = None;
    let mut read = |i: &mut usize, flag: bool| -> Option<f64> {
        while *i < bytes.len() && (bytes[*i].is_ascii_whitespace() || bytes[*i] == b',') {
            *i += 1;
        }
        if flag {
            let c = *bytes.get(*i)?;
            if c == b'0' || c == b'1' {
                *i += 1;
                return Some(f64::from(c - b'0'));
            }
            return None;
        }
        let begin = *i;
        if *i < bytes.len() && matches!(bytes[*i], b'-' | b'+') {
            *i += 1;
        }
        let mut dot = false;
        while *i < bytes.len() && (bytes[*i].is_ascii_digit() || (bytes[*i] == b'.' && !dot)) {
            dot |= bytes[*i] == b'.';
            *i += 1;
        }
        if *i < bytes.len() && matches!(bytes[*i], b'e' | b'E') {
            *i += 1;
            if *i < bytes.len() && matches!(bytes[*i], b'-' | b'+') {
                *i += 1;
            }
            while *i < bytes.len() && bytes[*i].is_ascii_digit() {
                *i += 1;
            }
        }
        d[begin..*i].parse().ok()
    };
    loop {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            command = bytes[i];
            i += 1;
            if matches!(command, b'Z' | b'z') {
                current = start;
                last_control = None;
                last_quad = None;
                continue;
            }
        } else if matches!(command, b'Z' | b'z') {
            break;
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { current } else { [0., 0.] };
        let pt = |i: &mut usize,
                  read: &mut dyn FnMut(&mut usize, bool) -> Option<f64>|
         -> Option<[f64; 2]> {
            Some([read(i, false)? + base[0], read(i, false)? + base[1]])
        };
        let before = i;
        let ok = (|| -> Option<()> {
            match command.to_ascii_uppercase() {
                b'M' => {
                    current = pt(&mut i, &mut read)?;
                    start = current;
                    out.push(current);
                    command = if relative { b'l' } else { b'L' };
                    last_control = None;
                    last_quad = None;
                }
                b'L' => {
                    current = pt(&mut i, &mut read)?;
                    out.push(current);
                    last_control = None;
                    last_quad = None;
                }
                b'H' => {
                    current[0] = read(&mut i, false)? + base[0];
                    out.push(current);
                    last_control = None;
                    last_quad = None;
                }
                b'V' => {
                    current[1] = read(&mut i, false)? + base[1];
                    out.push(current);
                    last_control = None;
                    last_quad = None;
                }
                b'C' | b'S' => {
                    let c1 = if command.eq_ignore_ascii_case(&b'C') {
                        pt(&mut i, &mut read)?
                    } else {
                        last_control.map_or(current, |c| {
                            [2. * current[0] - c[0], 2. * current[1] - c[1]]
                        })
                    };
                    let c2 = pt(&mut i, &mut read)?;
                    let end = pt(&mut i, &mut read)?;
                    out.push(end);
                    for axis in 0..2 {
                        for t in cubic_extremes(current[axis], c1[axis], c2[axis], end[axis]) {
                            out.push(cubic_at(current, c1, c2, end, t));
                        }
                    }
                    last_control = Some(c2);
                    last_quad = None;
                    current = end;
                }
                b'Q' | b'T' => {
                    let control = if command.eq_ignore_ascii_case(&b'Q') {
                        pt(&mut i, &mut read)?
                    } else {
                        last_quad.map_or(current, |c| {
                            [2. * current[0] - c[0], 2. * current[1] - c[1]]
                        })
                    };
                    let end = pt(&mut i, &mut read)?;
                    let c1 =
                        std::array::from_fn(|k| current[k] + 2. / 3. * (control[k] - current[k]));
                    let c2 = std::array::from_fn(|k| end[k] + 2. / 3. * (control[k] - end[k]));
                    out.push(end);
                    for axis in 0..2 {
                        for t in cubic_extremes(current[axis], c1[axis], c2[axis], end[axis]) {
                            out.push(cubic_at(current, c1, c2, end, t));
                        }
                    }
                    last_quad = Some(control);
                    last_control = None;
                    current = end;
                }
                b'A' => {
                    let rx = read(&mut i, false)?;
                    let ry = read(&mut i, false)?;
                    let rotation = read(&mut i, false)?;
                    let large = read(&mut i, true)? != 0.;
                    let sweep = read(&mut i, true)? != 0.;
                    let end = pt(&mut i, &mut read)?;
                    arc_points(current, rx, ry, rotation, large, sweep, end, &mut out);
                    current = end;
                    last_control = None;
                    last_quad = None;
                }
                _ => return None,
            }
            Some(())
        })();
        if ok.is_none() || i == before {
            break;
        }
    }
    out
}

/// The object bounding box of a basic shape in its own user space, or `None`
/// for elements without geometry of their own.
pub(crate) fn shape_box(element: &Element) -> Option<Rect> {
    let n = |name| attr_number(element, name);
    match element.name.as_str() {
        "rect" => Some(Rect {
            left: n("x"),
            top: n("y"),
            right: n("x") + n("width"),
            bottom: n("y") + n("height"),
        }),
        "circle" => Some(Rect {
            left: n("cx") - n("r"),
            top: n("cy") - n("r"),
            right: n("cx") + n("r"),
            bottom: n("cy") + n("r"),
        }),
        "ellipse" => Some(Rect {
            left: n("cx") - n("rx"),
            top: n("cy") - n("ry"),
            right: n("cx") + n("rx"),
            bottom: n("cy") + n("ry"),
        }),
        "line" => Rect::around([[n("x1"), n("y1")], [n("x2"), n("y2")]]),
        "polyline" | "polygon" => {
            let values = numbers(element.get("points").unwrap_or_default());
            Rect::around(values.chunks_exact(2).map(|p| [p[0], p[1]]))
        }
        "path" => Rect::around(path_points(element.get("d").unwrap_or_default())),
        _ => None,
    }
}

/// The transform of an element relative to its parent.
pub(crate) fn own_transform(element: &Element) -> Matrix {
    element.get("transform").map_or(IDENTITY, transform)
}

/// Whether the element or an ancestor is `display="none"` (no client rects).
pub(crate) fn displayed(root: &Element, path: &[usize]) -> bool {
    let mut element = root;
    if element.get("display") == Some("none") {
        return false;
    }
    for &i in path {
        element = match &element.children[i] {
            Node::Element(child) => child,
            Node::Text(_) => return false,
        };
        if element.get("display") == Some("none")
            || matches!(
                element.name.as_str(),
                "defs" | "pattern" | "clipPath" | "mask" | "symbol" | "marker"
            )
        {
            return false;
        }
    }
    true
}

/// The matrix from an element's user space to the root's user space, including
/// the element's own transform.
pub(crate) fn user_matrix(root: &Element, path: &[usize]) -> Matrix {
    let mut matrix = IDENTITY;
    let mut element = root;
    for &i in path {
        element = match &element.children[i] {
            Node::Element(child) => child,
            Node::Text(_) => break,
        };
        matrix = multiply(matrix, own_transform(element));
    }
    matrix
}

/// The object bounding box of an element (a shape, or a group's content) in
/// its own user space; text has no box here (the host measures it).
pub(crate) fn object_box(element: &Element) -> Option<Rect> {
    if let Some(rect) = shape_box(element) {
        return Some(rect);
    }
    if !matches!(element.name.as_str(), "g" | "a" | "svg") {
        return None;
    }
    element
        .elements()
        .filter(|child| child.get("display") != Some("none"))
        .filter_map(|child| object_box(child).map(|r| r.mapped(own_transform(child))))
        .reduce(Rect::union)
}

/// JavaScript's `Number.prototype.toString` for finite numbers.
pub(crate) fn js_number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    let magnitude = value.abs();
    if (1e-6..1e21).contains(&magnitude) {
        return format!("{value}");
    }
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_match_studio_subset() {
        let root = parse(r#"<svg xmlns="http://www.w3.org/2000/svg"><g data-view-part="dimensions"><text x="1">a</text></g><g data-tube="top_tube" data-seat-sleeve=""><path d="M0 0L10 5"/></g><g data-tube="down_tube"><path d="M0 0"/></g><polyline data-drivetrain="rear-derailleur" data-drivetrain-part="chain_route"/></svg>"#).unwrap();
        assert_eq!(
            root.select_str("[data-view-part=dimensions] text"),
            vec![vec![0, 0]]
        );
        assert_eq!(
            root.select_str("[data-tube]:not([data-seat-sleeve])"),
            vec![vec![2]]
        );
        assert_eq!(
            root.select_str(
                r#"[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])"#
            ),
            Vec::<Path>::new()
        );
        assert_eq!(
            root.select_str(r#"[data-tube="top_tube"], polyline"#),
            vec![vec![1], vec![3]]
        );
    }

    #[test]
    fn path_boxes_are_tight() {
        let r = shape_box(&Element::new("path", &[("d", "M 0 0 C 0 10 10 10 10 0")])).unwrap();
        assert!((r.bottom - 7.5).abs() < 1e-9, "{r:?}");
        let r = shape_box(&Element::new(
            "path",
            &[("d", "M -10 0 A 10 10 0 0 1 10 0")],
        ))
        .unwrap();
        assert!((r.top + 10.).abs() < 1e-9, "{r:?}");
        let r = shape_box(&Element::new("path", &[("d", "m 1 1 h 4 v 2 z")])).unwrap();
        assert_eq!((r.left, r.top, r.right, r.bottom), (1., 1., 5., 3.));
    }

    #[test]
    fn serialization_round_trips() {
        let text = r#"<svg xmlns="http://www.w3.org/2000/svg" xml:lang="en"><title>A &amp; B</title><path d="M0 0" data-x="&quot;"/></svg>"#;
        assert_eq!(parse(text).unwrap().serialize(), text);
        assert_eq!(js_number(1e-7), "1e-7");
        assert_eq!(js_number(0.5), "0.5");
        assert_eq!(js_number(-3.), "-3");
    }
}
