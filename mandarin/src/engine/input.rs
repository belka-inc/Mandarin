//! Page-level interaction with form controls, mirroring the reference rules of
//! `argus-content`: focus markers, text editing state, checkbox/radio/select
//! toggles and `<details>` open state, all kept in the DOM as attributes so the
//! layout engine (and form submission) read the same source of truth.

use argus_dom::{Attribute, Document, ElementData, NodeData, NodeId};

/// A text field that currently has keyboard focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub node: NodeId,
    /// The element id (the marker the layout's focus ring keys off).
    pub id: String,
    /// Placeholder hidden while the field is focused (restored on blur).
    placeholder: Option<String>,
}

/// Walk the whole tree in document order, looking for `id`.
pub fn find_by_id(doc: &Document, id: &str) -> Option<NodeId> {
    fn walk(doc: &Document, node: NodeId, id: &str) -> Option<NodeId> {
        if doc
            .node(node)
            .as_element()
            .is_some_and(|e| e.attr("id") == Some(id))
        {
            return Some(node);
        }

        for child in doc.children(node) {
            if let Some(found) = walk(doc, child, id) {
                return Some(found);
            }
        }

        None
    }

    if id.is_empty() {
        return None;
    }

    walk(doc, doc.root(), id)
}

/// All ids with their elements, in document order.
fn elements(doc: &Document) -> Vec<NodeId> {
    fn walk(doc: &Document, node: NodeId, out: &mut Vec<NodeId>) {
        if doc.node(node).as_element().is_some() {
            out.push(node);
        }
        for child in doc.children(node) {
            walk(doc, child, out);
        }
    }

    let mut out = Vec::new();
    walk(doc, doc.root(), &mut out);
    out
}

/// Add (or overwrite) an attribute on an element.
pub fn set_attr(doc: &mut Document, node: NodeId, name: &str, value: &str) {
    let NodeData::Element(e) = doc.data_mut(node) else {
        return;
    };

    match e.attrs.iter_mut().find(|a| &*a.name == name) {
        Some(attr) => attr.value = value.to_string(),
        None => e.attrs.push(Attribute::new(name, value)),
    }
}

/// Remove an attribute from an element (no-op if absent).
pub fn remove_attr(doc: &mut Document, node: NodeId, name: &str) {
    if let NodeData::Element(e) = doc.data_mut(node) {
        e.attrs.retain(|a| &*a.name != name);
    }
}

/// Whether `e` is a text-editable field: a text-like `<input>` or a `<textarea>`.
pub fn is_editable(e: &ElementData) -> bool {
    (e.name.is_html("input")
        && matches!(
            e.attr("type").unwrap_or("text"),
            "text" | "search" | "email" | "url" | "tel" | "password"
        ))
        || e.name.is_html("textarea")
}

pub fn is_textarea(e: &ElementData) -> bool {
    e.name.is_html("textarea")
}

fn is_disabled_or_readonly(e: &ElementData) -> bool {
    e.attr("disabled").is_some() || e.attr("readonly").is_some()
}

/// The current text of a field: its `value` attribute, or (for a `<textarea>`)
/// its initial text content.
pub fn current_value(doc: &Document, node: NodeId) -> String {
    let Some(e) = doc.node(node).as_element() else {
        return String::new();
    };

    match e.attr("value") {
        Some(value) if !value.is_empty() => value.to_string(),
        _ if is_textarea(e) => {
            fn collect(doc: &Document, node: NodeId, out: &mut String) {
                for child in doc.children(node) {
                    match &doc.node(child).data {
                        NodeData::Text(text) => out.push_str(text),
                        _ => collect(doc, child, out),
                    }
                }
            }

            let mut text = String::new();
            collect(doc, node, &mut text);
            text
        }
        _ => String::new(),
    }
}

/// Store the edited text in the `value` attribute. A `<textarea>`'s initial
/// text children are cleared the first time so an empty value stays empty.
pub fn set_value(doc: &mut Document, node: NodeId, value: &str) {
    set_attr(doc, node, "value", value);

    if doc.node(node).as_element().is_some_and(is_textarea) {
        for child in doc.children(node).collect::<Vec<_>>() {
            *doc.data_mut(child) = NodeData::Text(String::new());
        }
    }
}

/// Focus an editable field: mark it for the layout's focus ring and hide the
/// placeholder while the user types. Returns `None` if the node is not an
/// editable field or cannot be focused (no id, disabled, readonly).
pub fn focus(doc: &mut Document, node: NodeId) -> Option<Field> {
    let (id, placeholder, textarea) = {
        let e = doc.node(node).as_element()?;

        if !is_editable(e) || is_disabled_or_readonly(e) {
            return None;
        }

        (
            e.attr("id")?.to_string(),
            e.attr("placeholder").map(str::to_string),
            is_textarea(e),
        )
    };

    set_attr(doc, node, "__argus_focus", "");
    remove_attr(doc, node, "placeholder");

    // A textarea's initial content becomes its value once it is edited.
    if textarea {
        let text = current_value(doc, node);
        set_value(doc, node, &text);
    }

    Some(Field {
        node,
        id,
        placeholder,
    })
}

/// Undo [`focus`]: drop the marker and restore the placeholder.
pub fn blur(doc: &mut Document, field: &Field) {
    remove_attr(doc, field.node, "__argus_focus");

    if let Some(placeholder) = &field.placeholder {
        set_attr(doc, field.node, "placeholder", placeholder);
    }
}

fn has_attr(doc: &Document, node: NodeId, name: &str) -> bool {
    doc.node(node)
        .as_element()
        .is_some_and(|e| e.attr(name).is_some())
}

fn toggle_attr(doc: &mut Document, node: NodeId, name: &str) {
    if has_attr(doc, node, name) {
        remove_attr(doc, node, name);
    } else {
        set_attr(doc, node, name, "");
    }
}

/// The `<option>` nodes inside a `<select>`, in document order.
fn select_options(doc: &Document, select: NodeId) -> Vec<NodeId> {
    fn collect(doc: &Document, node: NodeId, out: &mut Vec<NodeId>) {
        for child in doc.children(node) {
            if doc
                .node(child)
                .as_element()
                .is_some_and(|e| e.name.is_html("option"))
            {
                out.push(child);
            }
            collect(doc, child, out);
        }
    }

    let mut out = Vec::new();
    collect(doc, select, &mut out);
    out
}

#[cfg(test)]
fn is_checked(doc: &Document, node: NodeId) -> bool {
    has_attr(doc, node, "checked")
}

/// A checkbox flips; a radio selects within its `name` group; a `<select>`
/// advances to its next option (wrapping). Returns whether anything changed.
pub fn toggle_control(doc: &mut Document, node: NodeId) -> bool {
    let Some(e) = doc.node(node).as_element() else {
        return false;
    };

    if e.name.is_html("select") {
        let options = select_options(doc, node);

        if options.is_empty() {
            return false;
        }

        let current = options
            .iter()
            .position(|&o| has_attr(doc, o, "selected"))
            .unwrap_or(0);
        let next = (current + 1) % options.len();

        for (index, &option) in options.iter().enumerate() {
            if index == next {
                set_attr(doc, option, "selected", "");
            } else {
                remove_attr(doc, option, "selected");
            }
        }

        return true;
    }

    if !e.name.is_html("input") {
        return false;
    }

    match e.attr("type").unwrap_or("text") {
        "checkbox" => {
            toggle_attr(doc, node, "checked");
            true
        }
        "radio" => {
            if let Some(name) = e.attr("name").map(str::to_string) {
                let group = elements(doc)
                    .into_iter()
                    .filter(|&n| {
                        doc.node(n).as_element().is_some_and(|e| {
                            e.name.is_html("input")
                                && e.attr("type") == Some("radio")
                                && e.attr("name") == Some(name.as_str())
                        })
                    })
                    .collect::<Vec<_>>();

                for member in group {
                    remove_attr(doc, member, "checked");
                }
            }

            set_attr(doc, node, "checked", "");
            true
        }
        _ => false,
    }
}

/// The `n`-th `<details>` (document order).
fn nth_details(doc: &Document, n: usize) -> Option<NodeId> {
    elements(doc)
        .into_iter()
        .filter(|&node| {
            doc.node(node)
                .as_element()
                .is_some_and(|e| e.name.is_html("details"))
        })
        .nth(n)
}

/// Flip the open state of the `n`-th `<details>`.
pub fn toggle_details(doc: &mut Document, n: usize) -> bool {
    let Some(details) = nth_details(doc, n) else {
        return false;
    };

    toggle_attr(doc, details, "open");
    true
}

/// Whether `node` is an editable field.
pub fn is_editable_node(doc: &Document, node: NodeId) -> bool {
    doc.node(node)
        .as_element()
        .is_some_and(|e| is_editable(e) && !is_disabled_or_readonly(e) && e.attr("id").is_some())
}

/// The `href` of the `<a>` element itself or its nearest ancestor — so block
/// links (tiles, cards) work even though the layout only emits link regions
/// for inline text runs and buttons.
pub fn enclosing_href(doc: &Document, node: NodeId) -> Option<String> {
    let mut current = Some(node);

    while let Some(id) = current {
        if let Some(e) = doc.node(id).as_element() {
            if e.name.is_html("a") {
                return e.attr("href").map(str::to_string);
            }
        }

        current = doc.node(id).parent();
    }

    None
}

/// Give every editable field an `id` (a synthetic `__mandarin-field-N` when it
/// has none) so layout hit-testing and the focus machinery can address it.
/// Returns the number of ids assigned.
pub fn ensure_field_ids(doc: &mut Document) -> usize {
    let mut next = 1;
    let mut assigned = 0;

    for node in elements(doc) {
        let needs_id = doc
            .node(node)
            .as_element()
            .is_some_and(|e| is_editable(e) && e.attr("id").is_none());

        if !needs_id {
            continue;
        }

        loop {
            let candidate = format!("__mandarin-field-{next}");
            next += 1;

            if find_by_id(doc, &candidate).is_none() {
                set_attr(doc, node, "id", &candidate);
                assigned += 1;
                break;
            }
        }
    }

    assigned
}

/// The byte offset of the `char_index`-th character in `text` (clamped to the
/// end) — the bridge between caret positions (characters) and string slices.
pub fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(html: &str) -> Document {
        argus_html::parse(html)
    }

    #[test]
    fn finds_elements_by_id() {
        let d = doc("<div><form><input id=\"q\" value=\"abc\"></form></div>");
        let node = find_by_id(&d, "q").expect("q found");
        assert!(is_editable_node(&d, node));
        assert_eq!(current_value(&d, node), "abc");
        assert!(find_by_id(&d, "missing").is_none());
    }

    #[test]
    fn editing_sets_the_value_attribute() {
        let mut d = doc("<form><input id=\"q\" placeholder=\"type\"></form>");
        let node = find_by_id(&d, "q").unwrap();
        set_value(&mut d, node, "rust");
        assert_eq!(current_value(&d, node), "rust");
        assert_eq!(
            d.node(node).as_element().unwrap().attr("value"),
            Some("rust")
        );
    }

    #[test]
    fn focus_marks_and_hides_placeholder() {
        let mut d = doc("<input id=\"a\" placeholder=\"hint\">");
        let node = find_by_id(&d, "a").unwrap();
        let field = focus(&mut d, node).expect("focused");
        let e = d.node(node).as_element().unwrap();
        assert!(e.attr("__argus_focus").is_some());
        assert_eq!(e.attr("placeholder"), None);
        blur(&mut d, &field);
        let e = d.node(node).as_element().unwrap();
        assert!(e.attr("__argus_focus").is_none());
        assert_eq!(e.attr("placeholder"), Some("hint"));
    }

    #[test]
    fn textarea_keeps_initial_text_as_value() {
        let mut d = doc("<textarea id=\"t\">hello\nworld</textarea>");
        let node = find_by_id(&d, "t").unwrap();
        assert_eq!(current_value(&d, node), "hello\nworld");
        focus(&mut d, node);
        set_value(&mut d, node, "");
        assert_eq!(current_value(&d, node), "");
    }

    #[test]
    fn checkbox_and_radio_toggle() {
        let mut d = doc(
            "<form><input type=\"checkbox\" id=\"c\"><input type=\"radio\" name=\"r\" id=\"r1\" checked><input type=\"radio\" name=\"r\" id=\"r2\"></form>",
        );
        let c = find_by_id(&d, "c").unwrap();
        let r1 = find_by_id(&d, "r1").unwrap();
        let r2 = find_by_id(&d, "r2").unwrap();
        assert!(toggle_control(&mut d, c));
        assert!(is_checked(&d, c));
        assert!(toggle_control(&mut d, r2));
        assert!(is_checked(&d, r2));
        assert!(!is_checked(&d, r1));
    }

    #[test]
    fn select_cycles_options() {
        let mut d = doc(
            "<select id=\"s\"><option>a</option><option selected>b</option><option>c</option></select>",
        );
        let s = find_by_id(&d, "s").unwrap();
        let options = select_options(&d, s);
        assert!(toggle_control(&mut d, s));
        assert!(has_attr(&d, options[2], "selected"));
        assert!(!has_attr(&d, options[1], "selected"));
        assert!(toggle_control(&mut d, s));
        assert!(has_attr(&d, options[0], "selected"));
    }

    #[test]
    fn details_toggle_by_index() {
        let mut d =
            doc("<details><summary>s</summary><p>body</p></details><details id=\"d2\"></details>");
        assert!(toggle_details(&mut d, 1));
        assert!(has_attr(&d, find_by_id(&d, "d2").unwrap(), "open"));
        assert!(!toggle_details(&mut d, 5));
    }

    #[test]
    fn byte_index_is_char_based() {
        assert_eq!(byte_index("Привет", 0), 0);
        assert_eq!(byte_index("Привет", 3), 6);
        assert_eq!(byte_index("Привет", 99), 12);
    }

    #[test]
    fn unlabeled_fields_get_synthetic_ids() {
        let mut d = doc(
            "<form><input name=\"q\" value=\"x\"><input id=\"named\"><textarea></textarea></form>",
        );
        assert_eq!(ensure_field_ids(&mut d), 2);

        let ids: Vec<String> = elements(&d)
            .into_iter()
            .filter_map(|n| {
                d.node(n)
                    .as_element()
                    .and_then(|e| e.attr("id"))
                    .map(str::to_string)
            })
            .collect();

        assert!(ids.contains(&"named".to_string()));
        assert_eq!(
            ids.iter()
                .filter(|id| id.starts_with("__mandarin-field-"))
                .count(),
            2
        );

        // Idempotent: nothing left to assign.
        assert_eq!(ensure_field_ids(&mut d), 0);
    }
}
