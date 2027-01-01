//! Try it in a Synapse's editor (Refactor 25c; plan 1.6): a slider or a button for each Signal on the
//! Synapse, the made-up events of its plugins, and Play again and Hide for its Kinesis. All of it reaches
//! the preview only: the devices' Signals, the plugins and the Vizlet's window go on as they are.
//! Nothing of it is saved.

use std::collections::BTreeMap;

use eframe::egui::{Button, RichText, ScrollArea, Slider, Ui};
use starvizion_input::SignalValue;
use starvizion_model::{Endpoint, Graph, Library, NodeId, NodeKind, Port, Signal, VizletId};
use starvizion_starcalc::Value;

use super::synapse_at;
use super::synapse_preview::Preview;
use crate::devices;
use crate::plugins::{Plugin, Plugins, Trial};
use crate::signal_table::{SignalTable, TriedSignals};
use crate::synapse_rows;
use crate::synapse_step::Readings;

/// What is being tried in one Synapse's tab.
#[derive(Default)]
pub struct TryIt {
    signals: TriedSignals,
    /// Each plugin an event was sent to, by its id. The preview reads it in place of the real one.
    plugins: BTreeMap<String, Box<dyn Trial>>,
}

/// How tall it gets before it scrolls.
const HEIGHT: f32 = 110.0;
/// The most it takes of what it shares with PREVIEW.
const MOST_OF_ROOM: f32 = 0.25;

impl TryIt {
    /// Runs `act` with what the preview reads: what is tried, and the rest as it is.
    pub fn read<R>(
        &self,
        signals: &SignalTable,
        plugins: Plugins,
        act: impl FnOnce(Readings) -> R,
    ) -> R {
        let tried: BTreeMap<&str, Box<dyn Plugin + '_>> = (self.plugins.iter())
            .map(|(id, trial)| (id.as_str(), trial.plugin()))
            .collect();
        let list: Vec<&dyn Plugin> = plugins
            .iter()
            .map(|real| match tried.get(real.description().id.as_str()) {
                Some(tried) => &**tried,
                None => real,
            })
            .collect();
        act(Readings {
            signals,
            plugins: Plugins::new(&list),
            tried: Some(&self.signals),
        })
    }

    /// Whether the button from `from` on `graph` is pressed, or held here, or the trigger from there is on.
    pub fn is_pressed(
        &self,
        (graph, from): (&Graph, Endpoint),
        (table, plugins): (&SignalTable, Plugins),
    ) -> bool {
        if let Some((node, item)) = graph.trigger_at(from) {
            return self.read(table, plugins, |readings| {
                readings.plugins.value(node, item) == Some(Value::Boolean(true))
            });
        }
        let Some(signal) = graph.signal_at(from) else {
            return false;
        };
        let port = devices::port_of(&signal.device, &graph.device_identities());
        let real = table.value((&signal.device, port), signal.kind, signal.number);
        self.signals.value(&signal).or(real) == Some(SignalValue::Button(true))
    }

    /// TRY IT, for the Synapse at `node`; nothing while it has nothing to try.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        (vizlet, graph, node): (VizletId, &Graph, NodeId),
        library: &Library,
        (table, plugins): (&SignalTable, Plugins),
        preview: &mut Preview,
    ) {
        let signals = signals_on(graph, node, library);
        let plugins = tried_plugins(graph, node, plugins);
        let has_kinesis = synapse_rows::kinesis_on(graph, node, library).is_some();
        if !has_kinesis {
            // WHY: with the Kinesis goes the button that brings the drawings back.
            preview.runtime_mut().hide(vizlet, false);
        }
        let is_trying = !self.signals.is_empty() || !self.plugins.is_empty();
        if signals.is_empty() && plugins.is_empty() && !has_kinesis && !is_trying {
            return;
        }
        let on_graph = graph.device_identities();
        let room = HEIGHT.min(ui.available_height() * MOST_OF_ROOM);
        let list = ScrollArea::vertical().max_height(room);
        list.id_salt("try_it").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("TRY IT").small().strong());
                if has_kinesis {
                    kinesis_buttons(ui, vizlet, preview);
                }
                for (name, signal) in signals {
                    let port = devices::port_of(&signal.device, &on_graph);
                    let real = table.value((&signal.device, port), signal.kind, signal.number);
                    self.signal(ui, &name, signal, real);
                }
                for plugin in plugins {
                    self.events(ui, plugin);
                }
                let back = Button::new("Back to real").small();
                let hint = "The preview reads the real Signals and plugins again";
                if is_trying && ui.add(back).on_hover_text(hint).clicked() {
                    self.signals.let_go();
                    self.plugins.clear();
                    // WHY: a Signal whose device was never there keeps its last value otherwise.
                    preview.start_again();
                    ui.ctx().request_repaint();
                }
            });
        });
    }

    /// The slider of an axis, or the button to hold for a button. It shows the `real` value until it is
    /// touched.
    fn signal(&mut self, ui: &mut Ui, name: &str, signal: Signal, real: Option<SignalValue>) {
        let now = self.signals.value(&signal);
        let is_tried = now.is_some();
        let label = |words: String| match is_tried {
            true => RichText::new(words).small().strong(),
            false => RichText::new(words).small(),
        };
        let held = match signal.kind {
            starvizion_input::SignalKind::Axis => {
                let mut value = match now.or(real) {
                    Some(SignalValue::Axis(value)) => value.clamp(-1.0, 1.0),
                    _ => 0.0,
                };
                ui.label(label(name.to_owned()));
                let slider = Slider::new(&mut value, -1.0..=1.0)
                    .custom_formatter(|value, _| format!("{value:+.2}"));
                let moved = ui.add(slider).changed();
                moved.then_some(SignalValue::Axis(value))
            }
            starvizion_input::SignalKind::Button => {
                let is_on = now.or(real) == Some(SignalValue::Button(true));
                let button = Button::new(label(format!("hold {name}"))).selected(is_on);
                let is_down = ui.add(button.small()).is_pointer_button_down_on();
                // WHY: let go, it stays off; the real button may be on.
                (is_down || is_tried).then_some(SignalValue::Button(is_down))
            }
        };
        if let Some(value) = held
            && now != Some(value)
        {
            self.signals.hold(signal, value);
            ui.ctx().request_repaint();
        }
    }

    /// The Try buttons of `plugin`, as its description has them.
    fn events(&mut self, ui: &mut Ui, plugin: &dyn Plugin) {
        let description = plugin.description();
        let tries = description.connection.iter().flat_map(|with| &with.tries);
        for button in tries {
            let clicked = ui.add(Button::new(&button.label).small()).clicked();
            if !clicked {
                continue;
            }
            if !self.plugins.contains_key(&description.id)
                && let Some(trial) = plugin.trial()
            {
                self.plugins.insert(description.id.clone(), trial);
            }
            if let Some(trial) = self.plugins.get_mut(&description.id) {
                trial.try_event(&button.id);
                ui.ctx().request_repaint();
            }
        }
    }
}

fn kinesis_buttons(ui: &mut Ui, vizlet: VizletId, preview: &mut Preview) {
    let runtime = preview.runtime_mut();
    let again = ui.add(Button::new("Play again").small());
    if (again.on_hover_text("Plays how the drawing arrives again")).clicked() {
        runtime.play_again(vizlet);
        ui.ctx().request_repaint();
    }
    let is_hidden = runtime.is_hidden(vizlet);
    let hide = ui.add(Button::new("Hide").small().selected(is_hidden));
    let hint = "Hides the drawing, to see how it leaves. Click again to bring it back";
    if hide.on_hover_text(hint).clicked() {
        runtime.hide(vizlet, !is_hidden);
        ui.ctx().request_repaint();
    }
}

/// The devices' Signals on the rows of the Synapse at `node`, each once, by its first name in
/// formulas.
fn signals_on(graph: &Graph, node: NodeId, library: &Library) -> Vec<(String, Signal)> {
    let mut signals: Vec<(String, Signal)> = Vec::new();
    let synapse = synapse_at(graph, library, node);
    for input in synapse.iter().flat_map(|synapse| synapse.inputs()) {
        let to = Endpoint {
            node,
            port: Port::Pin(input.id()),
        };
        let wire = graph.wires().iter().find(|wire| wire.to == to);
        let Some(signal) = wire.and_then(|wire| graph.signal_at(wire.from)) else {
            continue;
        };
        if !signals.iter().any(|(_, known)| *known == signal) {
            signals.push((input.name.clone(), signal));
        }
    }
    signals
}

/// The plugins plugged into the Synapse at `node`, or with a trigger on it, that have something to try, each once.
fn tried_plugins<'a>(graph: &Graph, node: NodeId, plugins: Plugins<'a>) -> Vec<&'a dyn Plugin> {
    let into = graph.wires().iter().filter(|wire| wire.to.node == node);
    let triggers = into.filter(|wire| graph.trigger_at(wire.from).is_some());
    let on = (graph.plugins_on(node)).chain(triggers.map(|wire| wire.from.node));
    let mut ids: Vec<&str> = Vec::new();
    for node in on {
        if let Some(NodeKind::Plugin(plugin)) = graph.node(node).map(|node| &node.kind)
            && !ids.contains(&plugin.plugin.as_str())
        {
            ids.push(&plugin.plugin);
        }
    }
    let on = ids.into_iter().filter_map(|id| plugins.get(id));
    on.filter(|plugin| plugin.trial().is_some()).collect()
}

#[cfg(test)]
mod tests {
    use starvizion_model::PluginNode;

    use super::*;
    use crate::youtube_chat::YouTubeChat;

    #[test]
    fn a_made_up_event_reaches_what_the_preview_reads_and_not_the_real_chat() {
        let real = YouTubeChat::for_tests();
        let youtube = real.plugin();
        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let node = PluginNode::new("youtube", "YouTube");
        let count = |plugins: Plugins| match plugins.value(&node, "chat.count") {
            Some(Value::Number(count)) => count,
            other => panic!("{other:?}"),
        };
        let table = SignalTable::default();
        let mut tried = TryIt::default();
        let previewed =
            |tried: &TryIt| tried.read(&table, plugins, |readings| count(readings.plugins));
        assert_eq!(previewed(&tried), 0.0);

        let mut trial = youtube.trial().unwrap();
        trial.try_event("chat");
        trial.try_event("chat");
        tried.plugins.insert("youtube".to_owned(), trial);
        assert_eq!(previewed(&tried), 2.0);
        assert_eq!(count(plugins), 0.0);

        tried.plugins.clear();
        assert_eq!(previewed(&tried), 0.0);
    }

    #[test]
    fn a_plugin_with_only_a_trigger_on_the_synapse_is_tried_and_lights_its_lamp() {
        let real = YouTubeChat::for_tests();
        let youtube = real.plugin();
        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let (mut graph, mut library) = (Graph::default(), Library::default());
        let mut synapse = starvizion_model::Synapse::new("Alert");
        let on = synapse.add_input("On", starvizion_model::ValueType::Boolean);
        let mut add = |kind, library: &Library| {
            let at = starvizion_model::GraphPosition::default();
            graph.add_node(kind, at, library).unwrap()
        };
        let node = NodeKind::Synapse(synapse.id());
        library.insert_synapse(synapse);
        let node = add(node, &library);
        let chat = crate::plugins::new_node(starvizion_youtube::description());
        let mut triggers = chat.triggers();
        let (id, _) = triggers.find(|(_, of)| *of == "superchat.showing").unwrap();
        let from = Endpoint {
            node: add(NodeKind::Plugin(chat.clone()), &library),
            port: Port::Trigger(id),
        };
        assert!(tried_plugins(&graph, node, plugins).is_empty());
        let port = Port::Pin(on);
        graph
            .connect(from, Endpoint { node, port }, &library)
            .unwrap();
        assert_eq!(tried_plugins(&graph, node, plugins).len(), 1);

        let table = SignalTable::default();
        let mut tried = TryIt::default();
        let is_lit = |tried: &TryIt| tried.is_pressed((&graph, from), (&table, plugins));
        assert!(!is_lit(&tried));
        let mut trial = youtube.trial().unwrap();
        trial.try_event("superchat");
        tried.plugins.insert("youtube".to_owned(), trial);
        assert!(is_lit(&tried));
    }
}
