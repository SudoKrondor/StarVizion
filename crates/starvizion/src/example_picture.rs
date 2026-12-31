//! The picture on the card of something that has drawn nothing here yet, a template or what was imported: what it draws
//! with its Signals moved and an example of each event.

use starvizion_input::{SignalKind, SignalValue};
use starvizion_model::{
    Endpoint, Graph, Library, Port, Vizlet, WholeCortex, WholeVizlet, WindowPosition, WindowSize,
};

use crate::graph_editor::new_window;
use crate::new_vizlet_place::NEW_SIZE;
use crate::plugins::{Plugin, Plugins, Trial};
use crate::runtime::{Draws, Runtime};
use crate::signal_table::{SignalTable, TriedSignals};
use crate::synapse_step::Readings;
use crate::vizlet_picture::Picture;
use crate::{mixed_chat, twitch_chat, youtube_chat};

/// What `whole` draws, in a window of its size.
pub fn of_vizlet(whole: &WholeVizlet) -> Option<(Picture, WindowSize)> {
    let mut library = Library::default();
    library.load(whole.clone());
    let picture = drawn((&whole.vizlet, Draws::Layers), &library)?;
    Some((picture, whole.vizlet.window.size))
}

/// What goes out of `whole`, in a window of the size a new Vizlet has; `None` if that is nothing to draw.
pub fn of_cortex(whole: &WholeCortex) -> Option<(Picture, WindowSize)> {
    let size = WindowSize::new(NEW_SIZE.x, NEW_SIZE.y).expect("a new Vizlet has a size");
    let mut vizlet = Vizlet::new("", "", new_window(size, WindowPosition::default()));
    vizlet.graph = whole.graph().clone();
    let draws = (&vizlet, Draws::Cortex(whole.cortex().id()));
    let picture = drawn(draws, whole.parts())?;
    (!picture.layers.is_empty()).then_some((picture, size))
}

fn drawn((vizlet, draws): (&Vizlet, Draws), library: &Library) -> Option<Picture> {
    let tried = moved_signals(&vizlet.graph);
    let chats = (
        youtube_chat::examples(),
        twitch_chat::examples(),
        mixed_chat::examples(),
    );
    let (youtube, twitch, mixed) = (chats.0.plugin(), chats.1.plugin(), chats.2.plugin());
    let plugins: [&dyn Plugin; 3] = [&*youtube, &*twitch, &*mixed];
    let signals = SignalTable::default();
    let readings = Readings {
        signals: &signals,
        plugins: Plugins::new(&plugins),
        tried: Some(&tried),
    };
    let mut runtime = Runtime::default();
    runtime.preview_of((vizlet, draws), library, readings, 0.0, true);
    runtime.picture(vizlet.id()).cloned()
}

/// Every Signal in use on `graph` somewhere else than at rest, which says more on a card.
fn moved_signals(graph: &Graph) -> TriedSignals {
    let mut tried = TriedSignals::default();
    for node in graph.nodes() {
        for (kind, number) in graph.signals_in_use(node.id) {
            let port = Port::Signal(kind, number);
            let end = Endpoint {
                node: node.id,
                port,
            };
            let value = match kind {
                SignalKind::Axis if number.get() == 1 => SignalValue::Axis(0.45),
                SignalKind::Axis => SignalValue::Axis(-0.35),
                SignalKind::Button => SignalValue::Button(matches!(number.get(), 1 | 2 | 6)),
            };
            if let Some(signal) = graph.signal_at(end) {
                tried.hold(signal, value);
            }
        }
    }
    tried
}
