//! egui 0.38 emits a full tree each pass. eframe's web backend ignores it,
//! so consume it here and send only changed nodes to the external bridge.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, Toggled, TreeId};
use egui::{Context, Event, FullOutput, Plugin, RawInput};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "./a11y-bridge.js")]
extern "C" {
    fn connect(callback: JsValue);
    fn update(delta: &str);
}

#[derive(Default)]
pub struct Bridge {
    events: Arc<Mutex<Vec<Event>>>,
    previous: HashMap<NodeId, Node>,
    focus: Option<NodeId>,
    zoom: f32,
    pub lang: &'static str,
    sent_lang: &'static str,
    last: f64,
}

pub fn install(ctx: &Context) {
    ctx.enable_accesskit();
    let bridge = Bridge::default();
    let events = bridge.events.clone();
    ctx.add_plugin(bridge);
    let ctx = ctx.clone();
    let action = Closure::wrap(Box::new(move |id: u64, kind: String, value: String| {
        let (action, data) = match kind.as_str() {
            "click" => (Action::Click, None),
            "focus" => (Action::Focus, None),
            "input" => (Action::SetValue, Some(ActionData::Value(value.into()))),
            _ => return,
        };
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node: NodeId(id), data };
        events.lock().unwrap().push(Event::AccessKitActionRequest(request));
        ctx.request_repaint();
    }) as Box<dyn FnMut(u64, String, String)>);
    connect(action.into_js_value());
}

// JSON numbers cannot represent all egui ids. Keep them as strings until
// the action callback converts them to BigInt.
fn ids(nodes: &[NodeId]) -> Vec<String> {
    nodes.iter().map(|id| id.0.to_string()).collect()
}

#[derive(serde::Serialize)]
struct Widget<'a> {
    id: String,
    role: &'static str,
    children: Vec<String>,
    label: Option<&'a str>,
    value: Option<&'a str>,
    numeric: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    description: Option<&'a str>,
    labels: Vec<String>,
    descriptions: Vec<String>,
    controls: Vec<String>,
    rect: Option<[i32; 4]>,
    level: Option<usize>,
    disabled: bool,
    readonly: bool,
    invalid: bool,
    busy: bool,
    modal: bool,
    expanded: Option<bool>,
    selected: Option<bool>,
    toggled: Option<&'static str>,
}

fn widget(id: NodeId, n: &Node) -> Widget<'_> {
    let role = match n.role() {
        Role::Button | Role::DefaultButton | Role::DisclosureTriangle => "button",
        Role::CheckBox => "checkbox",
        Role::RadioButton => "radio",
        Role::RadioGroup => "radiogroup",
        Role::ComboBox => "combobox",
        Role::ListBox => "listbox",
        Role::ListBoxOption => "option",
        Role::Tab => "tab",
        Role::TabList => "tablist",
        Role::TabPanel => "tabpanel",
        Role::TextInput | Role::SearchInput => "textbox",
        Role::MultilineTextInput => "textarea",
        Role::PasswordInput => "password",
        Role::Image => "img",
        Role::Link => "link",
        Role::Label => "text",
        Role::Dialog if n.is_modal() => "dialog",
        Role::Heading => "heading",
        Role::Group => "group",
        Role::Region => "region",
        Role::Table => "table",
        Role::Row => "row",
        Role::ColumnHeader => "columnheader",
        Role::Cell => "cell",
        Role::Status => "status",
        Role::Alert => "alert",
        Role::Slider => "slider",
        Role::Menu => "menu",
        Role::MenuItem => "menuitem",
        _ => "",
    };
    Widget {
        id: id.0.to_string(),
        role,
        children: ids(n.children()),
        label: n.label(),
        value: n.value(),
        numeric: n.numeric_value(),
        min: n.min_numeric_value(),
        max: n.max_numeric_value(),
        description: n.description(),
        labels: ids(n.labelled_by()),
        descriptions: ids(n.described_by()),
        controls: ids(n.controls()),
        rect: n.bounds().map(|r| [r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0].map(|v| v.round() as i32)),
        level: n.level(),
        disabled: n.is_disabled(),
        readonly: n.is_read_only(),
        invalid: n.invalid().is_some(),
        busy: n.is_busy(),
        modal: n.is_modal(),
        expanded: n.is_expanded(),
        selected: n.is_selected(),
        toggled: n.toggled().map(|v| match v {
            Toggled::True => "true",
            Toggled::False => "false",
            Toggled::Mixed => "mixed",
        }),
    }
}

impl Plugin for Bridge {
    fn debug_name(&self) -> &'static str {
        "BikeCraft accessibility"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut queued = std::mem::take(&mut *self.events.lock().unwrap());
        for event in &queued {
            let Event::AccessKitActionRequest(ActionRequest {
                action: Action::SetValue,
                target_node,
                data: Some(ActionData::Value(value)),
                ..
            }) = event
            else {
                continue;
            };
            let Some(node) = self.previous.get(target_node) else { continue };
            if node.role() == Role::PasswordInput {
                continue;
            }
            let previous = node.value().unwrap_or_default();
            if value.as_ref() == previous {
                continue;
            }
            // These IDs came from egui's AccessKit tree. SetValue runs before
            // TextEdit takes its undo snapshot, so save the replaced text here.
            let id = unsafe { egui::Id::from_high_entropy_bits(target_node.0) };
            if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
                let mut undoer = state.undoer();
                undoer.add_undo(&(state.cursor.char_range().unwrap_or_default(), previous.to_owned()));
                state.set_undoer(undoer);
            }
        }
        input.events.append(&mut queued);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        let Some(tree) = output.platform_output.accesskit_update.take() else { return };
        let Some(info) = tree.tree else { return };
        let (time, dragging) = ctx.input(|i| (i.time, i.pointer.is_decidedly_dragging()));
        let same_focus = self.focus == Some(tree.focus);
        if dragging
            && same_focus
            && time - self.last < 0.1
            && tree.nodes.iter().all(|(id, n)| (id != &tree.focus && n.live().is_none()) || self.previous.get(id) == Some(n))
        {
            return;
        }

        let zoom = ctx.zoom_factor();
        let mut next = HashMap::with_capacity(tree.nodes.len());
        let mut changed = Vec::new();
        for (id, node) in tree.nodes {
            // TextEdit and Label already expose their complete value.
            if node.role() == Role::TextRun {
                continue;
            }
            if self.previous.get(&id) != Some(&node) {
                changed.push(id);
            }
            next.insert(id, node);
        }
        if changed.is_empty() && same_focus && self.sent_lang == self.lang && self.zoom == zoom {
            return;
        }
        let nodes: Vec<_> = changed.iter().map(|&id| widget(id, &next[&id])).collect();
        let delta = (info.root.0.to_string(), tree.focus.0.to_string(), self.lang, zoom, nodes);
        if let Ok(json) = serde_json::to_string(&delta) {
            update(&json);
            self.previous = next;
            self.last = time;
            self.focus = Some(tree.focus);
            self.sent_lang = self.lang;
            self.zoom = zoom;
        }
    }
}
