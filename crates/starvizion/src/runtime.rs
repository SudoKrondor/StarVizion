//! Live evaluation: runs the graph of every Vizlet that is on, from Signals through Synapses to the
//! Engrams on its layers, and keeps what its window draws (`docs/signals-and-synapses.md`, When
//! things run; D22).
//!
//! Only what a change reaches is evaluated, in the graph's order. A Synapse that ticks (it reads
//! `time`, or calls `smooth()` or `rising()`) is evaluated once every frame. Plain data in and
//! out, so it is tested without a window or a controller.

use std::collections::{HashMap, HashSet};

use starvizion_model::{
    Analysis, CaptureBackground, CortexId, DeviceIdentity, Endpoint, Engram, Glia, Graph, Kinesis,
    Library, NodeId, NodeKind, PinId, PluginNode, Port, Synapse, Vizlet, VizletId, WayOut,
    WindowSize, Wire,
};
use starvizion_starcalc::{Clock, VizletSize};

use crate::devices;
use crate::effects::Player;
use crate::engram_formulas;
use crate::plugins::{self, EventNow, Plugins};
use crate::problems::InGraph;
use crate::synapse_area::PlacedArea;
use crate::synapse_rows::{self, plugged_on};
use crate::synapse_step::{CanvasNow, EngramSource, InputSource, LineNow, Readings, RowNow, Step};
use crate::vizlet_picture::{self, DrawnEngram, Picture};
use crate::when_pressed;

#[derive(Debug, Default)]
pub struct Runtime {
    programs: HashMap<VizletId, Program>,
    /// The library changed since the programs were built.
    stale: bool,
    /// How often the library changed.
    revision: u64,
}

/// What of a Vizlet's graph a program draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draws {
    /// What is plugged into the Vizlet, as its window does.
    Layers,
    /// What the Synapse at this node gives, whether the Vizlet shows it or not.
    Synapse(NodeId),
    /// The drawings that go out of this Cortex, and those in it that are plugged in nowhere.
    Cortex(CortexId),
}

/// Something in a Vizlet that is on that needs fixing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub vizlet: String,
    /// The Synapse or Engram it is in; `None` if it is the whole graph.
    pub node: Option<String>,
    pub message: String,
    /// Where "Show in graph" goes; `None` if there is nothing to open.
    pub place: Option<InGraph>,
}

/// One Vizlet that is on, ready to run.
#[derive(Debug)]
struct Program {
    built_from: Sources,
    /// The Synapse nodes in evaluation order.
    steps: Vec<Step>,
    /// The node of each step.
    nodes: Vec<NodeId>,
    /// The Engrams the Vizlet shows, back to front.
    layers: Vec<EngramSource>,
    /// What plays the Audios on the Synapses.
    cues: Vec<Cue>,
    /// The event of each cue's trigger when [`Runtime::sounds_due`] last looked.
    heard: HashMap<Endpoint, EventNow>,
    /// What is wrong with the Engrams' own formulas: the node, its Engram's name and the message.
    engram_problems: Vec<(NodeId, String, String)>,
    size: VizletSize,
    /// When the window was switched on, on the caller's clock: StarCalc's `time` counts from here.
    started: f64,
    last_tick: Option<f64>,
    picture: Option<Picture>,
    /// What the drawings with a Kinesis's effects have done so far.
    player: Player,
    /// A drawing is still arriving or leaving, or an animation moves it, so the window is drawn every
    /// frame.
    moving: bool,
    /// Every drawing is hidden, to try how it leaves ([`Runtime::hide`]).
    hidden: bool,
    /// Why the graph cannot be run at all.
    broken: Option<String>,
}

/// A trigger on WHEN PRESSED of a Synapse with Audios, which it plays (D105).
#[derive(Debug)]
struct Cue {
    step: usize,
    from: Endpoint,
    plugin: PluginNode,
    item: String,
}

/// Everything a program was built from. A change to anything else, such as where a node sits or
/// the window is, does not rebuild it.
#[derive(Debug, PartialEq)]
struct Sources {
    draws: Draws,
    nodes: Vec<(NodeId, Item)>,
    /// Those of a device from the Signal that does the job now, so a changed match is seen.
    wires: Vec<Wire>,
    layers: Vec<NodeId>,
    size: WindowSize,
    capture: (bool, CaptureBackground),
}

/// What a node refers to, as it is in the library; `None` if it is not there.
#[derive(Debug, PartialEq)]
enum Item {
    Device(DeviceIdentity),
    Plugin(PluginNode),
    Synapse(Option<Synapse>),
    Engram(Option<Engram>),
    Kinesis(Option<Kinesis>),
    Glia(Option<Glia>),
}

impl Runtime {
    /// Something in the library was edited: the next [`Runtime::update`] rebuilds what it touched.
    pub fn library_changed(&mut self) {
        self.stale = true;
        self.revision += 1;
    }

    /// Goes up with every [`Runtime::library_changed`], so a preview sees that it has to follow.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Brings every Vizlet in `shown` up to date and forgets the others. `now` is in seconds.
    /// Ticking Synapses run only on a `tick`, which is given once per frame: a `rising()` is true
    /// for exactly one of them. Returns how many Synapses were evaluated.
    pub fn update(
        &mut self,
        shown: &[VizletId],
        library: &Library,
        readings: Readings,
        now: f64,
        tick: bool,
    ) -> u32 {
        self.programs
            .retain(|id, _| shown.contains(id) && library.vizlet(*id).is_some());
        let mut evaluations = 0;
        for &id in shown {
            let Some(vizlet) = library.vizlet(id) else {
                continue;
            };
            evaluations += self.run((vizlet, Draws::Layers), library, readings, now, tick);
        }
        self.stale = false;
        evaluations
    }

    /// Brings up to date what the Synapse at `node` of `vizlet` gives, for its editor's preview, and
    /// evaluates only the Synapses that reach it. `vizlet` need not be shown, and may have another
    /// window than the one in the library. As [`Runtime::update`] otherwise.
    ///
    /// WHY: a preview has a `Runtime` of its own, so what `smooth()`, `rising()` and the effects
    /// remember there is apart from the Vizlet's window.
    pub fn preview(
        &mut self,
        (vizlet, node): (&Vizlet, NodeId),
        library: &Library,
        readings: Readings,
        now: f64,
        tick: bool,
    ) -> u32 {
        self.preview_of((vizlet, Draws::Synapse(node)), library, readings, now, tick)
    }

    /// As [`Runtime::preview`], for what `draws` says of `vizlet`, whose graph need not be the one in the library
    /// either.
    pub fn preview_of(
        &mut self,
        (vizlet, draws): (&Vizlet, Draws),
        library: &Library,
        readings: Readings,
        now: f64,
        tick: bool,
    ) -> u32 {
        let evaluations = self.run((vizlet, draws), library, readings, now, tick);
        self.stale = false;
        evaluations
    }

    /// Builds the program of `vizlet` again if it has to be, and runs it.
    fn run(
        &mut self,
        (vizlet, draws): (&Vizlet, Draws),
        library: &Library,
        readings: Readings,
        now: f64,
        tick: bool,
    ) -> u32 {
        let id = vizlet.id();
        if self.stale || !self.programs.contains_key(&id) {
            let previous = self.programs.remove(&id);
            let from = (library, readings.plugins);
            let program = Program::rebuild(previous, (vizlet, draws), from, now);
            self.programs.insert(id, program);
        }
        let program = self.programs.get_mut(&id).expect("built just above");
        program.run(vizlet, readings, now, tick)
    }

    /// The Audios that an event which came since this was last asked plays now, each with its Vizlet and as its
    /// Synapse leaves it. An event that was on already when a Vizlet was switched on, or its trigger wired in, plays
    /// nothing.
    ///
    /// WHY: asked for, and only by the app for the Vizlets' windows, so a preview is silent.
    pub fn sounds_due(&mut self, plugins: Plugins) -> Vec<(VizletId, Engram)> {
        let mut due = Vec::new();
        for (&id, program) in &mut self.programs {
            let mut sounds: Vec<&Engram> = Vec::new();
            let mut events = Vec::with_capacity(program.cues.len());
            for cue in &program.cues {
                let Some(now) = plugins.event(&cue.plugin, &cue.item) else {
                    continue;
                };
                let before = program.heard.get(&cue.from).copied();
                events.push((cue.from, now.after(before)));
                if before.is_some_and(|before| now.is_new_since(before)) {
                    sounds.extend(program.steps[cue.step].sounds());
                }
            }
            // WHY: only now, as one trigger can be on several Synapses.
            program.heard.extend(events);
            let mut played = HashSet::new();
            sounds.retain(|sound| played.insert(sound.id()));
            due.extend(sounds.into_iter().map(|sound| (id, sound.clone())));
        }
        due
    }

    /// Whether a Vizlet that is on needs evaluating every frame: a Synapse ticks, or reads a plugin's
    /// item that is changing with time (an age counting, a Showing still on), or a Kinesis's effect
    /// is still bringing a drawing in or moving it.
    pub fn ticks(&self, plugins: Plugins) -> bool {
        self.programs.values().any(|program| {
            let mut steps = program.steps.iter();
            program.moving || steps.any(|step| step.ticks() || step.waits_on_time(plugins))
        })
    }

    /// The window of the Vizlet `id` has, or no longer has, a line of text too long for its room: it
    /// goes by until it has not (Scroll long lines, D69). Only the window knows how long words are.
    pub fn lines_go_by(&mut self, id: VizletId, long_lines: bool) {
        if let Some(program) = self.programs.get_mut(&id) {
            program.player.lines_go_by(long_lines);
        }
    }

    /// Plays what the drawings of the Vizlet `id` do as they appear again, from the next update on.
    pub fn play_again(&mut self, id: VizletId) {
        self.hide(id, false);
        if let Some(program) = self.programs.get_mut(&id) {
            program.player = Player::default();
        }
    }

    /// Hides every drawing of the Vizlet `id`, which leaves as its Kinesis says, or brings them back.
    pub fn hide(&mut self, id: VizletId, hidden: bool) {
        if let Some(program) = self.programs.get_mut(&id)
            && program.hidden != hidden
        {
            program.hidden = hidden;
            // WHY: worked out again, as a hidden picture does not have how it was.
            program.picture = None;
        }
    }

    pub fn is_hidden(&self, id: VizletId) -> bool {
        self.programs.get(&id).is_some_and(|program| program.hidden)
    }

    /// What the window of a Vizlet that is on draws, as of the last update.
    pub fn picture(&self, id: VizletId) -> Option<&Picture> {
        self.programs.get(&id)?.picture.as_ref()
    }

    /// What the Canvas row of the Synapse at `node` in the Vizlet `id` gives, as of the last
    /// update; `None` while the Vizlet is not shown, or that Synapse changes no Text canvas.
    pub fn canvas(&self, id: VizletId, node: NodeId) -> Option<CanvasNow> {
        self.step(id, node)?.canvas()
    }

    /// What the row driving `field` of the Synapse at `node` in the Vizlet `id` gives, as of the last
    /// update ([`Step::row`]).
    pub fn row(&self, id: VizletId, node: NodeId, field: &str) -> Option<RowNow<'_>> {
        self.step(id, node)?.row(field)
    }

    /// The part of the Vizlet `id` that the Synapse at `node` draws in, as of the last update.
    pub fn area(&self, id: VizletId, node: NodeId) -> Option<PlacedArea> {
        Some(self.step(id, node)?.area())
    }

    /// What the Variable `name` of the Synapse at `node` in the Vizlet `id` gave at the last update
    /// ([`Step::variable`]).
    pub fn variable(&self, id: VizletId, node: NodeId, name: &str) -> Option<LineNow<'_>> {
        self.step(id, node)?.variable(name)
    }

    /// What a line of the Multiplier box of that Synapse gave the first copy ([`Step::copy_line`]).
    pub fn copy_line(&self, id: VizletId, node: NodeId, line: usize) -> Option<LineNow<'_>> {
        self.step(id, node)?.copy_line(line)
    }

    /// The Engrams a Vizlet that is on draws, back to front, as of the last update.
    pub fn drawn(&self, id: VizletId) -> impl Iterator<Item = &DrawnEngram> {
        let program = self.programs.get(&id).into_iter();
        program.flat_map(|program| {
            let layers = program.layers.iter();
            layers.map(|layer| layer.engram(&program.steps))
        })
    }

    /// The copies the Synapse at `node` in the Vizlet `id` draws, as of the last update ([`Step::copies`]).
    pub fn copies(
        &self,
        id: VizletId,
        node: NodeId,
    ) -> impl Iterator<Item = (&str, usize, &DrawnEngram)> {
        self.step(id, node).into_iter().flat_map(Step::copies)
    }

    /// Why a line of the Multiplier box of the Synapse at `node` in the Vizlet `id` failed at the
    /// last update, if one did; `None` while the Vizlet is not shown.
    pub fn copies_failure(&self, id: VizletId, node: NodeId) -> Option<String> {
        self.step(id, node)?.copies_failures().into_iter().next()
    }

    fn step(&self, id: VizletId, node: NodeId) -> Option<&Step> {
        let program = self.programs.get(&id)?;
        Some(&program.steps[program.step_of(node)?])
    }

    /// What needs fixing in the Vizlets that are on, by Vizlet name.
    pub fn problems(&self, library: &Library) -> Vec<Problem> {
        let mut programs: Vec<(&str, VizletId, &Program)> = self
            .programs
            .iter()
            .filter_map(|(&id, program)| Some((library.vizlet(id)?.name.as_str(), id, program)))
            .collect();
        // WHY: the programs are in no particular order, which would shuffle the list every time;
        // the id keeps two Vizlets of one name apart.
        programs.sort_by_cached_key(|(name, id, _)| ((*name).to_owned(), id.to_string()));
        let mut problems = Vec::new();
        for (vizlet, id, program) in programs {
            let problem = |at: Option<(&str, NodeId)>, message: String| Problem {
                vizlet: vizlet.to_owned(),
                node: at.map(|(name, _)| name.to_owned()),
                message,
                place: Some(InGraph {
                    vizlet: id,
                    node: at.map(|(_, node)| node),
                }),
            };
            if let Some(message) = &program.broken {
                problems.push(problem(None, message.clone()));
            }
            for (node, engram, message) in &program.engram_problems {
                problems.push(problem(Some((engram, *node)), message.clone()));
            }
            for (step, &node) in program.steps.iter().zip(&program.nodes) {
                let messages = step.problems().into_iter();
                let place = Some((step.synapse().name.as_str(), node));
                problems.extend(messages.map(|message| problem(place, message)));
                for (engram, message) in step.engram_failures() {
                    // WHY: one that fails without a Signal too is listed on its Engram above.
                    let mut listed = program.engram_problems.iter();
                    if listed.any(|(_, name, known)| name == engram && *known == message) {
                        continue;
                    }
                    let failed = problem(place, format!("{engram}, {message}"));
                    // WHY: every copy of an Engram may fail alike; it is said once.
                    if !problems.contains(&failed) {
                        problems.push(failed);
                    }
                }
            }
        }
        problems
    }
}

impl Program {
    /// The program for `vizlet` as it is now: `previous` if nothing it runs changed, else a new
    /// one that keeps its clock and what its unchanged Synapses remember.
    fn rebuild(
        previous: Option<Program>,
        (vizlet, draws): (&Vizlet, Draws),
        (library, plugins): (&Library, Plugins),
        now: f64,
    ) -> Program {
        let sources = Sources::of((vizlet, draws), library);
        let mut old_steps = HashMap::new();
        let (mut started, mut last_tick) = (now, None);
        let (mut player, mut hidden) = (Player::default(), false);
        let mut heard = HashMap::new();
        if let Some(previous) = previous {
            if previous.built_from == sources {
                return previous;
            }
            (started, last_tick) = (previous.started, previous.last_tick);
            // WHY: what has arrived stays there, so changing the graph does not play it again.
            player = previous.player;
            hidden = previous.hidden;
            heard = previous.heard;
            old_steps.extend(previous.nodes.into_iter().zip(previous.steps));
        }
        let mut program = Program {
            built_from: sources,
            steps: Vec::new(),
            nodes: Vec::new(),
            layers: Vec::new(),
            cues: Vec::new(),
            heard,
            engram_problems: Vec::new(),
            size: synapse_rows::vizlet_size(vizlet.window.size),
            started,
            last_tick,
            picture: None,
            player,
            moving: false,
            hidden,
            broken: None,
        };
        match vizlet.graph.analyse(library) {
            Ok(analysis) => {
                program.build((vizlet, draws), &analysis, (library, plugins), old_steps);
                program.cues = program.find_cues(&vizlet.graph);
                let cues = &program.cues;
                (program.heard).retain(|from, _| cues.iter().any(|cue| cue.from == *from));
            }
            // WHY: wires are checked as they are added, so only a hand-edited file gets here; the
            // window stays open, empty, and Problems says why.
            Err(error) => {
                tracing::warn!(vizlet = %vizlet.name, %error, "this Vizlet cannot be run");
                program.broken = Some(error.to_string());
            }
        }
        program
    }

    fn build(
        &mut self,
        (vizlet, draws): (&Vizlet, Draws),
        analysis: &Analysis,
        (library, plugins): (&Library, Plugins),
        mut old_steps: HashMap<NodeId, Step>,
    ) {
        let graph = &vizlet.graph;
        let on_graph = graph.device_identities();
        let reaching = match draws {
            Draws::Layers => None,
            Draws::Synapse(node) => Some(feeding(graph, node)),
            Draws::Cortex(cortex) => {
                let out = drawings_out(graph, cortex, library).into_iter();
                Some(out.flat_map(|from| feeding(graph, from.node)).collect())
            }
        };
        for &node in analysis.evaluation_order() {
            if (reaching.as_ref()).is_some_and(|reaching| !reaching.contains(&node)) {
                continue;
            }
            if let Some(NodeKind::Engram(id)) = graph.node(node).map(|node| &node.kind)
                && let Some(engram) = library.engram(*id)
            {
                let found = engram_formulas::problems(engram).into_iter();
                let found = found.map(|problem| (node, engram.name.clone(), problem));
                self.engram_problems.extend(found);
            }
            let Some(NodeKind::Synapse(id)) = graph.node(node).map(|node| &node.kind) else {
                continue;
            };
            let Some(synapse) = library.synapse(*id) else {
                continue;
            };
            let inputs = synapse
                .inputs()
                .iter()
                .map(|input| input_source(graph, &on_graph, (node, input.id())))
                .collect();
            let incoming = synapse
                .objects()
                .iter()
                .filter_map(|&pin| wired_into(graph, node, Port::Pin(pin)))
                .flat_map(|from| self.engrams_from(graph, from, library))
                .collect();
            let old = old_steps.remove(&node);
            let read = plugins::read_by(graph, node, plugins);
            let on_synapse = (synapse, plugged_on(graph, node, library), read);
            let step = Step::new(on_synapse, inputs, incoming, &self.steps, old);
            self.steps.push(step);
            self.nodes.push(node);
        }
        let port = Port::Fixed;
        let only = match draws {
            Draws::Layers => None,
            Draws::Synapse(node) => Some(vec![Endpoint { node, port }]),
            Draws::Cortex(cortex) => Some(drawings_out(graph, cortex, library)),
        };
        if let Some(outputs) = only {
            let engrams: Vec<EngramSource> = (outputs.into_iter())
                .flat_map(|from| self.engrams_from(graph, from, library))
                .collect();
            self.layers.extend(engrams.into_iter().rev());
            return;
        }
        // WHY: the layers and the Engrams in each are listed top first; drawing goes bottom first.
        for &node in graph.layers().iter().rev() {
            let engrams = self.engrams_from(graph, Endpoint { node, port }, library);
            self.layers.extend(engrams.into_iter().rev());
        }
    }

    /// The triggers on WHEN PRESSED of each Synapse with Audios, also of one the Vizlet does not show: a sound alone
    /// has nothing to draw.
    fn find_cues(&self, graph: &Graph) -> Vec<Cue> {
        let mut cues = Vec::new();
        for (step, (synapse, &node)) in self.steps.iter().zip(&self.nodes).enumerate() {
            if synapse.sounds().next().is_none() {
                continue;
            }
            let buttons = when_pressed::buttons_on(synapse.synapse());
            let wired = buttons.filter_map(|button| {
                let from = wired_into(graph, node, Port::Pin(button.id()))?;
                let (plugin, item) = graph.trigger_at(from)?;
                Some(Cue {
                    step,
                    from,
                    plugin: plugin.clone(),
                    item: item.to_owned(),
                })
            });
            cues.extend(wired);
        }
        cues
    }

    /// The Engrams the output `from` sends, top first: one from an Engram node, or all those a
    /// Synapse draws.
    fn engrams_from(&self, graph: &Graph, from: Endpoint, library: &Library) -> Vec<EngramSource> {
        match graph.node(from.node).map(|node| &node.kind) {
            Some(NodeKind::Engram(id)) => library
                .engram(*id)
                .map(engram_formulas::resolved)
                .map(|engram| EngramSource::Stored(Box::new(DrawnEngram::stored(engram))))
                .into_iter()
                .collect(),
            Some(NodeKind::Synapse(_)) if from.port == Port::Fixed => {
                let Some(step) = self.step_of(from.node) else {
                    return Vec::new();
                };
                (0..self.steps[step].engram_count())
                    .map(|engram| EngramSource::Step { step, engram })
                    .collect()
            }
            Some(_) | None => Vec::new(),
        }
    }

    fn step_of(&self, node: NodeId) -> Option<usize> {
        self.nodes.iter().position(|&step| step == node)
    }

    /// Evaluates what changed, and works the picture out again if that reached a layer. Returns
    /// how many Synapses were evaluated.
    fn run(&mut self, vizlet: &Vizlet, readings: Readings, now: f64, tick: bool) -> u32 {
        let clock = Clock {
            time: now - self.started,
            // WHY: only a tick moves `last_tick` on. Time that passed at another run would be counted
            // again at the next tick, and `spin()` would add it up twice.
            delta_time: match self.last_tick {
                Some(last) if tick => now - last,
                _ => 0.0,
            },
        };
        if tick {
            self.last_tick = Some(now);
        }
        let mut evaluations = 0;
        for index in 0..self.steps.len() {
            let (done, rest) = self.steps.split_at_mut(index);
            evaluations += u32::from(rest[0].run(done, readings, self.size, clock, tick));
        }
        let steps = &self.steps;
        if self.picture.is_none() || self.layers.iter().any(|layer| layer.changed(steps)) {
            let engrams = self.layers.iter().map(|layer| layer.engram(steps));
            let mut picture = vizlet_picture::picture(vizlet, engrams);
            if self.hidden {
                picture.hide();
            }
            self.picture = Some(picture);
        }
        if let Some(picture) = &mut self.picture {
            self.moving = self.player.play(picture, now);
        }
        evaluations
    }
}

impl Sources {
    fn of((vizlet, draws): (&Vizlet, Draws), library: &Library) -> Sources {
        let graph = &vizlet.graph;
        let item = |kind: &NodeKind| match kind {
            // WHY: only which device it is. What its node shows changes nothing drawn.
            NodeKind::Device(node) => Item::Device(node.device.clone()),
            NodeKind::Plugin(plugin) => Item::Plugin(plugin.clone()),
            NodeKind::Synapse(id) => Item::Synapse(library.synapse(*id).cloned()),
            NodeKind::Engram(id) => Item::Engram(library.engram(*id).cloned()),
            NodeKind::Kinesis(id) => Item::Kinesis(library.kinesis(*id).cloned()),
            NodeKind::Glia(id) => Item::Glia(library.glia(*id).cloned()),
        };
        let window = &vizlet.window;
        Sources {
            draws,
            nodes: graph
                .nodes()
                .iter()
                .map(|node| (node.id, item(&node.kind)))
                .collect(),
            wires: (graph.wires().iter())
                .map(|wire| Wire {
                    from: graph.current(wire.from),
                    ..*wire
                })
                .collect(),
            layers: graph.layers().to_vec(),
            size: window.size,
            capture: (window.capture_window, window.capture_background),
        }
    }
}

/// `node` and every node whose output reaches it.
fn feeding(graph: &Graph, node: NodeId) -> HashSet<NodeId> {
    let mut reaching = HashSet::from([node]);
    let mut to_look_at = vec![node];
    while let Some(node) = to_look_at.pop() {
        for wire in graph.wires().iter().filter(|wire| wire.to.node == node) {
            if reaching.insert(wire.from.node) {
                to_look_at.push(wire.from.node);
            }
        }
    }
    reaching
}

/// The outputs that give a drawing out of the Cortex `cortex`, each once, the one in front first: in the order the
/// Vizlet's layers draw them, then those that no layer draws itself.
fn drawings_out(graph: &Graph, cortex: CortexId, library: &Library) -> Vec<Endpoint> {
    let ways = (graph.cortex(cortex)).map_or_else(Vec::new, |c| graph.ways_out(c, library));
    let out: Vec<Endpoint> = (ways.into_iter().map(WayOut::from))
        .filter(|from| from.port == Port::Fixed)
        .collect();
    let port = Port::Fixed;
    let on_layers = graph.layers().iter().map(|&node| Endpoint { node, port });
    let drawn = on_layers.filter(|from| out.contains(from));
    let mut seen = HashSet::new();
    (drawn.chain(out.iter().copied()))
        .filter(|&from| seen.insert(from))
        .collect()
}

/// What is wired into the value input `pin` of `node`.
fn input_source(
    graph: &Graph,
    on_graph: &[DeviceIdentity],
    (node, pin): (NodeId, PinId),
) -> InputSource {
    let Some(from) = wired_into(graph, node, Port::Pin(pin)) else {
        return InputSource::Default;
    };
    match graph.node(from.node).map(|node| &node.kind) {
        Some(NodeKind::Device(_)) => match graph.signal_at(from) {
            Some(signal) => {
                let port = devices::port_of(&signal.device, on_graph);
                InputSource::Signal(signal, port)
            }
            None => InputSource::AtRest,
        },
        Some(NodeKind::Plugin(_)) => match graph.trigger_at(from) {
            Some((plugin, item)) => InputSource::Plugin {
                node: plugin.clone(),
                item: item.to_owned(),
            },
            // WHY: a plugin's other items are read by name.
            None => InputSource::Default,
        },
        // WHY: only a drawing comes out of a Synapse.
        Some(
            NodeKind::Engram(_) | NodeKind::Kinesis(_) | NodeKind::Glia(_) | NodeKind::Synapse(_),
        )
        | None => InputSource::Default,
    }
}

fn wired_into(graph: &Graph, node: NodeId, port: Port) -> Option<Endpoint> {
    let to = Endpoint { node, port };
    let wire = graph.wires().iter().find(|wire| wire.to == to)?;
    Some(wire.from)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use crate::vizlet_picture::{Soft, SoftEffects};
    use eframe::egui::{Color32, Pos2, Rect, Vec2};
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent, SignalId, SignalKind, SignalValue};
    use starvizion_model::{
        Anchor, Area, BlendMode, DeviceNode, FIELD_GRADIENT, GradientOver, GradientProperty,
        GraphPosition, KINESIS_PROPERTIES, Length, Look, Preset, Rgba, SettingValue, StopAt, Units,
        ValueType, WindowPosition, WindowSettings, glia_properties,
    };
    use starvizion_render::{Paint, Primitive, Shadow};
    use starvizion_youtube::{ChatFeed, ChatMessage, SuperChat};

    use starvizion_starcalc::Value;

    use super::*;
    use crate::plugins::tests::Weather;
    use crate::plugins::{Plugin, YouTube};
    use crate::signal_table::SignalTable;
    use crate::synapse_rows::kinesis_on;
    use crate::when_pressed;

    fn device() -> DeviceIdentity {
        DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/a")
    }

    /// A Vizlet with a 300 × 200 window being built and run, with a two-axis stick.
    struct Bench {
        vizlet: Vizlet,
        library: Library,
        signals: SignalTable,
        /// The YouTube chat, on the bench's clock.
        feed: ChatFeed,
        /// A made-up plugin beside YouTube.
        weather: Weather,
        runtime: Runtime,
        now: f64,
    }

    impl Bench {
        fn new() -> Bench {
            let window = WindowSettings {
                size: WindowSize::new(300.0, 200.0).unwrap(),
                position: WindowPosition::default(),
                always_on_top: true,
                click_through: false,
                locked: false,
                overlay: true,
                capture_window: false,
                capture_background: CaptureBackground::Transparent,
                open_at_start: false,
                outline: false,
                transition: starvizion_model::Transition::default(),
            };
            let mut signals = SignalTable::default();
            signals.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(1),
                name: "Stick".to_owned(),
                identity: device(),
                axes: vec![0.0, 0.0],
                buttons: vec![false; 4],
            }));
            Bench {
                vizlet: Vizlet::new("Test", "", window),
                library: Library::default(),
                signals,
                feed: ChatFeed::default(),
                weather: Weather::new(),
                runtime: Runtime::default(),
                now: 10.0,
            }
        }

        fn add(&mut self, kind: NodeKind) -> NodeId {
            let graph = &mut self.vizlet.graph;
            graph
                .add_node(kind, GraphPosition::default(), &self.library)
                .unwrap()
        }

        fn circle(&mut self, radius: f64) -> NodeId {
            let preset = Preset::named("Circle").unwrap();
            let mut engram = Engram::new("Dot", preset, Look::solid(Rgba::WHITE));
            for setting in engram.settings_mut() {
                setting.set(SettingValue::Number(radius * 2.0)).unwrap();
            }
            let id = engram.id();
            self.library.insert_engram(engram);
            self.add(NodeKind::Engram(id))
        }

        fn audio(&mut self, name: &str) -> NodeId {
            let preset = Preset::named("Audio").unwrap();
            let engram = Engram::new(name, preset, Look::solid(Rgba::WHITE));
            let id = engram.id();
            self.library.insert_engram(engram);
            self.add(NodeKind::Engram(id))
        }

        /// The Audios due after one more frame.
        fn sounds(&mut self) -> Vec<Engram> {
            self.frame();
            let youtube = YouTube {
                feed: &self.feed,
                now: self.now,
            };
            let list: [&dyn Plugin; 2] = [&youtube, &self.weather];
            let due = self.runtime.sounds_due(Plugins::new(&list)).into_iter();
            due.map(|(_, sound)| sound).collect()
        }

        /// What those are called.
        fn heard(&mut self) -> Vec<String> {
            let sounds = self.sounds().into_iter();
            sounds.map(|sound| sound.name).collect()
        }

        /// Switches In Synapse on for `property` of the Engram at `node`.
        fn switch_on(&mut self, node: NodeId, property: &str) {
            let NodeKind::Engram(id) = self.vizlet.graph.node(node).unwrap().kind else {
                panic!("not an Engram");
            };
            let mut engram = self.library.engram(id).unwrap().clone();
            engram.set_in_synapse(property, true);
            self.library.insert_engram(engram);
            self.runtime.library_changed();
        }

        fn synapse(&mut self, synapse: &Synapse) -> NodeId {
            self.library.insert_synapse(synapse.clone());
            let node = self.add(NodeKind::Synapse(synapse.id()));
            let drives = |name: &&str| synapse.slots.formula(name).is_some();
            let driven: Vec<&str> = KINESIS_PROPERTIES.into_iter().filter(drives).collect();
            if !driven.is_empty() {
                self.kinesis(node, |kinesis| {
                    for name in driven {
                        kinesis.set_in_synapse(name, true);
                    }
                });
            }
            let mut driven: Vec<&str> = glia_properties().filter(drives).collect();
            let mut slots = synapse.slots.settings.iter();
            if slots.any(|slot| GradientProperty::named(&slot.name).is_some()) {
                driven.push(FIELD_GRADIENT);
            }
            if !driven.is_empty() {
                self.glia(node, |glia| {
                    for name in driven {
                        glia.set_in_synapse(name, true);
                    }
                });
            }
            node
        }

        /// Plugs a new Glia, edited by `edit`, into the Synapse at `synapse`.
        fn glia(&mut self, synapse: NodeId, edit: impl FnOnce(&mut Glia)) -> NodeId {
            let mut glia = Glia::new("Look");
            edit(&mut glia);
            let kind = NodeKind::Glia(glia.id());
            self.library.insert_glia(glia);
            let node = self.add(kind);
            self.wire((node, Port::Fixed), (synapse, Port::Glia));
            node
        }

        /// The drop shadow of each drawing, back to front.
        fn shadows(&self) -> Vec<Option<Shadow>> {
            let picture = self.runtime.picture(self.vizlet.id()).unwrap();
            picture.layers.iter().map(|layer| layer.shadow).collect()
        }

        /// The runs of drawings that glow, back to front: which, how strong, how far and in what colour.
        fn glows(&self) -> Vec<(std::ops::Range<usize>, f32, f32, Option<Rgba>)> {
            let picture = self.runtime.picture(self.vizlet.id()).unwrap();
            let glows = picture.soft.iter().filter_map(|(run, soft)| {
                let glow = soft.glow?;
                Some((run.clone(), glow.amount, glow.size, glow.colour))
            });
            glows.collect()
        }

        /// How solid each drawing is, back to front.
        fn opacities(&self) -> Vec<f32> {
            let picture = self.runtime.picture(self.vizlet.id()).unwrap();
            picture.layers.iter().map(|layer| layer.opacity).collect()
        }

        /// Plugs a new Kinesis, edited by `edit`, into the Synapse at `synapse`.
        fn kinesis(&mut self, synapse: NodeId, edit: impl FnOnce(&mut Kinesis)) -> NodeId {
            let mut kinesis = Kinesis::new("Move");
            edit(&mut kinesis);
            let kind = NodeKind::Kinesis(kinesis.id());
            self.library.insert_kinesis(kinesis);
            let node = self.add(kind);
            self.wire((node, Port::Fixed), (synapse, Port::Kinesis));
            node
        }

        fn edit_kinesis(&mut self, synapse: NodeId, edit: impl FnOnce(&mut Kinesis)) {
            let kinesis = kinesis_on(&self.vizlet.graph, synapse, &self.library);
            let mut kinesis = kinesis.unwrap().clone();
            edit(&mut kinesis);
            self.library.insert_kinesis(kinesis);
            self.runtime.library_changed();
        }

        /// One of the stick's axes, on a node of its own.
        fn axis(&mut self, number: u16) -> (NodeId, Port) {
            let node = self.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 2, 0)));
            let number = NonZeroU16::new(number).unwrap();
            (node, Port::Signal(SignalKind::Axis, number))
        }

        fn wire(&mut self, from: (NodeId, Port), to: (NodeId, Port)) {
            let end = |(node, port)| Endpoint { node, port };
            let graph = &mut self.vizlet.graph;
            graph.connect(end(from), end(to), &self.library).unwrap();
        }

        fn layers(&mut self, top_first: Vec<NodeId>) {
            let graph = &mut self.vizlet.graph;
            graph.set_layers(top_first, &self.library).unwrap();
        }

        fn edit_synapse(&mut self, node: NodeId, edit: impl FnOnce(&mut Synapse)) {
            let NodeKind::Synapse(id) = self.vizlet.graph.node(node).unwrap().kind else {
                panic!("not a Synapse");
            };
            let mut synapse = self.library.synapse(id).unwrap().clone();
            edit(&mut synapse);
            self.library.insert_synapse(synapse);
            self.runtime.library_changed();
        }

        fn move_axis(&mut self, number: u16, value: f64) {
            self.signals.apply(InputEvent::SignalChanged {
                signal: SignalId {
                    device: DeviceKey::new(1),
                    kind: SignalKind::Axis,
                    number: NonZeroU16::new(number).unwrap(),
                },
                value: SignalValue::Axis(value),
            });
        }

        /// One frame, a tenth of a second after the last. Returns how many Synapses ran.
        fn frame(&mut self) -> u32 {
            self.now += 0.1;
            self.update(true)
        }

        fn update(&mut self, tick: bool) -> u32 {
            self.library.insert_vizlet(self.vizlet.clone());
            let shown = [self.vizlet.id()];
            let youtube = YouTube {
                feed: &self.feed,
                now: self.now,
            };
            let list: [&dyn Plugin; 2] = [&youtube, &self.weather];
            let readings = Readings {
                signals: &self.signals,
                plugins: Plugins::new(&list),
                tried: None,
            };
            self.runtime
                .update(&shown, &self.library, readings, self.now, tick)
        }

        /// Brings `preview` up to date with the Synapse at `node`, in a window of `size`. Returns how
        /// many Synapses ran.
        fn preview(&self, preview: &mut Runtime, node: NodeId, size: WindowSize) -> u32 {
            let mut vizlet = self.vizlet.clone();
            vizlet.window.size = size;
            let list: [&dyn Plugin; 1] = [&self.weather];
            let readings = Readings {
                signals: &self.signals,
                plugins: Plugins::new(&list),
                tried: None,
            };
            preview.preview((&vizlet, node), &self.library, readings, self.now, true)
        }

        fn ticks(&self) -> bool {
            let youtube = YouTube {
                feed: &self.feed,
                now: self.now,
            };
            let list: [&dyn Plugin; 2] = [&youtube, &self.weather];
            self.runtime.ticks(Plugins::new(&list))
        }

        /// A YouTube node with only `items` switched on, plugged into the Synapse at `synapse`.
        fn youtube_into(&mut self, items: &[&str], synapse: NodeId) -> NodeId {
            let mut plugin = PluginNode::new("youtube", "YouTube");
            for item in items {
                plugin.switch(item, true);
            }
            let node = self.add(NodeKind::Plugin(plugin));
            self.wire((node, Port::Fixed), (synapse, Port::Plugin));
            node
        }

        /// Sets the number of the item `item` on the plugin's node at `node`.
        fn set_number(&mut self, node: NodeId, item: &str, number: u16) {
            let plugin = self.vizlet.graph.plugin_mut(node).unwrap();
            plugin.set_number(item, NonZeroU16::new(number).unwrap());
            self.runtime.library_changed();
        }

        fn super_chat(&mut self) {
            let message = ChatMessage::SuperChat(SuperChat {
                author: "Viewer".to_owned(),
                comment: "o7".to_owned(),
                amount: "$5.00".to_owned(),
                tier: 2,
            });
            self.feed.receive(message, self.now);
        }

        /// A circle on a layer, moved in X by `formula`, which reads YouTube's item `item`.
        /// Returns the YouTube node.
        fn moved_by_youtube(&mut self, item: &str, formula: &str) -> NodeId {
            let mut synapse = changer("Chat");
            synapse.slots.set_formula("PositionX", Some(formula));
            let dot = self.circle(10.0);
            let node = self.synapse(&synapse);
            let youtube = self.youtube_into(&[item], node);
            self.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
            self.edit_kinesis(node, |kinesis| kinesis.x_units = Units::Pixels);
            self.layers(vec![node]);
            youtube
        }

        /// The centre and radius of every circle drawn, back to front.
        fn circles(&self) -> Vec<(Pos2, f32)> {
            let picture = self.runtime.picture(self.vizlet.id()).unwrap();
            let circle = |primitive: &Primitive| match primitive {
                Primitive::Ellipse { center, radius, .. } => (*center, radius.x),
                other => panic!("not an ellipse: {other:?}"),
            };
            let layers = picture.layers.iter();
            layers.map(|layer| circle(&layer.primitive)).collect()
        }

        /// The width and height of the Rectangle on the front layer.
        fn rectangle(&self) -> (f32, f32) {
            let picture = self.runtime.picture(self.vizlet.id()).unwrap();
            match &picture.layers[0].primitive {
                Primitive::Rectangle { rect, .. } => (rect.width(), rect.height()),
                other => panic!("not a rectangle: {other:?}"),
            }
        }

        fn resize(&mut self, width: f32, height: f32) {
            self.vizlet.window.size = WindowSize::new(width, height).unwrap();
            self.runtime.library_changed();
            self.frame();
        }

        /// A Rectangle whose Width and Height are these formulas.
        fn sized_rectangle(&mut self, width: &str, height: &str) -> NodeId {
            let preset = Preset::named("Rectangle").unwrap();
            let mut engram = Engram::new("Frame", preset, Look::solid(Rgba::WHITE));
            for setting in engram.settings_mut() {
                match setting.name() {
                    "Width" => setting.set_formula(width).unwrap(),
                    "Height" => setting.set_formula(height).unwrap(),
                    _ => {}
                }
            }
            let id = engram.id();
            self.library.insert_engram(engram);
            self.add(NodeKind::Engram(id))
        }

        fn dot(&self) -> Pos2 {
            self.circles()[0].0
        }

        fn problems(&self) -> Vec<Problem> {
            self.runtime.problems(&self.library)
        }
    }

    /// A Synapse with inputs Axis1 and Axis2 and one Object pin, `X = Axis1`, `Y = Axis2`.
    fn xy_position() -> Synapse {
        let mut synapse = Synapse::new("XY Position");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.add_input("Axis2", ValueType::Number);
        synapse.add_object();
        synapse.slots.set_formula("PositionX", Some("Axis1"));
        synapse.slots.set_formula("PositionY", Some("Axis2"));
        synapse
    }

    /// A Synapse that only changes an Engram.
    fn changer(name: &str) -> Synapse {
        let mut synapse = Synapse::new(name);
        synapse.add_object();
        synapse
    }

    /// Both axes and a circle into `first`, then through each of `others`, onto one layer.
    /// Returns the Synapses' nodes.
    fn chain(bench: &mut Bench, first: &Synapse, others: &[Synapse]) -> Vec<NodeId> {
        let signals = [bench.axis(1), bench.axis(2)];
        let dot = bench.circle(10.0);
        let node = bench.synapse(first);
        for (signal, input) in signals.into_iter().zip(first.inputs()) {
            bench.wire(signal, (node, Port::Pin(input.id())));
        }
        bench.wire((dot, Port::Fixed), (node, Port::Pin(first.objects()[0])));
        let mut nodes = vec![node];
        let mut last = node;
        for synapse in others {
            let next = bench.synapse(synapse);
            let object = Port::Pin(synapse.objects()[0]);
            bench.wire((last, Port::Fixed), (next, object));
            nodes.push(next);
            last = next;
        }
        bench.layers(vec![last]);
        nodes
    }

    #[test]
    fn a_loop_in_a_hand_edited_file_is_a_problem_not_a_crash() {
        let mut bench = Bench::new();
        let mut first = changer("First");
        first.add_object();
        let nodes = chain(&mut bench, &first, &[changer("Second")]);
        // WHY: `connect` refuses a loop, so only a file edited by hand can hold one.
        let back = Wire {
            from: Endpoint {
                node: nodes[1],
                port: Port::Fixed,
            },
            to: Endpoint {
                node: nodes[0],
                port: Port::Pin(first.objects()[1]),
            },
        };
        let mut graph = serde_json::to_value(&bench.vizlet.graph).unwrap();
        let wires = graph["wires"].as_array_mut().unwrap();
        wires.push(serde_json::to_value(back).unwrap());
        bench.vizlet.graph = serde_json::from_value(graph).unwrap();

        assert_eq!(bench.frame(), 0);

        let problems = bench.problems();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].node, None);
        assert!(bench.circles().is_empty());
    }

    #[test]
    fn two_axes_through_a_synapse_move_a_dot() {
        let mut bench = Bench::new();
        chain(&mut bench, &xy_position(), &[]);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(150.0, 100.0));

        bench.move_axis(1, 0.5);
        bench.move_axis(2, -1.0);
        assert_eq!(bench.frame(), 1);
        assert_eq!(bench.dot(), Pos2::new(225.0, 0.0));
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn nothing_runs_while_nothing_changes() {
        let mut bench = Bench::new();
        chain(&mut bench, &xy_position(), &[changer("Same")]);
        assert_eq!(bench.frame(), 2);
        assert_eq!(bench.frame(), 0);
        assert!(!bench.ticks());

        bench.vizlet.window.position.x = 50.0;
        bench.runtime.library_changed();
        assert_eq!(bench.frame(), 0, "a dragged window runs nothing");
    }

    #[test]
    fn an_unchanged_drawing_stops_the_change() {
        let mut steady = xy_position();
        steady
            .slots
            .set_formula("PositionX", Some("sign(Axis1) / 2"));
        let mut bench = Bench::new();
        chain(&mut bench, &steady, &[changer("After")]);
        bench.frame();

        bench.move_axis(1, 0.2);
        assert_eq!(bench.frame(), 2);
        assert_eq!(bench.dot().x, 225.0);
        bench.move_axis(1, 0.9);
        assert_eq!(bench.frame(), 1, "the drawing is the same");
    }

    #[test]
    fn a_needle_turns_to_where_two_axes_point() {
        let mut needle = xy_position();
        needle.slots.set_formula("PositionX", None);
        needle.slots.set_formula("PositionY", None);
        needle
            .slots
            .set_formula("Rotation", Some("deg(atan2(Axis2, Axis1))"));
        let mut bench = Bench::new();
        chain(&mut bench, &needle, &[]);
        for (x, y, degrees) in [(1.0, 0.0, 0.0_f32), (0.0, 1.0, 90.0), (-1.0, 0.0, 180.0)] {
            bench.move_axis(1, x);
            bench.move_axis(2, y);
            bench.frame();
            let layer = &bench.runtime.picture(bench.vizlet.id()).unwrap().layers[0];
            let right = layer.transform.map_or(Vec2::RIGHT, |turned| turned.x_axis);
            let turned = right.angle().to_degrees();
            assert!((turned - degrees).abs() < 1e-3, "{turned}, not {degrees}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn an_axis_wired_to_rotation_turns_either_way_from_where_the_kinesis_has_it() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &changer("Yaw"), &[])[0];
        bench.kinesis(node, |kinesis| {
            kinesis.rotation = -90.0;
            kinesis.set_in_synapse("Rotation", true);
        });
        let (from, port) = bench.axis(1);
        let from = Endpoint { node: from, port };
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let plug = crate::synapse_rows::plug_row;
        let mut synapse = plug(graph, library, (node, "Rotation"), from, "Yaw").unwrap();
        for ways in [[-90.0_f32, -45.0], [-90.0, -135.0]] {
            bench.runtime.library_changed();
            for (axis, degrees) in [0.0, 0.5].into_iter().zip(ways) {
                bench.move_axis(1, axis);
                bench.frame();
                let layer = &bench.runtime.picture(bench.vizlet.id()).unwrap().layers[0];
                let turned = layer.transform.unwrap().x_axis.angle().to_degrees();
                assert!((turned - degrees).abs() < 1e-3, "{turned}, not {degrees}");
            }
            let (graph, library) = (&bench.vizlet.graph, &bench.library);
            let engrams = crate::synapse_rows::engrams_reaching(graph, node, library);
            let plugged = crate::synapse_rows::plugged_on(graph, node, library);
            let rows = crate::synapse_rows::property_rows(&synapse, &engrams, plugged);
            let row = rows.iter().find(|row| row.field == "Rotation").unwrap();
            assert!(crate::synapse_rows::toggle_inverted(&mut synapse, row));
            bench.library.insert_synapse(synapse.clone());
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn an_axis_wired_to_a_size_takes_it_from_nothing_to_what_the_engram_has() {
        let mut bench = Bench::new();
        let wide = changer("Wide");
        let dot = bench.circle(50.0);
        let node = bench.synapse(&wide);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(wide.objects()[0])));
        bench.layers(vec![node]);
        for size in ["Width", "Height"] {
            bench.switch_on(dot, size);
            let (from, port) = bench.axis(1);
            let from = Endpoint { node: from, port };
            let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
            crate::synapse_rows::plug_row(graph, library, (node, size), from, "Throttle").unwrap();
        }
        bench.runtime.library_changed();
        for (axis, radius) in [(-1.0, 0.0), (0.0, 25.0), (1.0, 50.0)] {
            bench.move_axis(1, axis);
            bench.frame();
            assert_eq!(bench.circles()[0].1, radius, "at {axis}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_property_changes_only_the_engram_it_is_switched_on_in() {
        let mut bench = Bench::new();
        let mut wide = changer("Wide");
        wide.add_object();
        wide.slots.set_setting("Width", "60");
        wide.slots.set_formula("Visible", Some("time < 0"));
        let dots = [bench.circle(5.0), bench.circle(5.0)];
        let node = bench.synapse(&wide);
        for (dot, &pin) in dots.into_iter().zip(wide.objects()) {
            bench.wire((dot, Port::Fixed), (node, Port::Pin(pin)));
        }
        bench.layers(vec![node]);
        let radii = |bench: &Bench| -> Vec<f32> {
            let circles = bench.circles().into_iter();
            circles.map(|(_, radius)| radius).collect()
        };
        bench.frame();
        assert_eq!(radii(&bench), [5.0, 5.0], "neither is switched on");

        bench.switch_on(dots[0], "Width");
        bench.frame();
        assert_eq!(radii(&bench), [5.0, 30.0], "the first is drawn on top");
        bench.switch_on(dots[1], "Visible");
        bench.frame();
        assert_eq!(radii(&bench), [30.0], "the second is hidden");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn the_final_position_stops_at_the_edge_but_a_chain_sees_the_real_one() {
        let mut first = xy_position();
        first.slots.set_formula("PositionX", Some("Axis1 * 3"));
        let mut bench = Bench::new();
        chain(&mut bench, &first, &[]);
        bench.move_axis(1, 1.0);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(300.0, 100.0));

        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &first, &[changer("Back")]);
        bench.kinesis(nodes[1], |kinesis| kinesis.position_x = -2.5);
        bench.move_axis(1, 1.0);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(225.0, 100.0));
    }

    /// The colour of the first thing drawn.
    fn colour(bench: &Bench) -> Paint {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        picture.layers[0].paint.clone()
    }

    #[test]
    fn a_dot_one_synapse_moves_is_turned_red_by_a_second_and_keeps_its_colour_without_it() {
        let mut fire = changer("Fire");
        let button = fire.add_input("Fire", ValueType::Number);
        fire.slots.color = Some("Fire > 0 ? #FF0000 : engram.Colour".to_owned());
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[fire]);
        let trigger = bench.axis(2);
        bench.wire(trigger, (nodes[1], Port::Pin(button)));
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(bench.dot().x, 225.0);
        assert_eq!(colour(&bench), Paint::Solid(Color32::WHITE));

        bench.move_axis(2, 1.0);
        bench.frame();
        assert_eq!(bench.dot().x, 225.0);
        assert_eq!(colour(&bench), Paint::Solid(Color32::RED));

        bench.edit_synapse(nodes[1], |fire| fire.slots.color = None);
        bench.frame();
        assert_eq!(colour(&bench), Paint::Solid(Color32::WHITE));
    }

    #[test]
    fn a_formula_reads_the_kinesis_number_in_its_own_units() {
        let mut nudged = xy_position();
        let slots = &mut nudged.slots;
        slots.set_formula("PositionX", Some("kinesis.PositionX + Axis1 * 100"));
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &nudged, &[]);
        bench.edit_kinesis(nodes[0], |kinesis| {
            kinesis.x_units = Units::Pixels;
            kinesis.position_x = 10.0;
        });
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(bench.dot().x, 210.0, "150 + 10 + 50");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_stick_goes_edge_to_edge_in_fit_half_way_halved_and_a_pixel_in_pixels() {
        for (formula, units, reach) in [
            ("Axis1", Units::Fit, 150.0),
            ("Axis1 / 2", Units::Fit, 75.0),
            ("Axis1", Units::Pixels, 1.0),
        ] {
            let mut synapse = xy_position();
            synapse.slots.set_formula("PositionX", Some(formula));
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &synapse, &[]);
            bench.edit_kinesis(nodes[0], |kinesis| kinesis.x_units = units);
            for way in [-1.0, 1.0] {
                bench.move_axis(1, way);
                bench.frame();
                assert_eq!(bench.dot().x, 150.0 + reach * way as f32, "{formula}");
            }
        }
    }

    /// Two circles into one Synapse with a Kinesis edited by `edit`, then through a second
    /// Synapse, onto one layer. Returns both Synapses' nodes.
    fn two_circles(bench: &mut Bench, edit: impl FnOnce(&mut Kinesis)) -> [NodeId; 2] {
        let dots = [10.0, 20.0].map(|radius| bench.circle(radius));
        let mut first = changer("First");
        first.add_object();
        let second = changer("Second");
        let nodes = [bench.synapse(&first), bench.synapse(&second)];
        for (dot, &pin) in dots.into_iter().zip(first.objects()) {
            bench.wire((dot, Port::Fixed), (nodes[0], Port::Pin(pin)));
        }
        bench.kinesis(nodes[0], edit);
        let object = Port::Pin(second.objects()[0]);
        bench.wire((nodes[0], Port::Fixed), (nodes[1], object));
        bench.layers(vec![nodes[1]]);
        nodes
    }

    /// Where the centre of everything drawn is, the top one first.
    fn centres(bench: &Bench) -> Vec<Pos2> {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let moved = picture.layers.iter().zip(bench.circles());
        let mut centres: Vec<Pos2> = moved
            .map(|(layer, (centre, _))| match layer.transform {
                Some(transform) => transform.point(centre).round(),
                None => centre,
            })
            .collect();
        centres.reverse();
        centres
    }

    #[test]
    fn a_kinesis_places_an_engram_without_a_signal() {
        let mut bench = Bench::new();
        two_circles(&mut bench, |kinesis| kinesis.position_y = 0.5);
        bench.frame();
        assert_eq!(centres(&bench), [Pos2::new(150.0, 150.0); 2]);
    }

    #[test]
    fn engrams_on_one_synapse_turn_around_their_own_pivots_and_as_one_through_a_second() {
        let mut bench = Bench::new();
        let nodes = two_circles(&mut bench, |kinesis| {
            kinesis.rotation = 90.0;
            kinesis.pivot_x = -1.0;
        });
        bench.frame();
        // Each has its left end at the centre, and hangs down from it.
        let own = [Pos2::new(150.0, 110.0), Pos2::new(150.0, 120.0)];
        assert_eq!(centres(&bench), own);

        bench.kinesis(nodes[1], |kinesis| {
            kinesis.rotation = 90.0;
            kinesis.scale_x = 2.0;
            kinesis.scale_y = 2.0;
        });
        bench.runtime.library_changed();
        bench.frame();
        // The whole picture turns around the Vizlet's centre, and is twice as large.
        let as_one = [Pos2::new(130.0, 100.0), Pos2::new(110.0, 100.0)];
        assert_eq!(centres(&bench), as_one);
    }

    #[test]
    fn a_picture_turns_around_the_pivot_of_the_later_kinesis_in_the_window() {
        let mut bench = Bench::new();
        let nodes = two_circles(&mut bench, |_| {});
        bench.kinesis(nodes[1], |kinesis| {
            kinesis.rotation = 180.0;
            kinesis.pivot_x = 0.2;
        });
        bench.frame();
        assert_eq!(centres(&bench), [Pos2::new(210.0, 100.0); 2]);
    }

    #[test]
    fn a_kinesis_taken_out_leaves_the_engram_in_the_centre_and_its_formula_waiting() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[]);
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_ne!(bench.dot().x, 150.0);
        bench.vizlet.graph.disconnect(Endpoint {
            node: nodes[0],
            port: Port::Kinesis,
        });
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(150.0, 100.0));
    }

    #[test]
    fn a_synapse_reading_time_runs_every_frame_and_counts_from_the_start() {
        let mut clock = xy_position();
        clock.slots.set_formula("PositionX", Some("time * 100"));
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &clock, &[]);
        bench.edit_kinesis(nodes[0], |kinesis| kinesis.x_units = Units::Pixels);
        assert_eq!(bench.frame(), 1);
        assert_eq!(bench.dot().x, 150.0, "time starts at 0");
        assert!(bench.ticks());
        assert_eq!(bench.frame(), 1);
        assert!((bench.dot().x - 160.0).abs() < 1e-3);
        assert_eq!(bench.update(false), 0, "only a tick runs it again");
    }

    #[test]
    fn a_super_chats_age_moves_a_dot_until_it_stops_counting() {
        let mut bench = Bench::new();
        bench.moved_by_youtube("superchat.age", "YouTubeSuperchatAge");
        bench.frame();
        assert_eq!(
            bench.dot().x,
            300.0,
            "600 before the first Super Chat, stopped at the window's edge"
        );
        assert!(!bench.ticks(), "an idle stream evaluates nothing");

        bench.super_chat();
        assert_eq!(bench.frame(), 1);
        assert!((bench.dot().x - 150.1).abs() < 1e-3);
        assert!(bench.ticks());
        assert_eq!(bench.frame(), 1, "it runs again as the age counts");

        bench.now += 601.0;
        bench.frame();
        assert_eq!(bench.dot().x, 300.0);
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0);
    }

    #[test]
    fn a_chat_history_fills_a_text_with_the_nodes_latest_lines() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text box").unwrap();
        let engram = Engram::new("Chat box", preset, Look::solid(Rgba::WHITE));
        let text = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(text));
        let mut synapse = changer("Chat box");
        synapse.slots.text = Some("YouTubeChatHistory".to_owned());
        let node = bench.synapse(&synapse);
        let youtube = bench.youtube_into(&["chat.history"], node);
        bench.set_number(youtube, "chat.history", 2);
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let drawn = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let Primitive::Text { content, .. } = &picture.layers[0].primitive else {
                panic!("not text: {:?}", picture.layers[0].primitive);
            };
            content.clone()
        };

        for (author, words) in [("Ann", "hi"), ("Bo", "o7"), ("Cy", "gg")] {
            let message = ChatMessage::Chat {
                author: author.to_owned(),
                text: words.to_owned(),
            };
            bench.feed.receive(message, bench.now);
            bench.frame();
        }
        assert_eq!(
            drawn(&bench),
            "Bo: o7\nCy: gg",
            "the node's two latest lines"
        );
        assert!(!bench.ticks(), "a history changes only when a line comes");
    }

    #[test]
    fn a_chat_history_fills_a_canvas_with_the_nodes_latest_lines() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text canvas").unwrap();
        let engram = Engram::new("Chat box", preset, Look::solid(Rgba::WHITE));
        let text = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(text));
        let mut synapse = changer("Chat box");
        synapse
            .slots
            .set_formula("Canvas", Some("YouTubeChatHistory"));
        let node = bench.synapse(&synapse);
        let youtube = bench.youtube_into(&["chat.history"], node);
        bench.set_number(youtube, "chat.history", 2);
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let drawn = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let Primitive::Text { content, .. } = &picture.layers[0].primitive else {
                panic!("not text: {:?}", picture.layers[0].primitive);
            };
            content.clone()
        };

        for (author, words) in [("Ann", "hi"), ("Bo", "o7"), ("Cy", "gg")] {
            let message = ChatMessage::Chat {
                author: author.to_owned(),
                text: words.to_owned(),
            };
            bench.feed.receive(message, bench.now);
            bench.frame();
        }
        assert_eq!(
            drawn(&bench),
            "Bo: o7\nCy: gg",
            "the node's two latest lines"
        );
        assert!(!bench.ticks(), "a history changes only when a line comes");
    }

    #[test]
    fn typed_words_never_reach_a_canvas_and_a_canvas_without_a_formula_is_blank() {
        let mut bench = Bench::new();
        let mut text = |preset: &str| {
            let look = Look::solid(Rgba::WHITE);
            let engram = Engram::new(preset, Preset::named(preset).unwrap(), look);
            let id = engram.id();
            bench.library.insert_engram(engram);
            bench.add(NodeKind::Engram(id))
        };
        let (label, canvas) = (text("Text box"), text("Text canvas"));
        let mut synapse = changer("Both");
        synapse.add_object();
        synapse.slots.text = Some("engram.Text + \"!\"".to_owned());
        let node = bench.synapse(&synapse);
        for (from, &object) in [label, canvas].into_iter().zip(synapse.objects()) {
            bench.wire((from, Port::Fixed), (node, Port::Pin(object)));
        }
        bench.layers(vec![node, label, canvas]);
        let words = |bench: &Bench| -> Vec<String> {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let mut words: Vec<String> = (picture.layers.iter())
                .map(|layer| match &layer.primitive {
                    Primitive::Text { content, .. } => content.clone(),
                    other => panic!("not text: {other:?}"),
                })
                .collect();
            words.sort();
            words
        };

        bench.frame();
        assert_eq!(words(&bench), ["", "", "Text", "Text!"]);

        bench.edit_synapse(node, |synapse| {
            synapse.slots.set_formula("Canvas", Some("\"o7\""));
        });
        bench.frame();
        assert_eq!(words(&bench), ["", "Text", "Text!", "o7"]);
    }

    #[test]
    fn a_later_synapse_builds_on_the_canvas_of_an_earlier_one() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text canvas").unwrap();
        let engram = Engram::new("Chat", preset, Look::solid(Rgba::WHITE));
        let canvas = NodeKind::Engram(engram.id());
        bench.library.insert_engram(engram);
        let mut from = bench.add(canvas);
        for formula in ["\"o7\"", "engram.Canvas + \"!\""] {
            let mut synapse = changer("Words");
            synapse.slots.set_formula("Canvas", Some(formula));
            let node = bench.synapse(&synapse);
            let object = Port::Pin(synapse.objects()[0]);
            bench.wire((from, Port::Fixed), (node, object));
            from = node;
        }
        bench.layers(vec![from]);
        bench.frame();
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let Primitive::Text { content, .. } = &picture.layers[0].primitive else {
            panic!("not text: {:?}", picture.layers[0].primitive);
        };
        assert_eq!(content, "o7!");
    }

    #[test]
    fn a_canvas_row_says_what_it_gives_and_why_its_formula_gave_nothing() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text canvas").unwrap();
        let engram = Engram::new("Chat", preset, Look::solid(Rgba::WHITE));
        let canvas = NodeKind::Engram(engram.id());
        bench.library.insert_engram(engram);
        let canvas = bench.add(canvas);
        let mut synapse = changer("Chat");
        synapse
            .slots
            .set_formula("Canvas", Some("\"o7 \" + format(3, 0)"));
        let node = bench.synapse(&synapse);
        bench.wire(
            (canvas, Port::Fixed),
            (node, Port::Pin(synapse.objects()[0])),
        );
        let id = bench.vizlet.id();
        assert_eq!(bench.runtime.canvas(id, node), None, "not shown yet");
        bench.layers(vec![node]);
        bench.frame();
        let now = |text: &str, failure: Option<&str>| CanvasNow {
            text: text.to_owned(),
            failure: failure.map(str::to_owned),
        };
        assert_eq!(bench.runtime.canvas(id, node), Some(now("o7 3", None)));

        bench.edit_synapse(node, |synapse| {
            synapse.slots.set_formula("Canvas", Some("\"o7 \" + 3"));
        });
        bench.frame();
        let failed = bench.runtime.canvas(id, node).unwrap();
        assert_eq!(
            failed.text, "",
            "a formula that does not compile gives nothing"
        );
        assert!(failed.failure.is_some(), "a number is not text");

        bench.edit_synapse(node, |synapse| synapse.slots.set_formula("Canvas", None));
        bench.frame();
        assert_eq!(bench.runtime.canvas(id, node), Some(now("", None)));
    }

    #[test]
    fn a_canvas_switched_off_is_blank_and_its_kept_formula_is_no_problem() {
        for on in [true, false] {
            let mut bench = Bench::new();
            let preset = Preset::named("Text canvas").unwrap();
            let mut engram = Engram::new("Chat", preset, Look::solid(Rgba::WHITE));
            engram.set_in_synapse("Canvas", on);
            let canvas = NodeKind::Engram(engram.id());
            bench.library.insert_engram(engram);
            let canvas = bench.add(canvas);
            let mut synapse = changer("Chat");
            let typed = "ChatMessage + \"!\"";
            synapse.slots.set_formula("Canvas", Some(typed));
            let node = bench.synapse(&synapse);
            let object = Port::Pin(synapse.objects()[0]);
            bench.wire((canvas, Port::Fixed), (node, object));
            bench.layers(vec![node]);
            bench.frame();
            assert_eq!(bench.problems().len(), usize::from(on));
        }
    }

    #[test]
    fn a_chat_line_is_drawn_as_text_and_a_super_chat_takes_its_place_and_stands_out() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text box").unwrap();
        let engram = Engram::new("Chat", preset, Look::solid(Rgba::WHITE));
        let text = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(text));
        let mut synapse = changer("Chat line");
        let items = [
            "chat.author",
            "chat.message",
            "superchat.author",
            "superchat.amount",
            "superchat.tier",
            "superchat.showing",
        ];
        synapse.slots.text = Some(
            "YouTubeSuperchatShowing \
             ? YouTubeSuperchatAuthor + \" sent \" + YouTubeSuperchatAmount + \" (tier \" + format(YouTubeSuperchatTier, 0) + \")\" \
             : YouTubeChatAuthor + \": \" + YouTubeChatMessage"
                .to_owned(),
        );
        synapse
            .slots
            .set_formula("Opacity", Some("YouTubeSuperchatShowing ? 1 : 0.5"));
        let node = bench.synapse(&synapse);
        bench.youtube_into(&items, node);
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let drawn = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let layer = &picture.layers[0];
            let Primitive::Text { content, .. } = &layer.primitive else {
                panic!("not text: {:?}", layer.primitive);
            };
            (content.clone(), layer.opacity)
        };

        bench.feed.receive(
            ChatMessage::Chat {
                author: "NightOwl".to_owned(),
                text: "o7 Commander!".to_owned(),
            },
            bench.now,
        );
        bench.frame();
        let chat_line = ("NightOwl: o7 Commander!".to_owned(), 0.5);
        assert_eq!(drawn(&bench), chat_line);

        bench.super_chat();
        bench.frame();
        assert_eq!(
            drawn(&bench),
            ("Viewer sent $5.00 (tier 2)".to_owned(), 1.0),
            "the Super Chat stands out"
        );
        bench.now += 6.0;
        bench.frame();
        assert_eq!(drawn(&bench), chat_line, "then chat again");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn showing_holds_like_a_button_for_the_nodes_seconds() {
        let mut bench = Bench::new();
        let youtube =
            bench.moved_by_youtube("superchat.showing", "YouTubeSuperchatShowing ? 100 : 0");
        bench.set_number(youtube, "superchat.showing", 2);
        bench.frame();
        assert_eq!(bench.dot().x, 150.0);

        bench.super_chat();
        bench.frame();
        assert_eq!(bench.dot().x, 250.0);
        assert!(bench.ticks(), "a frame is needed when its seconds are up");
        bench.now += 1.0;
        assert_eq!(bench.frame(), 0, "still showing: nothing changed");
        bench.now += 1.0;
        bench.frame();
        assert_eq!(bench.dot().x, 150.0);
        assert!(!bench.ticks());
    }

    #[test]
    fn three_super_chats_sent_together_show_one_after_the_other_and_then_nothing_runs() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text box").unwrap();
        let engram = Engram::new("On top", preset, Look::solid(Rgba::WHITE));
        let text = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(text));
        let mut synapse = changer("Super Chats");
        synapse.slots.text = Some(
            "YouTubeSuperchatMessage + \", \" + format(YouTubeSuperchatWaiting, 0) + \" waiting\""
                .to_owned(),
        );
        synapse
            .slots
            .set_formula("Colour", Some("YouTubeSuperchatColour"));
        let node = bench.synapse(&synapse);
        let items = ["superchat.message", "superchat.waiting", "superchat.colour"];
        let youtube = bench.youtube_into(&items, node);
        bench.set_number(youtube, "superchat.showing", 2);
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let drawn = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let layer = &picture.layers[0];
            let Primitive::Text { content, .. } = &layer.primitive else {
                panic!("not text: {:?}", layer.primitive);
            };
            (content.clone(), layer.paint.clone())
        };
        bench.frame();
        assert!(!bench.ticks(), "a quiet stream evaluates nothing");

        for (comment, tier) in [("first", 1), ("second", 4), ("third", 7)] {
            let super_chat = SuperChat {
                author: "Viewer".to_owned(),
                comment: comment.to_owned(),
                amount: "$5.00".to_owned(),
                tier,
            };
            bench
                .feed
                .receive(ChatMessage::SuperChat(super_chat), bench.now);
        }
        let mut seen = Vec::new();
        for _ in 0..3 {
            bench.frame();
            seen.push(drawn(&bench));
            bench.now += 1.9;
        }
        let words: Vec<&str> = seen.iter().map(|(words, _)| words.as_str()).collect();
        assert_eq!(
            words,
            ["first, 2 waiting", "second, 1 waiting", "third, 0 waiting"]
        );
        assert!(seen[0].1 != seen[1].1 && seen[1].1 != seen[2].1, "{seen:?}");
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks(), "nobody waits, and it reads no Showing");
        assert_eq!(bench.frame(), 0);
    }

    /// A dot moved 100 to the right while `formula` is on, by a Synapse with `plugin` plugged in.
    /// Returns the plugin's node and the Synapse's.
    fn dot_moved_by(bench: &mut Bench, plugin: PluginNode, formula: &str) -> (NodeId, NodeId) {
        let mut synapse = changer("Moved");
        synapse.slots.set_formula("PositionX", Some(formula));
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        let plugin = bench.add(NodeKind::Plugin(plugin));
        bench.wire((plugin, Port::Fixed), (node, Port::Plugin));
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.edit_kinesis(node, |kinesis| kinesis.x_units = Units::Pixels);
        (plugin, node)
    }

    /// The trigger `item` of the plugin's node at `node`.
    fn trigger(bench: &Bench, node: NodeId, item: &str) -> Endpoint {
        let NodeKind::Plugin(plugin) = &bench.vizlet.graph.node(node).unwrap().kind else {
            panic!("not a Plugin node");
        };
        let (id, _) = plugin.triggers().find(|(_, of)| *of == item).unwrap();
        let port = Port::Trigger(id);
        Endpoint { node, port }
    }

    #[test]
    fn a_super_chat_on_when_pressed_shows_a_drawing_for_its_seconds_and_then_nothing_runs() {
        use when_pressed::Effect;
        let mut bench = Bench::new();
        let mut synapse = Synapse::new("Alert");
        let object = synapse.add_object();
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(object)));
        bench.glia(node, |_| {});
        bench.kinesis(node, |_| {});
        bench.layers(vec![node]);
        // WHY: not plugged into the Synapse: the piece alone is enough.
        let youtube = plugins::new_node(starvizion_youtube::description());
        let youtube = bench.add(NodeKind::Plugin(youtube));
        bench.set_number(youtube, "superchat.showing", 3);
        let from = trigger(&bench, youtube, "superchat.showing");
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let label = "YouTubeSuperchatShowing".to_owned();
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, node, &[(from, label)], size).unwrap();
        for effect in [Effect::Appear, Effect::LightUp, Effect::Grow] {
            when_pressed::turn_on(graph, library, node, effect).unwrap();
        }
        bench.runtime.library_changed();
        for _ in 0..3 {
            bench.frame();
        }
        assert!(bench.circles().is_empty(), "nothing before the first");
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0, "an idle stream costs nothing");

        bench.super_chat();
        bench.now += 1.0;
        bench.frame();
        assert_eq!(bench.circles().len(), 1);
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let grown = picture.layers[0].transform.map(|by| by.x_axis[0]);
        assert_eq!(grown, Some(1.3), "it grew");
        assert_eq!(bench.glows().len(), 1, "it lights up");
        assert!(bench.ticks(), "its end is still to come");

        bench.now += 2.0;
        for _ in 0..3 {
            bench.frame();
        }
        assert!(bench.circles().is_empty(), "gone by itself");
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0);
        assert_eq!(bench.problems(), []);
    }

    /// An Audio, and YouTube's Super Chat, on for 3 seconds, on WHEN PRESSED of a Synapse with it: the Synapse and
    /// the YouTube node.
    fn horn_on_a_super_chat(bench: &mut Bench) -> (NodeId, NodeId) {
        let mut synapse = Synapse::new("Alert");
        let object = synapse.add_object();
        let node = bench.synapse(&synapse);
        let horn = bench.audio("Horn");
        bench.wire((horn, Port::Fixed), (node, Port::Pin(object)));
        let youtube = plugins::new_node(starvizion_youtube::description());
        let youtube = bench.add(NodeKind::Plugin(youtube));
        bench.set_number(youtube, "superchat.showing", 3);
        let from = trigger(bench, youtube, "superchat.showing");
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let label = "YouTubeSuperchatShowing".to_owned();
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, node, &[(from, label)], size).unwrap();
        bench.runtime.library_changed();
        (node, youtube)
    }

    #[test]
    fn each_super_chat_plays_the_sound_once_when_its_turn_begins_and_then_nothing_runs() {
        let mut bench = Bench::new();
        horn_on_a_super_chat(&mut bench);
        assert_eq!(bench.heard(), [""; 0], "nothing before the first");
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0, "an idle stream costs nothing");

        bench.super_chat();
        bench.super_chat();
        assert_eq!(bench.heard(), ["Horn"]);
        assert_eq!(bench.heard(), [""; 0], "once");
        bench.now += 2.0;
        assert_eq!(bench.heard(), [""; 0]);
        assert!(bench.ticks(), "the second one waits");
        bench.now += 1.0;
        assert_eq!(bench.heard(), ["Horn"], "with no gap between the two");
        bench.now += 3.0;
        for _ in 0..3 {
            assert_eq!(bench.heard(), [""; 0]);
        }
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0);
        assert_eq!(bench.problems(), []);

        bench.super_chat();
        assert_eq!(bench.heard(), ["Horn"], "and one that comes later");
    }

    #[test]
    fn an_event_that_was_on_already_or_is_counted_again_plays_nothing() {
        let mut bench = Bench::new();
        let (node, youtube) = horn_on_a_super_chat(&mut bench);
        bench.super_chat();
        assert_eq!(bench.heard(), [""; 0], "on before the Vizlet was");

        bench.edit_synapse(node, |synapse| synapse.name = "Other".to_owned());
        assert_eq!(bench.heard(), [""; 0], "an edit does not play it");
        bench.super_chat();
        bench.now += 3.0;
        assert_eq!(bench.heard(), ["Horn"], "nor does it lose the next one");
        // The first one has its turn again, and then the second.
        bench.set_number(youtube, "superchat.showing", 5);
        assert_eq!(bench.heard(), [""; 0]);
        bench.now += 2.0;
        assert_eq!(bench.heard(), [""; 0]);
    }

    #[test]
    fn a_super_chat_of_a_tier_that_is_off_is_silent_also_once_the_tier_is_on() {
        let mut bench = Bench::new();
        let (_, youtube) = horn_on_a_super_chat(&mut bench);
        let pick = |bench: &mut Bench, on| {
            let plugin = bench.vizlet.graph.plugin_mut(youtube).unwrap();
            plugin.set_picked("superchat.showing", "2", on);
            bench.runtime.library_changed();
        };
        pick(&mut bench, false);
        assert_eq!(bench.heard(), [""; 0]);
        bench.super_chat();
        assert_eq!(bench.heard(), [""; 0]);
        pick(&mut bench, true);
        assert_eq!(bench.heard(), [""; 0], "it came while the tier was off");
        bench.now += 3.0;
        bench.super_chat();
        assert_eq!(bench.heard(), ["Horn"]);
    }

    #[test]
    fn a_sound_has_the_volume_its_synapse_gives_it_and_copies_of_it_play_once() {
        let mut bench = Bench::new();
        let (node, _) = horn_on_a_super_chat(&mut bench);
        let graph = &bench.vizlet.graph;
        let mut nodes = graph.nodes().iter();
        let horn = nodes.find(|node| matches!(node.kind, NodeKind::Engram(_)));
        let horn = horn.unwrap().id;
        bench.switch_on(horn, "Volume");
        bench.edit_synapse(node, |synapse| {
            let formula = "YouTubeSuperchatShowing ? 0.25 : 1";
            synapse.slots.set_formula("Volume", Some(formula));
            synapse.copies.on = true;
            synapse.copies.text = "Horn * 3".to_owned();
        });
        bench.sounds();
        bench.super_chat();
        let due = bench.sounds();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].number("Volume").unwrap().value, 0.25);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_sound_plays_whether_its_synapse_is_on_the_vizlets_list_or_not() {
        let mut bench = Bench::new();
        let (node, _) = horn_on_a_super_chat(&mut bench);
        bench.sounds();
        for layers in [vec![node], Vec::new()] {
            bench.layers(layers);
            bench.runtime.library_changed();
            assert_eq!(bench.heard(), [""; 0]);
            bench.super_chat();
            assert_eq!(bench.heard(), ["Horn"]);
            bench.now += 30.0;
            bench.sounds();
        }
    }

    #[test]
    fn a_trigger_plays_a_sound_from_an_earlier_synapse_and_a_button_plays_none() {
        let mut bench = Bench::new();
        let (first, _) = horn_on_a_super_chat(&mut bench);
        let mut later = Synapse::new("Later");
        let object = later.add_object();
        let later = bench.synapse(&later);
        bench.wire((first, Port::Fixed), (later, Port::Pin(object)));
        let stick = bench.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 2, 4)));
        let button = Endpoint {
            node: stick,
            port: Port::Signal(SignalKind::Button, NonZeroU16::new(1).unwrap()),
        };
        let youtube = plugins::new_node(starvizion_youtube::description());
        let youtube = bench.add(NodeKind::Plugin(youtube));
        let joined = trigger(&bench, youtube, "membership.showing");
        let buttons = [(button, "Fire"), (joined, "Joined")];
        let buttons = buttons.map(|(from, name)| (from, name.to_owned()));
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, later, &buttons, size).unwrap();
        bench.runtime.library_changed();
        bench.sounds();

        press(&mut bench, true);
        assert_eq!(bench.heard(), [""; 0]);
        let joined = starvizion_youtube::Membership {
            author: "Viewer".to_owned(),
            kind: starvizion_youtube::MembershipKind::NewMember,
            message: String::new(),
        };
        bench
            .feed
            .receive(ChatMessage::Membership(joined), bench.now);
        assert_eq!(bench.heard(), ["Horn"]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn with_only_the_high_tiers_picked_a_small_super_chat_starts_nothing_and_a_large_one_does() {
        let mut bench = Bench::new();
        let mut synapse = Synapse::new("Alert");
        let object = synapse.add_object();
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);
        let mut youtube = plugins::new_node(starvizion_youtube::description());
        for tier in ["1", "2", "3", "4"] {
            youtube.set_picked("superchat.showing", tier, false);
        }
        let youtube = bench.add(NodeKind::Plugin(youtube));
        bench.set_number(youtube, "superchat.showing", 3);
        let from = trigger(&bench, youtube, "superchat.showing");
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let label = "YouTubeSuperchatShowing".to_owned();
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, node, &[(from, label)], size).unwrap();
        when_pressed::turn_on(graph, library, node, when_pressed::Effect::Appear).unwrap();
        bench.runtime.library_changed();
        bench.frame();

        bench.super_chat();
        for _ in 0..3 {
            bench.frame();
        }
        assert!(bench.circles().is_empty(), "tier 2 is off");
        assert!(!bench.ticks(), "and nothing is to come");
        assert_eq!(bench.frame(), 0);

        let large = SuperChat {
            author: "Whale".to_owned(),
            comment: String::new(),
            amount: "$100.00".to_owned(),
            tier: 6,
        };
        bench.now += 1.0;
        bench.feed.receive(ChatMessage::SuperChat(large), bench.now);
        bench.frame();
        assert!(bench.circles().is_empty(), "the small one has its turn");
        assert!(bench.ticks(), "the large one waits");
        bench.now += 2.0;
        bench.frame();
        assert_eq!(bench.circles().len(), 1);
        bench.now += 3.0;
        for _ in 0..3 {
            bench.frame();
        }
        assert!(bench.circles().is_empty(), "gone by itself");
        assert!(!bench.ticks());
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_trigger_of_an_attached_plugin_is_one_name_with_the_item_read_by_name() {
        let mut bench = Bench::new();
        let mut youtube = plugins::new_node(starvizion_youtube::description());
        youtube.switch("superchat.showing", true);
        let formula = "YouTubeSuperchatShowing ? 100 : 0";
        let (youtube, layer) = dot_moved_by(&mut bench, youtube, formula);
        bench.layers(vec![layer]);
        let wires = bench.vizlet.graph.wires().iter();
        let mut into = wires.filter(|wire| wire.to.port == Port::Plugin);
        let node = into.next().unwrap().to.node;
        let mut on = None;
        bench.edit_synapse(node, |synapse| {
            on = Some(synapse.add_input("YouTubeSuperchatShowing", ValueType::Boolean));
        });
        let from = trigger(&bench, youtube, "superchat.showing");
        bench.wire((from.node, from.port), (node, Port::Pin(on.unwrap())));
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(bench.problems(), [], "no name twice");
        assert_eq!(bench.dot().x, 150.0);
        bench.super_chat();
        bench.frame();
        assert_eq!(bench.dot().x, 250.0, "the formula typed before still works");
    }

    #[test]
    fn a_trigger_of_a_plugin_that_is_not_there_is_off() {
        let mut bench = Bench::new();
        let mut gone = PluginNode::new("gone", "Gone");
        gone.add_trigger("raid.showing");
        let gone = bench.add(NodeKind::Plugin(gone));
        let mut synapse = changer("Raid");
        let on = synapse.add_input("GoneRaidShowing", ValueType::Boolean);
        let formula = "GoneRaidShowing ? 100 : 0";
        synapse.slots.set_formula("PositionX", Some(formula));
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        let from = trigger(&bench, gone, "raid.showing");
        bench.wire((from.node, from.port), (node, Port::Pin(on)));
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.dot().x, 150.0);
        assert_eq!(bench.problems(), []);
        assert_eq!(bench.frame(), 0);
    }

    #[test]
    fn two_youtube_nodes_in_one_graph_each_keep_their_own_seconds() {
        let mut bench = Bench::new();
        let mut showing = PluginNode::new("youtube", "YouTube");
        showing.switch("superchat.showing", true);
        let formula = "YouTubeSuperchatShowing ? 100 : 0";
        let (short, top) = dot_moved_by(&mut bench, showing.clone(), formula);
        let (long, bottom) = dot_moved_by(&mut bench, showing, formula);
        bench.set_number(short, "superchat.showing", 2);
        bench.set_number(long, "superchat.showing", 8);
        bench.layers(vec![top, bottom]);
        let xs = |bench: &Bench| -> Vec<f32> {
            bench.circles().iter().map(|(centre, _)| centre.x).collect()
        };

        bench.super_chat();
        bench.frame();
        assert_eq!(xs(&bench), [250.0, 250.0]);
        bench.now += 3.0;
        bench.frame();
        assert_eq!(
            xs(&bench),
            [250.0, 150.0],
            "back to front: 8 seconds, then 2"
        );
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_made_up_plugin_moves_a_dot_and_an_item_switched_off_is_no_name_any_more() {
        let mut bench = Bench::new();
        let node = crate::plugins::new_node(&bench.weather.description);
        let formula = "WeatherStationRainOn ? WeatherStationWindSpeed * 4 : 0";
        let (weather, layer) = dot_moved_by(&mut bench, node, formula);
        bench.layers(vec![layer]);
        bench.frame();
        assert_eq!(bench.dot().x, 200.0);
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks());

        let plugin = bench.vizlet.graph.plugin_mut(weather).unwrap();
        plugin.switch("wind.speed", false);
        bench.runtime.library_changed();
        bench.frame();
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].message.contains("WeatherStationWindSpeed"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_plugin_item_named_like_an_input_is_listed_and_the_input_keeps_its_name() {
        let mut bench = Bench::new();
        let mut synapse = changer("Clash");
        synapse.add_input("YouTubeChatCount", ValueType::Number);
        synapse
            .slots
            .set_formula("PositionX", Some("YouTubeChatCount"));
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        bench.youtube_into(&["chat.count"], node);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        bench.frame();
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0]
                .message
                .starts_with("plugin item YouTubeChatCount"),
            "{problems:?}"
        );
    }

    /// How far a turn from `from` to `to` is, in degrees, less than half a turn either way.
    fn turned(from: f32, to: f32) -> f32 {
        (to - from + 180.0).rem_euclid(360.0) - 180.0
    }

    /// A Rectangle turned by `spin(Axis1, 180)`, the node of its Synapse, and how it is turned.
    fn spinning() -> (Bench, NodeId, impl Fn(&Bench) -> f32) {
        let mut spin = xy_position();
        for (field, formula) in [
            ("PositionX", "0"),
            ("PositionY", "0"),
            ("Rotation", "spin(Axis1, 180)"),
        ] {
            spin.slots.set_formula(field, Some(formula));
        }
        let mut bench = Bench::new();
        let node = bench.synapse(&spin);
        let axis = bench.axis(1);
        bench.wire(axis, (node, Port::Pin(spin.inputs()[0].id())));
        let square = bench.sized_rectangle("40", "20");
        bench.wire((square, Port::Fixed), (node, Port::Pin(spin.objects()[0])));
        bench.layers(vec![node]);
        let angle = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let transform = picture.layers[0].transform;
            transform.map_or(0.0, |moved| moved.x_axis.angle().to_degrees())
        };
        (bench, node, angle)
    }

    #[test]
    fn a_held_stick_keeps_a_drawing_turning_and_an_edit_starts_it_again_at_0() {
        let (mut bench, node, angle) = spinning();
        bench.move_axis(1, 1.0);
        bench.frame();
        for _ in 0..25 {
            let before = angle(&bench);
            bench.frame();
            let step = turned(before, angle(&bench));
            assert!((step - 18.0).abs() < 0.01, "{step}");
        }
        bench.move_axis(1, 0.0);
        let before = angle(&bench);
        bench.frame();
        assert_eq!(angle(&bench), before, "it stays where it is");

        bench.edit_synapse(node, |spin| spin.slots.set_formula("PositionX", Some("1")));
        bench.frame();
        assert!(angle(&bench).abs() < 0.01, "{}", angle(&bench));
    }

    #[test]
    fn a_second_pass_in_a_frame_adds_no_time() {
        let (mut bench, _, angle) = spinning();
        bench.move_axis(1, 0.5);
        bench.frame();
        bench.frame();
        let before = angle(&bench);
        bench.now += 0.05;
        bench.move_axis(1, 1.0);
        assert_eq!(bench.update(false), 1, "the stick moved");
        assert_eq!(angle(&bench), before);
        bench.now += 0.05;
        bench.update(true);
        let step = turned(before, angle(&bench));
        assert!((step - 18.0).abs() < 0.01, "a tenth of a second: {step}");
    }

    #[test]
    fn an_edit_elsewhere_keeps_what_smooth_remembers() {
        let mut smooth = xy_position();
        smooth
            .slots
            .set_formula("PositionX", Some("smooth(Axis1, 5)"));
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &smooth, &[changer("After")]);
        bench.frame();
        bench.move_axis(1, 1.0);
        bench.frame();
        let before = bench.dot().x;
        assert!(before > 150.0 && before < 300.0, "on its way: {before}");

        bench.edit_synapse(nodes[1], |after| {
            after.slots.set_formula("Rotation", Some("5"))
        });
        bench.frame();
        let after = bench.dot().x;
        assert!(after > before && after < 300.0, "{before} then {after}");
    }

    #[test]
    fn a_preview_runs_beside_the_window_and_leaves_it_as_it_was() {
        let mut smooth = xy_position();
        let formula = Some("smooth(Axis1, 5)");
        smooth.slots.set_formula("PositionX", formula);
        // WHY: the same Vizlet twice, one of them with a preview that also ticks.
        let [plain, previewed] = [false, true].map(|with_preview| {
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &smooth, &[changer("After")]);
            let own_size = bench.vizlet.window.size;
            let mut preview = Runtime::default();
            let mut places = Vec::new();
            for frame in 0..6 {
                if frame == 1 {
                    bench.move_axis(1, 1.0);
                }
                let ran = bench.frame();
                if with_preview {
                    bench.preview(&mut preview, nodes[0], own_size);
                    bench.preview(&mut preview, nodes[0], own_size);
                }
                places.push((ran, bench.dot()));
            }
            places
        });
        assert_eq!(plain, previewed);
    }

    #[test]
    fn a_hidden_drawing_leaves_as_its_kinesis_says_and_play_again_brings_it_back() {
        let mut bench = Bench::new();
        let [synapse, _] = chain(&mut bench, &xy_position(), &[changer("After")])[..] else {
            panic!("two Synapses");
        };
        let id = bench.vizlet.id();
        bench.edit_kinesis(synapse, |kinesis| {
            kinesis.fade_in = 1.0;
            kinesis.leave_same_way = true;
        });
        let fade = |bench: &Bench| {
            let picture = bench.runtime.picture(id).unwrap();
            picture.layers[0].motion.fade
        };
        for _ in 0..15 {
            bench.frame();
        }
        assert_eq!(fade(&bench), 1.0);

        bench.runtime.hide(id, true);
        for _ in 0..5 {
            bench.frame();
        }
        assert!((0.1..0.9).contains(&fade(&bench)), "on its way out");
        for _ in 0..10 {
            bench.frame();
        }
        assert_eq!(fade(&bench), 0.0);

        bench.runtime.play_again(id);
        assert!(!bench.runtime.is_hidden(id));
        bench.frame();
        assert!(fade(&bench) < 0.2, "from the start");
        for _ in 0..15 {
            bench.frame();
        }
        assert_eq!(fade(&bench), 1.0);
    }

    #[test]
    fn a_hidden_drawing_without_effects_is_gone_at_once_and_stays_gone_as_the_graph_changes() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[]);
        let id = bench.vizlet.id();
        bench.frame();
        bench.runtime.hide(id, true);
        let fade = |bench: &Bench| bench.runtime.picture(id).unwrap().layers[0].motion.fade;
        bench.frame();
        assert_eq!(fade(&bench), 0.0);
        bench.edit_synapse(nodes[0], |synapse| {
            synapse.slots.set_formula("PositionX", Some("0.5"));
        });
        bench.frame();
        assert_eq!(fade(&bench), 0.0);
        bench.runtime.hide(id, false);
        bench.frame();
        assert_eq!(fade(&bench), 1.0);
    }

    #[test]
    fn a_preview_gives_what_its_synapse_draws_at_its_own_size_with_no_layer_and_only_what_reaches_it()
     {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[changer("After")]);
        bench.layers(Vec::new());
        bench.move_axis(1, 0.5);
        let mut preview = Runtime::default();
        let size = WindowSize::new(1000.0, 400.0).unwrap();
        assert_eq!(bench.preview(&mut preview, nodes[0], size), 1);
        let picture = preview.picture(bench.vizlet.id()).unwrap();
        let [layer] = &picture.layers[..] else {
            panic!("one circle: {picture:?}");
        };
        let Primitive::Ellipse { center, .. } = layer.primitive else {
            panic!("not a circle");
        };
        assert_eq!(
            center.x, 750.0,
            "halfway to the edge of the preview's window"
        );
        assert_eq!(
            bench.preview(&mut preview, nodes[0], size),
            0,
            "nothing changed"
        );
        preview.library_changed();
        assert_eq!(bench.preview(&mut preview, nodes[1], size), 1 + 1);
    }

    #[test]
    fn a_folded_device_synapse_and_engram_draw_as_before_and_a_kinesis_outside_turns_them() {
        let mut bench = Bench::new();
        let [first, outer] = chain(&mut bench, &xy_position(), &[changer("Outer")])[..] else {
            unreachable!("there are two Synapses");
        };
        bench.kinesis(outer, |kinesis| kinesis.rotation = 90.0);
        bench.move_axis(1, 0.5);
        let drawn = |bench: &mut Bench| {
            bench.runtime.library_changed();
            bench.frame();
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let turned = picture.layers[0].transform.unwrap().x_axis.angle();
            (format!("{:?}", picture.layers), turned.to_degrees())
        };
        let before = drawn(&mut bench);
        assert!((before.1 - 90.0).abs() < 1e-3, "{}", before.1);

        let graph = &mut bench.vizlet.graph;
        let mut members = vec![first];
        members.extend(
            graph
                .wires()
                .iter()
                .filter(|w| w.to.node == first)
                .map(|w| w.from.node),
        );
        assert!(members.len() >= 3, "the devices and the Engram too");
        let at = GraphPosition { x: 40.0, y: 7.0 };
        let id = graph
            .add_cortex("Dot", members, at, &bench.library)
            .unwrap();
        assert_eq!(drawn(&mut bench), before);
        assert!(bench.vizlet.graph.close_cortex(id, at));
        assert_eq!(drawn(&mut bench), before);
        assert!(bench.vizlet.graph.open_cortex(id));
        assert_eq!(drawn(&mut bench), before);
        bench.vizlet.graph.close_cortex(id, at);
        bench.vizlet.graph.ungroup(id);
        assert_eq!(drawn(&mut bench), before);
    }

    #[test]
    fn a_cortex_gives_each_drawing_that_goes_out_of_it_once_the_one_in_front_last() {
        let mut bench = Bench::new();
        let [behind, front, alone, inside] = [4.0, 5.0, 6.0, 7.0].map(|size| bench.circle(size));
        let synapse = changer("Takes it");
        let object = synapse.objects()[0];
        let id = synapse.id();
        bench.library.insert_synapse(synapse);
        let synapse = bench.add(NodeKind::Synapse(id));
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let (graph, library) = (&mut bench.vizlet.graph, &bench.library);
        let takes = Endpoint {
            node: synapse,
            port: Port::Pin(object),
        };
        graph.connect(fixed(inside), takes, library).unwrap();
        graph.set_layers(vec![front, behind], library).unwrap();
        let members = vec![behind, front, alone, inside];
        let at = GraphPosition::default();
        let cortex = graph.add_cortex("Dots", members, at, library).unwrap();
        // The Engram that goes to a Synapse outside is one of those that go out.
        let mut preview = Runtime::default();
        let readings = Readings {
            signals: &bench.signals,
            plugins: Plugins::none(),
            tried: None,
        };
        let of = (&bench.vizlet, Draws::Cortex(cortex));
        let evaluated = preview.preview_of(of, &bench.library, readings, bench.now, true);
        assert_eq!(evaluated, 0, "the Synapse is outside");
        let picture = preview.picture(bench.vizlet.id()).unwrap();
        let radii: Vec<f32> = (picture.layers.iter())
            .map(|layer| match layer.primitive {
                Primitive::Ellipse { radius, .. } => radius.x,
                _ => panic!("not a circle"),
            })
            .collect();
        assert_eq!(radii, [7.0, 6.0, 4.0, 5.0]);
    }

    #[test]
    fn a_row_gives_its_formulas_value_and_what_stopped_it() {
        let mut divide = xy_position();
        divide.slots.set_formula("PositionX", Some("0.1 / Axis1"));
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &divide, &[]);
        bench.move_axis(1, 0.2);
        bench.frame();
        let id = bench.vizlet.id();
        let now = bench.runtime.row(id, nodes[0], "PositionX").unwrap();
        assert_eq!((now.value, now.failure), (Value::Number(0.5), None));

        bench.move_axis(1, 0.0);
        bench.frame();
        let now = bench.runtime.row(id, nodes[0], "PositionX").unwrap();
        assert_eq!(now.value, Value::Number(0.5), "the last good one");
        assert!(now.failure.is_some());
        assert_eq!(bench.runtime.row(id, nodes[0], "Width"), None);
    }

    #[test]
    fn a_failing_slot_keeps_its_last_good_value_and_is_listed() {
        let mut divide = xy_position();
        divide.slots.set_formula("PositionX", Some("0.1 / Axis1"));
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &divide, &[]);
        bench.move_axis(1, 0.2);
        bench.frame();
        let good = bench.dot();
        assert_eq!(good.x, 225.0);

        bench.move_axis(1, 0.0);
        bench.frame();
        assert_eq!(bench.dot(), good);
        assert_eq!(
            bench.problems(),
            [Problem {
                vizlet: "Test".to_owned(),
                node: Some("XY Position".to_owned()),
                message: "PositionX of Dot: division by zero".to_owned(),
                place: Some(InGraph {
                    vizlet: bench.vizlet.id(),
                    node: Some(nodes[0]),
                }),
            }]
        );

        bench.move_axis(1, 0.1);
        bench.frame();
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_formula_that_does_not_compile_is_listed_and_the_rest_runs() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[]);
        bench.edit_synapse(nodes[0], |synapse| {
            synapse.slots.set_formula("PositionX", Some("Axis1 +"));
        });
        bench.move_axis(1, 1.0);
        bench.move_axis(2, 1.0);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(150.0, 200.0));
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].message.starts_with("PositionX: "),
            "{problems:?}"
        );
    }

    #[test]
    fn an_input_whose_device_was_never_seen_reads_0_and_not_its_default() {
        let mut synapse = xy_position();
        let pins: Vec<PinId> = synapse.inputs().iter().map(|input| input.id()).collect();
        synapse.input_mut(pins[0]).unwrap().default = "0.5".to_owned();
        synapse.input_mut(pins[1]).unwrap().default = "-1".to_owned();
        let mut bench = Bench::new();
        bench.signals = SignalTable::default();
        chain(&mut bench, &synapse, &[]);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(150.0, 100.0));
    }

    #[test]
    fn a_pulled_stick_keeps_its_last_values_and_carries_on_when_it_is_back() {
        let mut bench = Bench::new();
        chain(&mut bench, &xy_position(), &[]);
        bench.move_axis(1, 0.5);
        bench.frame();
        let before = bench.dot();
        assert_ne!(before, Pos2::new(150.0, 100.0));

        let removed = InputEvent::DeviceRemoved(DeviceKey::new(1));
        bench.signals.apply(removed);
        assert_eq!(bench.frame(), 0, "nothing changed");
        assert_eq!(bench.dot(), before);

        bench.signals.apply(InputEvent::DeviceAdded(DeviceInfo {
            key: DeviceKey::new(1),
            name: "Stick".to_owned(),
            identity: device(),
            axes: vec![0.0, 0.0],
            buttons: vec![false],
        }));
        bench.move_axis(1, -0.5);
        bench.frame();
        assert_ne!(bench.dot(), before);
    }

    #[test]
    fn a_row_whose_device_was_taken_off_keeps_its_formula_and_counts_as_0() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &changer("Move"), &[])[0];
        bench.kinesis(node, |kinesis| kinesis.set_in_synapse("PositionX", true));
        let (stick, port) = bench.axis(1);
        let from = Endpoint { node: stick, port };
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let at = (node, "PositionX");
        let mut synapse = crate::synapse_rows::plug_row(graph, library, at, from, "Axis1").unwrap();
        (synapse.slots).set_formula("PositionX", Some("Axis1 * 0.5 + 0.5"));
        library.insert_synapse(synapse.clone());
        bench.move_axis(1, 1.0);
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(300.0, 100.0));

        bench.vizlet.graph.remove_node(stick).unwrap();
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        assert!(crate::synapse_rows::drop_rows_without_engram(graph, library).is_empty());
        assert_eq!(library.synapse(synapse.id()), Some(&synapse));
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(225.0, 100.0));
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_changed_match_drives_the_drawing_from_the_new_signal_and_none_is_at_rest() {
        let mut synapse = xy_position();
        for pin in synapse.inputs().iter().map(|i| i.id()).collect::<Vec<_>>() {
            synapse.input_mut(pin).unwrap().default = "1".to_owned();
        }
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        let mine = DeviceIdentity::new(0x3344, 0x0194, Some("M1"), "mine");
        bench.signals.apply(InputEvent::DeviceAdded(DeviceInfo {
            key: DeviceKey::new(2),
            name: "Mine".to_owned(),
            identity: mine.clone(),
            axes: vec![0.0, 0.0, 0.0, 1.0],
            buttons: Vec::new(),
        }));
        let node = bench.vizlet.graph.nodes()[0].id;
        let mine = DeviceNode::new(mine, "Mine", 4, 0);
        bench.vizlet.graph.change_device(node, &mine);
        bench.runtime.library_changed();
        bench.frame();
        let at_rest = bench.dot();

        let line = bench.vizlet.graph.lines_to_match(node)[0].1.id;
        let graph = &mut bench.vizlet.graph;
        assert!(graph.set_match(node, line, NonZeroU16::new(4)));
        bench.runtime.library_changed();
        bench.frame();
        assert_ne!(bench.dot(), at_rest);

        assert!(bench.vizlet.graph.set_match(node, line, None));
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(bench.dot(), at_rest, "0, and not the input's default");
    }

    #[test]
    fn slots_change_the_look_and_the_shapes_settings() {
        let mut synapse = xy_position();
        synapse.slots.color = Some("#FF0000".to_owned());
        synapse
            .slots
            .set_formula("Opacity", Some("glia.Opacity / 2"));
        synapse.slots.set_setting("Width", "engram.Width * 3");
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        let dot = bench.vizlet.graph.nodes()[2].id;
        bench.switch_on(dot, "Width");
        bench.frame();
        let layer = &bench.runtime.picture(bench.vizlet.id()).unwrap().layers[0];
        assert_eq!(layer.paint, Paint::Solid(Color32::RED));
        assert_eq!(layer.opacity, 0.5);
        assert_eq!(bench.circles()[0].1, 30.0);
    }

    #[test]
    fn a_glias_opacity_makes_the_drawing_see_through_with_no_switch_on() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("Faint"), &[]);
        bench.glia(nodes[0], |glia| glia.opacity = 0.4);
        bench.frame();
        assert_eq!(bench.opacities(), [0.4]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn one_glia_makes_every_engram_on_its_synapse_see_through_alike() {
        let mut bench = Bench::new();
        let mut synapse = changer("Both");
        synapse.add_object();
        let node = bench.synapse(&synapse);
        for object in synapse.objects() {
            let dot = bench.circle(10.0);
            bench.wire((dot, Port::Fixed), (node, Port::Pin(*object)));
        }
        bench.glia(node, |glia| glia.opacity = 0.5);
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.opacities(), [0.5, 0.5]);
    }

    #[test]
    fn a_signal_drives_the_opacity_never_past_solid_or_nothing() {
        let mut synapse = xy_position();
        synapse.slots.set_formula("Opacity", Some("Axis1"));
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        for (axis, opacity) in [(0.25, 0.25), (-1.0, 0.0), (1.0, 1.0)] {
            bench.move_axis(1, axis);
            bench.frame();
            assert_eq!(bench.opacities(), [opacity], "{axis}");
        }
    }

    #[test]
    fn a_button_on_opacity_switches_between_its_two_values_and_released_follows_the_glia() {
        let mut bench = Bench::new();
        let mut synapse = changer("Glow");
        let fire = synapse.add_input("Fire", ValueType::Boolean);
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.glia(node, |glia| {
            glia.opacity = 0.25;
            glia.set_in_synapse("Opacity", true);
        });
        let formula = Some("Fire ? 1 : glia.Opacity");
        synapse.slots.set_formula("Opacity", formula);
        bench.library.insert_synapse(synapse);
        bench.layers(vec![node]);
        let stick = bench.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 1)));
        let button = Port::Signal(SignalKind::Button, NonZeroU16::MIN);
        bench.wire((stick, button), (node, Port::Pin(fire)));
        for (pressed, opacity) in [(false, 0.25), (true, 1.0), (false, 0.25)] {
            bench.signals.apply(InputEvent::SignalChanged {
                signal: SignalId {
                    device: DeviceKey::new(1),
                    kind: SignalKind::Button,
                    number: NonZeroU16::MIN,
                },
                value: SignalValue::Button(pressed),
            });
            bench.frame();
            assert_eq!(bench.opacities(), [opacity], "pressed: {pressed}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn in_a_chain_the_opacities_of_each_synapses_glia_multiply() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
        for (node, opacity) in nodes.into_iter().zip([0.5, 0.4]) {
            bench.glia(node, |glia| glia.opacity = opacity);
        }
        bench.frame();
        assert_eq!(bench.opacities(), [0.2]);
    }

    /// A shadow `x` right and `y` down, in `color` with the alpha `a`.
    fn shadow(x: f32, y: f32, (r, g, b, a): (u8, u8, u8, u8)) -> Option<Shadow> {
        Some(Shadow {
            offset: Vec2::new(x, y),
            color: Color32::from_rgba_unmultiplied(r, g, b, a),
        })
    }

    #[test]
    fn a_glias_shadow_shows_with_no_switch_on_and_its_values_from_the_glia() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("Shade"), &[]);
        bench.glia(nodes[0], |glia| {
            (glia.shadow_alpha, glia.shadow_x, glia.shadow_y) = (0.5, 5.0, -3.0);
            glia.shadow_colour = Rgba::opaque(0xFF, 0, 0);
        });
        bench.frame();
        assert_eq!(bench.shadows(), [shadow(5.0, -3.0, (0xFF, 0, 0, 128))]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn one_glia_gives_all_its_synapses_drawings_the_same_glow_with_no_switch_on() {
        let mut bench = Bench::new();
        let mut synapse = changer("Both");
        synapse.add_object();
        let node = bench.synapse(&synapse);
        for object in synapse.objects() {
            let dot = bench.circle(10.0);
            bench.wire((dot, Port::Fixed), (node, Port::Pin(*object)));
        }
        bench.glia(node, |glia| {
            (glia.outer_glow, glia.outer_glow_size) = (0.625, 12.0)
        });
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.glows(), [(0..2, 2.5, 12.0, None)], "as 250% was");
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let runs: Vec<_> = (picture.runs())
            .map(|(soft, layers)| (soft.is_some(), layers.len()))
            .collect();
        assert_eq!(runs, [(true, 2)]);
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks(), "nothing moves");
    }

    #[test]
    fn signals_drive_the_glows_amount_colour_and_size_within_their_boxes() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.set_formula("OuterGlow", Some("Axis1 * 2"));
        slots.set_formula("OuterGlowSize", Some("Axis1 * 1000"));
        slots.set_formula(
            "OuterGlowColour",
            Some("Axis1 > 0.2 ? #00FF00FF : glia.OuterGlowColour"),
        );
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        let green = Some(Rgba::opaque(0, 0xFF, 0));
        for (axis, expected) in [
            (0.25, vec![(0..1, 2.0, 100.0, green)]),
            (0.5, vec![(0..1, 4.0, 100.0, green)]),
            // 200% is no stronger than 100%.
            (1.0, vec![(0..1, 4.0, 100.0, green)]),
            (-1.0, vec![]),
        ] {
            bench.move_axis(1, axis);
            bench.frame();
            assert_eq!(bench.glows(), expected, "{axis}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_formula_on_a_glow_without_a_colour_of_its_own_starts_from_the_drawings_as_it_comes_in() {
        let mut red = changer("Red");
        red.slots.color = Some("#FF0000FF".to_owned());
        let mut glows = changer("Glows");
        let formula = Some("glia.OuterGlowColour");
        glows.slots.set_formula("OuterGlowColour", formula);
        glows.slots.set_formula("OuterGlow", Some("1"));
        let mut bench = Bench::new();
        chain(&mut bench, &red, &[glows]);
        bench.frame();
        let red = Some(Rgba::opaque(0xFF, 0, 0));
        assert_eq!(bench.glows(), [(0..1, 4.0, 8.0, red)]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_formula_with_a_glows_old_name_is_a_problem_on_its_row_and_as_a_row() {
        for (field, formula) in [("OuterGlow", "glia.Glow / 2"), ("Glow", "0.5")] {
            let mut synapse = changer("Old");
            synapse.slots.set_formula(field, Some(formula));
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &synapse, &[]);
            if field == "Glow" {
                bench.glia(nodes[0], |_| {});
            }
            bench.frame();
            assert_eq!(bench.problems().len(), 1, "{field}: {:?}", bench.problems());
            assert_eq!(bench.glows(), [], "{field}");
        }
    }

    #[test]
    fn in_a_chain_the_glow_of_the_glia_nearest_the_vizlet_counts() {
        let glows = |amounts: [f64; 2], drives: bool| {
            let mut later = changer("Second");
            if drives {
                later.slots.set_formula("OuterGlow", Some("0"));
            }
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[later]);
            bench.glia(nodes[0], |glia| {
                (glia.outer_glow, glia.outer_glow_size) = (amounts[0], 1.0)
            });
            if !drives {
                bench.glia(nodes[1], |glia| {
                    (glia.outer_glow, glia.outer_glow_size) = (amounts[1], 9.0)
                });
            }
            bench.frame();
            assert_eq!(bench.problems(), []);
            bench.glows()
        };
        assert_eq!(glows([0.25, 0.5], false), [(0..1, 2.0, 9.0, None)]);
        let through = glows([0.25, 0.0], false);
        assert_eq!(through, [(0..1, 1.0, 1.0, None)], "the later has none");
        assert_eq!(glows([0.25, 0.0], true), [], "driven to 0");
    }

    /// The soft effects of the one run of drawings that has any; `NONE` if none has.
    fn soft_of(bench: &Bench) -> SoftEffects {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        assert!(picture.soft.len() <= 1, "{:?}", picture.soft);
        (picture.soft.first()).map_or(SoftEffects::NONE, |(_, soft)| *soft)
    }

    fn size_of(soft: Option<Soft>) -> f32 {
        soft.map_or(0.0, |soft| soft.size)
    }

    #[test]
    fn signals_drive_the_inner_glow_the_fade_and_the_blurs_within_their_boxes() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        for (field, formula) in [
            ("InnerGlow", "Axis1 * 2"),
            ("InnerGlowSize", "Axis1 * 20"),
            ("InnerGlowColour", "Axis1 > 0.2 ? #00FF00FF : #FF0000FF"),
            ("EdgeFade", "Axis1 * 1000"),
            ("Blur", "Axis1 * 8"),
            ("ShadowAlpha", "1"),
            ("ShadowBlur", "Axis1 * 12"),
        ] {
            slots.set_formula(field, Some(formula));
        }
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        bench.move_axis(1, 0.25);
        bench.frame();
        let soft = soft_of(&bench);
        let inner = soft.inner_glow.unwrap();
        assert_eq!((inner.amount, inner.size), (2.0, 5.0));
        assert_eq!(inner.colour, Rgba::opaque(0, 0xFF, 0));
        assert_eq!(size_of(soft.edge_fade), 100.0, "no further than its box");
        assert_eq!((size_of(soft.blur), size_of(soft.shadow_blur)), (2.0, 3.0));
        assert_eq!(soft.of_shadows().unwrap().blur, soft.shadow_blur);
        assert_eq!(soft.of_drawings().unwrap().shadow_blur, None);
        bench.move_axis(1, -1.0);
        bench.frame();
        assert_eq!(soft_of(&bench), SoftEffects::NONE);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn in_a_chain_each_soft_effect_is_that_of_the_glia_nearest_the_vizlet_that_has_it() {
        let soft = |drives: bool| {
            let mut later = changer("Second");
            if drives {
                later.slots.set_formula("Blur", Some("0"));
            }
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[later]);
            bench.glia(nodes[0], |glia| {
                (glia.blur, glia.edge_fade, glia.inner_glow) = (1.0, 2.0, 1.0);
            });
            if !drives {
                bench.glia(nodes[1], |glia| glia.edge_fade = 9.0);
            }
            bench.frame();
            assert_eq!(bench.problems(), []);
            soft_of(&bench)
        };
        let both = soft(false);
        assert_eq!((size_of(both.blur), size_of(both.edge_fade)), (1.0, 9.0));
        assert_eq!(both.inner_glow.unwrap().size, 8.0);
        let driven = soft(true);
        assert_eq!(driven.blur, None, "driven to 0");
        assert_eq!(size_of(driven.edge_fade), 2.0);
    }

    /// What the only drawing is filled with.
    fn fill_of(bench: &Bench) -> starvizion_render::Paint {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        picture.layers[0].paint.clone()
    }

    fn solid(r: u8, g: u8, b: u8) -> starvizion_render::Paint {
        starvizion_render::Paint::Solid(Color32::from_rgb(r, g, b))
    }

    #[test]
    fn a_glias_blend_tint_pulse_and_flicker_show_with_no_switch_on() {
        let mut red = changer("Red");
        red.slots.color = Some("#C80000FF".to_owned());
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &red, &[]);
        bench.glia(nodes[0], |glia| {
            glia.blend_mode = BlendMode::Screen;
            (glia.tint_amount, glia.tint_colour) = (1.0, Rgba::opaque(0, 0, 200));
            // Half see-through: half the tint.
            glia.tint_colour.a = 128;
        });
        bench.frame();
        assert_eq!(soft_of(&bench).blend, BlendMode::Screen);
        assert_eq!(fill_of(&bench), solid(100, 0, 100));
        assert!(!bench.ticks(), "nothing moves");
        assert_eq!(bench.problems(), []);

        for change in [(|glia| glia.pulse_amount = 0.5) as fn(&mut Glia), |glia| {
            glia.flicker = 0.5
        }] {
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("Goes on"), &[]);
            bench.glia(nodes[0], change);
            bench.frame();
            assert!(bench.ticks());
        }
    }

    /// The pulse and the flicker of the only drawing.
    fn dimming_of(bench: &Bench) -> crate::effects::Dimming {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        (picture.effects.first()).map_or(crate::effects::Dimming::NONE, |play| play.dimming)
    }

    #[test]
    fn signals_drive_the_blend_mode_the_tint_the_pulse_and_the_flicker_within_their_boxes() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.color = Some("#C80000FF".to_owned());
        for (field, formula) in [
            ("BlendMode", "Axis1 > 0.2 ? Multiply : glia.BlendMode"),
            ("TintAmount", "Axis1 * 2"),
            ("TintColour", "Axis1 > 0.2 ? #0000C8FF : #FFFFFFFF"),
            ("PulseAmount", "Axis1 * 4"),
            ("PulseSpeed", "Axis1 * 400"),
            ("Flicker", "Axis1"),
        ] {
            slots.set_formula(field, Some(formula));
        }
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        bench.move_axis(1, 0.25);
        bench.frame();
        assert_eq!(bench.problems(), []);
        assert_eq!(soft_of(&bench).blend, BlendMode::Multiply);
        assert_eq!(fill_of(&bench), solid(100, 0, 100));
        let dimming = dimming_of(&bench);
        let pulse = dimming.pulse.unwrap();
        assert_eq!((pulse.amount, pulse.speed), (1.0, 10.0));
        assert_eq!(dimming.flicker, Some(0.25));

        bench.move_axis(1, -1.0);
        bench.frame();
        assert_eq!(soft_of(&bench), SoftEffects::NONE);
        assert_eq!(fill_of(&bench), solid(200, 0, 0));
        assert!(dimming_of(&bench).is_none());
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn in_a_chain_the_blend_tint_pulse_and_flicker_nearest_the_vizlet_count() {
        let shown = |later: &dyn Fn(&mut Glia)| {
            let mut red = changer("First");
            red.slots.color = Some("#C80000FF".to_owned());
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &red, &[changer("Second")]);
            bench.glia(nodes[0], |glia| {
                glia.blend_mode = BlendMode::Add;
                (glia.tint_amount, glia.tint_colour) = (1.0, Rgba::opaque(0, 200, 0));
                (glia.pulse_amount, glia.pulse_speed, glia.flicker) = (0.5, 2.0, 0.25);
            });
            bench.glia(nodes[1], |glia| later(glia));
            bench.frame();
            assert_eq!(bench.problems(), []);
            let dimming = dimming_of(&bench);
            let pulse = dimming.pulse.map(|pulse| (pulse.amount, pulse.speed));
            let blend = soft_of(&bench).blend;
            (blend, fill_of(&bench), pulse, dimming.flicker)
        };
        let of_first = (
            BlendMode::Add,
            solid(0, 200, 0),
            Some((0.5, 2.0)),
            Some(0.25),
        );
        assert_eq!(shown(&|_| ()), of_first, "the later has none");
        let both = shown(&|glia| {
            glia.blend_mode = BlendMode::Screen;
            (glia.tint_amount, glia.tint_colour) = (1.0, Rgba::opaque(0, 0, 200));
            (glia.pulse_amount, glia.flicker) = (1.0, 0.75);
        });
        let of_second = (
            BlendMode::Screen,
            solid(0, 0, 200),
            Some((1.0, 1.0)),
            Some(0.75),
        );
        assert_eq!(both, of_second);
        let held = shown(&|glia| {
            for field in ["BlendMode", "TintAmount", "PulseAmount", "Flicker"] {
                glia.set_in_synapse(field, true);
            }
        });
        let none = (BlendMode::Normal, solid(200, 0, 0), None, None);
        assert_eq!(held, none, "In Synapse it is the later's, also at 0");
    }

    #[test]
    fn a_shadows_blur_goes_with_the_shadow_that_counts() {
        let blur = |alphas: [f64; 2], blurs: [f64; 2]| {
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
            for (node, (alpha, blur)) in nodes.into_iter().zip(alphas.into_iter().zip(blurs)) {
                bench.glia(node, |glia| {
                    (glia.shadow_alpha, glia.shadow_blur) = (alpha, blur);
                });
            }
            bench.frame();
            size_of(soft_of(&bench).shadow_blur)
        };
        assert_eq!(blur([0.6, 0.6], [5.0, 7.0]), 7.0);
        assert_eq!(blur([0.6, 0.0], [5.0, 7.0]), 5.0, "the later has no shadow");
        assert_eq!(blur([0.6, 0.6], [5.0, 0.0]), 0.0, "the later's is sharp");
        assert_eq!(blur([0.0, 0.0], [5.0, 7.0]), 0.0, "no shadow, no blur");
    }

    #[test]
    fn a_new_glia_and_a_new_kinesis_change_nothing() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("Plain"), &[]);
        bench.frame();
        let layers = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let soft = picture.soft.clone();
            (picture.layers.clone(), picture.effects.clone(), soft)
        };
        let before = layers(&bench);
        bench.glia(nodes[0], |_| {});
        bench.kinesis(nodes[0], |_| {});
        bench.frame();
        assert_eq!(layers(&bench), before);
        assert!(!bench.ticks());
    }

    #[test]
    fn one_glia_gives_every_engram_on_its_synapse_the_same_shadow() {
        let mut bench = Bench::new();
        let mut synapse = changer("Both");
        synapse.add_object();
        let node = bench.synapse(&synapse);
        for object in synapse.objects() {
            let dot = bench.circle(10.0);
            bench.wire((dot, Port::Fixed), (node, Port::Pin(*object)));
        }
        bench.glia(node, |glia| {
            (glia.shadow_alpha, glia.shadow_x) = (0.6, 4.0);
        });
        bench.layers(vec![node]);
        bench.frame();
        let alike = shadow(4.0, 2.0, (0, 0, 0, 153));
        assert_eq!(bench.shadows(), [alike, alike]);
    }

    #[test]
    fn signals_drive_the_shadows_alpha_offset_and_colour_its_alpha_never_past_its_colours() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.set_formula("ShadowAlpha", Some("Axis1"));
        slots.set_formula("ShadowX", Some("Axis1 * 10"));
        slots.set_formula(
            "ShadowColour",
            Some("Axis1 > 0 ? #00FF00FF : glia.ShadowColour"),
        );
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        for (axis, expected) in [
            (0.5, shadow(5.0, 2.0, (0, 0xFF, 0, 128))),
            (1.0, shadow(10.0, 2.0, (0, 0xFF, 0, 255))),
            (-1.0, None),
        ] {
            bench.move_axis(1, axis);
            bench.frame();
            assert_eq!(bench.shadows(), [expected], "{axis}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn in_a_chain_the_shadow_of_the_glia_nearest_the_vizlet_counts() {
        let shadows = |alphas: [f64; 2], drives: bool| {
            let mut later = changer("Second");
            if drives {
                later.slots.set_formula("ShadowAlpha", Some("0"));
            }
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[later]);
            bench.glia(nodes[0], |glia| {
                (glia.shadow_alpha, glia.shadow_x) = (alphas[0], 1.0);
            });
            if !drives {
                bench.glia(nodes[1], |glia| {
                    (glia.shadow_alpha, glia.shadow_x) = (alphas[1], 9.0);
                });
            }
            bench.frame();
            assert_eq!(bench.problems(), []);
            bench.shadows()
        };
        let black = (0, 0, 0, 153);
        assert_eq!(shadows([0.6, 0.6], false), [shadow(9.0, 2.0, black)]);
        assert_eq!(shadows([0.0, 0.6], false), [shadow(9.0, 2.0, black)]);
        let through = shadows([0.6, 0.0], false);
        assert_eq!(through, [shadow(1.0, 2.0, black)], "the later has none");
        assert_eq!(shadows([0.6, 0.0], true), [None], "driven to 0");
    }

    #[test]
    fn a_glias_gradient_shows_with_no_switch_on_mixed_into_the_colour_a_synapse_gives() {
        let mut red = changer("Red");
        red.slots.color = Some("#FF0000".to_owned());
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &red, &[]);
        bench.glia(nodes[0], |glia| {
            glia.gradient.amount = 0.5;
            glia.gradient.start = Rgba::opaque(0, 0, 0xFF);
        });
        bench.frame();
        let Paint::Gradient(gradient) = colour(&bench) else {
            panic!("no gradient");
        };
        assert_eq!(gradient.stops.len(), 4);
        assert_eq!(gradient.stops[0].color, Color32::from_rgb(128, 0, 128));
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks(), "nothing moves");
    }

    #[test]
    fn in_a_chain_the_gradient_of_the_glia_nearest_the_vizlet_counts() {
        let start = |amounts: [f64; 2]| {
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
            let starts = [Rgba::opaque(0xFF, 0, 0), Rgba::opaque(0, 0, 0xFF)];
            for ((node, amount), start) in nodes.into_iter().zip(amounts).zip(starts) {
                bench.glia(node, |glia| {
                    (glia.gradient.amount, glia.gradient.start) = (amount, start);
                });
            }
            bench.frame();
            match colour(&bench) {
                Paint::Gradient(gradient) => Some(gradient.stops[0].color),
                Paint::Solid(_) => None,
            }
        };
        assert_eq!(start([1.0, 1.0]), Some(Color32::BLUE));
        assert_eq!(start([1.0, 0.0]), Some(Color32::RED), "the later has none");
        assert_eq!(start([0.0, 0.0]), None);
    }

    /// The gradient the first drawing is in: each stop's place, in percent, and its colour.
    fn stops(bench: &Bench) -> Option<Vec<(f32, Color32)>> {
        let Paint::Gradient(gradient) = colour(bench) else {
            return None;
        };
        let stops = gradient.stops.iter();
        Some(
            stops
                .map(|stop| ((stop.position * 100.0).round(), stop.color))
                .collect(),
        )
    }

    #[test]
    fn an_axis_moves_one_stop_of_the_gradient_also_past_another_and_the_rest_stays() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.set_formula("GradientAmount", Some("1"));
        slots.set_formula("GradientStop1Place", Some("0.5 + Axis1 / 2"));
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        let [red, amber, green, blue] = [
            (0xFF, 0x3B, 0x3B),
            (0xFF, 0xB3, 0x1A),
            (0x3D, 0xD6, 0x8C),
            (0x3D, 0x9B, 0xFF),
        ]
        .map(|(r, g, b)| Color32::from_rgb(r, g, b));
        for (axis, middle) in [
            (0.0, [(50.0, amber), (65.0, green)]),
            (0.6, [(65.0, green), (80.0, amber)]),
            (1.0, [(65.0, green), (99.0, amber)]),
            (-1.0, [(1.0, amber), (65.0, green)]),
        ] {
            bench.move_axis(1, axis);
            bench.frame();
            let [second, third] = middle;
            let expected = vec![(0.0, red), second, third, (100.0, blue)];
            assert_eq!(stops(&bench), Some(expected), "{axis}");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn an_axis_drives_the_gradients_amount_and_formulas_its_type_and_colours() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.set_formula("Colour", Some("#000000"));
        slots.set_formula("GradientAmount", Some("Axis1"));
        slots.set_formula("GradientType", Some("Axis1 > 0.9 ? Radial : Linear"));
        slots.set_formula(
            "GradientStartColour",
            Some("Axis1 > 0.9 ? glia.GradientEndColour : #FFFFFF"),
        );
        let mut bench = Bench::new();
        chain(&mut bench, &synapse, &[]);
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(stops(&bench).unwrap()[0].1, Color32::from_gray(128));
        bench.move_axis(1, 1.0);
        bench.frame();
        let end = Color32::from_rgb(0x3D, 0x9B, 0xFF);
        assert_eq!(stops(&bench).unwrap()[0].1, end);
        let Paint::Gradient(gradient) = colour(&bench) else {
            panic!("no gradient");
        };
        assert_eq!(gradient.spread, starvizion_render::Spread::Radial);
        bench.move_axis(1, -1.0);
        bench.frame();
        assert_eq!(stops(&bench), None);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_gradient_in_the_synapse_with_nothing_on_its_rows_is_the_glias() {
        let drawn = |switch: bool, later: f64| {
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
            bench.glia(nodes[0], |glia| glia.gradient.amount = 1.0);
            bench.glia(nodes[1], |glia| {
                glia.gradient.amount = later;
                glia.gradient.start = Rgba::WHITE;
                glia.set_in_synapse(FIELD_GRADIENT, switch);
            });
            bench.frame();
            assert_eq!(bench.problems(), []);
            stops(&bench)
        };
        assert!(drawn(true, 0.5).is_some());
        assert_eq!(drawn(true, 0.5), drawn(false, 0.5));
        assert!(drawn(false, 0.0).is_some(), "the earlier one's");
        assert_eq!(drawn(true, 0.0), None, "the later Synapse's, also at 0");
    }

    /// What the gradient of each drawing lies over, back to front: a part of the window, or `None` for itself.
    fn lies_over(bench: &Bench) -> Vec<Option<Rect>> {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let layers = picture.layers.iter();
        layers
            .map(|layer| match &layer.paint {
                Paint::Gradient(gradient) => gradient.over,
                Paint::Solid(_) => panic!("no gradient"),
            })
            .collect()
    }

    fn whole_window(width: f32, height: f32) -> Option<Rect> {
        Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height)))
    }

    const YELLOW: Rgba = Rgba::opaque(255, 255, 0);
    const GREEN: Rgba = Rgba::opaque(0, 255, 0);

    /// Red, yellow, green in the middle, yellow, red: from the top of the Vizlet to its bottom.
    fn alans_gradient(gradient: &mut starvizion_model::Gradient) {
        gradient.amount = 1.0;
        gradient.angle = 90.0;
        gradient.over = GradientOver::Vizlet;
        gradient.add_stop(0.75);
        (gradient.start, gradient.end) = (Rgba::opaque(255, 0, 0), Rgba::opaque(255, 0, 0));
        for (number, place, colour) in [(1, 0.25, YELLOW), (2, 0.5, GREEN), (3, 0.75, YELLOW)] {
            let stop = StopAt::Middle(number);
            gradient.move_stop(stop, place);
            *gradient.colour_mut(stop).unwrap() = colour;
        }
    }

    /// The colour of [`alans_gradient`] so far down, from 0 at the top to 1.
    fn alans_colour(down: f32) -> [f32; 3] {
        let out = (down - 0.5).abs() * 2.0;
        match out {
            ..0.5 => [out * 510.0, 255.0, 0.0],
            _ => [255.0, (1.0 - out) * 510.0, 0.0],
        }
    }

    // WHY: read from the picture of its card, so what is seen is tested from the stick to the pixels.
    #[test]
    fn alans_bar_uncovers_a_gradient_that_stays_where_it_is() {
        for in_synapse in [false, true] {
            let mut synapse = xy_position();
            let slots = &mut synapse.slots;
            slots.set_formula("PositionX", None);
            slots.set_formula("PositionY", Some("Axis1 / 2"));
            slots.set_formula("Height", Some("abs(Axis1) * VizletHeight / 2"));
            let mut bench = Bench::new();
            let preset = Preset::named("Rectangle").unwrap();
            let mut bar = Engram::new("Bar", preset, Look::solid(Rgba::WHITE));
            bar.set_number("Width", 60.0);
            bar.set_in_synapse("Height", true);
            let id = bar.id();
            bench.library.insert_engram(bar);
            let bar = bench.add(NodeKind::Engram(id));
            let node = bench.synapse(&synapse);
            let (stick, axis) = bench.axis(1);
            let input = synapse.inputs()[0].id();
            bench.wire((stick, axis), (node, Port::Pin(input)));
            bench.wire((bar, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
            bench.glia(node, |glia| {
                alans_gradient(&mut glia.gradient);
                glia.set_in_synapse(FIELD_GRADIENT, in_synapse);
            });
            bench.layers(vec![node]);

            let context = eframe::egui::Context::default();
            for value in [-1.0, -0.6, -0.2, 0.3, 0.75, 1.0] {
                bench.move_axis(1, value);
                bench.frame();
                assert_eq!(bench.problems(), []);
                let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
                let fonts = crate::fonts::SystemFonts::none();
                let still =
                    crate::still::draw(&context, &fonts, picture, (bench.vizlet.window.size, 1.0));
                let [width, height] = still.size;
                let ends = [100.0, 100.0 + value as f32 * 100.0];
                let (top, bottom) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
                for y in (0..height).step_by(3) {
                    // WHY: a still of this window is a little smaller than the window itself.
                    let down = (y as f32 + 0.5) * 200.0 / height as f32;
                    let pixel = still.pixels[y * width + width / 2];
                    if down < top - 2.0 || down > bottom + 2.0 {
                        assert_eq!(pixel, Color32::TRANSPARENT, "{value}, {y}");
                    } else if down > top + 2.0 && down < bottom - 2.0 {
                        let expected = alans_colour(down / 200.0);
                        let found = [pixel.r(), pixel.g(), pixel.b()].map(f32::from);
                        let mut pairs = found.into_iter().zip(expected);
                        let alike = pairs.all(|(found, expected)| (found - expected).abs() < 4.0);
                        assert!(alike, "{value}, {y}: {found:?}, not {expected:?}");
                    }
                }
            }
            bench.frame();
            assert_eq!(bench.frame(), 0, "nothing to do while the stick is still");
            assert!(!bench.ticks());
        }
    }

    #[test]
    fn a_signal_stretches_the_gradient_over_the_vizlet_and_it_follows_the_windows_size() {
        let mut synapse = xy_position();
        let slots = &mut synapse.slots;
        slots.set_formula("GradientAmount", Some("1"));
        slots.set_formula(
            "GradientOver",
            Some("Axis1 > 0.5 ? Vizlet : glia.GradientOver"),
        );
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &synapse, &[]);
        bench.frame();
        assert_eq!(lies_over(&bench), [None]);
        bench.move_axis(1, 1.0);
        bench.frame();
        assert_eq!(lies_over(&bench), [whole_window(300.0, 200.0)]);
        bench.vizlet.window.size = WindowSize::new(500.0, 100.0).unwrap();
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(lies_over(&bench), [whole_window(500.0, 100.0)]);
        assert_eq!(bench.problems(), []);

        let mut preview = Runtime::default();
        let size = WindowSize::new(1000.0, 400.0).unwrap();
        bench.preview(&mut preview, nodes[0], size);
        let picture = preview.picture(bench.vizlet.id()).unwrap();
        let Paint::Gradient(gradient) = &picture.layers[0].paint else {
            panic!("no gradient");
        };
        assert_eq!(gradient.over, whole_window(1000.0, 400.0));
    }

    #[test]
    fn what_a_gradient_is_stretched_over_goes_with_it_and_a_later_kinesis_does_not_move_it() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
        bench.glia(nodes[0], |glia| {
            glia.gradient.amount = 1.0;
            glia.gradient.over = GradientOver::Vizlet;
        });
        bench.kinesis(nodes[1], |kinesis| {
            kinesis.position_x = 0.5;
            kinesis.rotation = 30.0;
        });
        let later = bench.glia(nodes[1], |_| {});
        bench.frame();
        assert_eq!(lies_over(&bench), [whole_window(300.0, 200.0)]);

        let NodeKind::Glia(id) = bench.vizlet.graph.node(later).unwrap().kind else {
            panic!("not a Glia");
        };
        let mut glia = bench.library.glia(id).unwrap().clone();
        glia.gradient.amount = 1.0;
        bench.library.insert_glia(glia);
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(lies_over(&bench), [None], "the later one's own");
    }

    #[test]
    fn copies_share_the_gradient_over_the_vizlet_until_the_box_gives_one_its_own() {
        let mut bench = Bench::new();
        let text = "Dot * 2\n  OffsetX = copy * 40\n  GradientOver = copy == 1 ? Shape : Vizlet";
        let (node, _) = copying(&mut bench, "Dot * 2\n  OffsetX = copy * 40", 1);
        bench.glia(node, |glia| {
            glia.gradient.amount = 1.0;
            glia.gradient.over = GradientOver::Vizlet;
            glia.set_in_synapse(FIELD_GRADIENT, true);
        });
        bench.frame();
        let window = whole_window(300.0, 200.0);
        assert_eq!(lies_over(&bench), [window, window]);
        bench.edit_synapse(node, |synapse| synapse.copies.text = text.to_owned());
        bench.frame();
        assert_eq!(bench.problems(), []);
        assert_eq!(lies_over(&bench), [None, window]);
    }

    #[test]
    fn the_multiplier_box_gives_each_copy_a_gradient_of_its_own() {
        let mut bench = Bench::new();
        let text = "Dot * 2\n  GradientAmount = 1\n  GradientStop1Place = copy / 10";
        let (node, _) = copying(&mut bench, text, 1);
        bench.glia(node, |glia| glia.set_in_synapse(FIELD_GRADIENT, true));
        bench.frame();
        assert_eq!(bench.problems(), []);
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let places: Vec<f32> = (picture.layers.iter())
            .map(|layer| match &layer.paint {
                Paint::Gradient(gradient) => (gradient.stops[1].position * 100.0).round(),
                Paint::Solid(_) => panic!("no gradient"),
            })
            .collect();
        assert_eq!(places, [10.0, 20.0]);
    }

    #[test]
    fn in_a_chain_the_wave_of_the_kinesis_nearest_the_vizlet_counts() {
        let height = |later: Option<&str>, own: f64| {
            let mut second = changer("Second");
            second.slots.set_formula("Wave", later);
            let mut bench = Bench::new();
            let nodes = chain(&mut bench, &changer("First"), &[second]);
            bench.kinesis(nodes[0], |kinesis| kinesis.wave = 4.0);
            if later.is_none() {
                bench.kinesis(nodes[1], |kinesis| kinesis.wave = own);
            }
            bench.frame();
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let height = picture.effects[0].effects.wave.unwrap().height;
            (height, bench.ticks())
        };
        assert_eq!(height(None, 7.0), (7.0, true));
        assert_eq!(height(None, 0.0), (4.0, true), "the later has none");
        assert_eq!(height(Some("0"), 0.0), (0.0, false), "driven to 0");
    }

    #[test]
    fn a_slot_drives_the_gap_between_an_outlines_dashes_never_below_nothing() {
        let mut synapse = xy_position();
        synapse
            .slots
            .set_setting("DashSpacing", "engram.DashSpacing * 2 + 1");
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &synapse, &[]);
        let dot = bench.vizlet.graph.nodes()[2].id;
        let NodeKind::Engram(id) = bench.vizlet.graph.node(dot).unwrap().kind else {
            panic!("not an Engram");
        };
        let mut engram = bench.library.engram(id).unwrap().clone();
        engram.look.outline = true;
        engram.look.outline_style = starvizion_model::OutlineStyle::Dashed;
        bench.library.insert_engram(engram);
        bench.switch_on(dot, "DashSpacing");
        bench.frame();
        let spacing = |bench: &Bench| {
            let layer = &bench.runtime.picture(bench.vizlet.id()).unwrap().layers[0];
            layer.outline.as_ref().unwrap().spacing
        };
        assert_eq!(spacing(&bench), 9.0);

        bench.edit_synapse(nodes[0], |synapse| {
            synapse.slots.set_setting("DashSpacing", "-5");
        });
        bench.frame();
        assert_eq!(spacing(&bench), 0.0);
    }

    #[test]
    fn a_button_turns_a_solid_outline_dashed_and_a_mistyped_option_is_listed() {
        use starvizion_render::OutlineStyle as Drawn;
        let mut synapse = changer("Fire");
        let fire = synapse.add_input("Fire", ValueType::Boolean);
        // WHY: what the two pickers make, Released Solid and Pressed Dashed (`button_values`).
        let picked = "Fire ? Dashed : Solid";
        synapse.slots.set_formula("OutlineStyle", Some(picked));
        let mut bench = Bench::new();
        let dot = bench.circle(10.0);
        let NodeKind::Engram(id) = bench.vizlet.graph.node(dot).unwrap().kind else {
            panic!("not an Engram");
        };
        let mut engram = bench.library.engram(id).unwrap().clone();
        engram.look.outline = true;
        bench.library.insert_engram(engram);
        let node = bench.synapse(&synapse);
        let stick = bench.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 1)));
        let button = Port::Signal(SignalKind::Button, NonZeroU16::MIN);
        bench.wire((stick, button), (node, Port::Pin(fire)));
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let style = |bench: &Bench| {
            let layer = &bench.runtime.picture(bench.vizlet.id()).unwrap().layers[0];
            layer.outline.as_ref().unwrap().style
        };
        let press = |bench: &mut Bench, pressed: bool| {
            bench.signals.apply(InputEvent::SignalChanged {
                signal: SignalId {
                    device: DeviceKey::new(1),
                    kind: SignalKind::Button,
                    number: NonZeroU16::MIN,
                },
                value: SignalValue::Button(pressed),
            });
            bench.frame();
        };
        bench.frame();
        assert_eq!(
            style(&bench),
            Drawn::Solid,
            "switched off, the Engram's own"
        );

        bench.switch_on(dot, "OutlineStyle");
        press(&mut bench, true);
        assert_eq!(style(&bench), Drawn::Dashed);
        press(&mut bench, false);
        assert_eq!(style(&bench), Drawn::Solid);

        bench.edit_synapse(node, |synapse| {
            let typed = Some("Fire ? Dotted : engram.OutlineStyle");
            synapse.slots.set_formula("OutlineStyle", typed);
        });
        press(&mut bench, true);
        assert_eq!(style(&bench), Drawn::Dotted, "with a formula");
        assert_eq!(bench.problems(), []);

        bench.edit_synapse(node, |synapse| {
            synapse
                .slots
                .set_formula("OutlineStyle", Some("Fire ? Dashd : Solid"));
        });
        bench.frame();
        assert_eq!(style(&bench), Drawn::Solid, "the Engram's own again");
        let messages: Vec<String> = bench.problems().into_iter().map(|p| p.message).collect();
        assert_eq!(
            messages,
            [
                "OutlineStyle: `Dashd` is not an option of OutlineStyle; write Solid, Dashed or Dotted"
            ]
        );
    }

    /// The points of the lines of the only drawing, a Grid.
    fn grid_lines(bench: &Bench) -> Vec<Vec<Pos2>> {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let [layer] = picture.layers.as_slice() else {
            panic!("not one drawing");
        };
        let Primitive::Figure { figure } = &layer.primitive else {
            panic!("not a Grid");
        };
        let lines = figure.strokes.iter();
        lines.map(|line| line.points.clone()).collect()
    }

    #[test]
    fn a_grid_straight_into_the_vizlet_fills_the_window_and_follows_its_size() {
        let mut bench = Bench::new();
        let mut grid = Engram::new(
            "Back",
            Preset::named("Grid").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        grid.set_number("Columns", 5.0);
        grid.set_number("Rows", 5.0);
        let id = grid.id();
        bench.library.insert_engram(grid);
        let engram = bench.add(NodeKind::Engram(id));
        bench.layers(vec![engram]);
        for (width, height) in [(300.0, 200.0), (1000.0, 100.0), (250.0, 640.0)] {
            bench.resize(width, height);
            bench.frame();
            let lines = grid_lines(&bench);
            for i in 0..4 {
                let part = (i + 1) as f32 / 5.0;
                let (down, across) = (&lines[i], &lines[4 + i]);
                assert!((down[0].x - width * part).abs() < 0.01, "{down:?}");
                assert_eq!((down[0].y, down[1].y), (0.0, height));
                assert!((across[0].y - height * part).abs() < 0.01, "{across:?}");
                assert_eq!((across[0].x, across[1].x), (0.0, width));
            }
            let border = eframe::egui::Rect::from_points(&lines[8]);
            let window =
                eframe::egui::Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(width, height));
            assert_eq!(border, window.shrink(0.5), "all of it is inside");
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_synapse_picks_a_grids_style_and_size_and_they_go_back_without_it() {
        let mut bench = Bench::new();
        let mut grid = Engram::new(
            "Back",
            Preset::named("Grid").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        for name in ["GridStyle", "GridSize", "Columns"] {
            grid.set_in_synapse(name, true);
        }
        let id = grid.id();
        bench.library.insert_engram(grid);
        let engram = bench.add(NodeKind::Engram(id));
        let mut synapse = changer("Picks");
        let fire = synapse.add_input("Fire", ValueType::Boolean);
        for (field, formula) in [
            ("GridStyle", "Fire ? Polar : Lines"),
            ("GridSize", "Fire ? Pixels : Fill"),
            ("Columns", "engram.Columns / 2"),
        ] {
            synapse.slots.set_formula(field, Some(formula));
        }
        let node = bench.synapse(&synapse);
        let object = Port::Pin(synapse.objects()[0]);
        bench.wire((engram, Port::Fixed), (node, object));
        let device = bench.axis(1).0;
        let button = Port::Signal(SignalKind::Button, NonZeroU16::new(1).unwrap());
        bench.wire((device, button), (node, Port::Pin(fire)));
        bench.layers(vec![node]);
        for pressed in [false, true, false] {
            press(&mut bench, pressed);
            let lines = grid_lines(&bench);
            // 8 spokes and 4 rings; 2 lines down of 3 columns, 5 across and the border.
            assert_eq!(lines.len(), if pressed { 12 } else { 8 });
            let all = eframe::egui::Rect::from_points(&lines.concat());
            let size = if pressed {
                (120.0, 120.0)
            } else {
                (300.0, 200.0)
            };
            assert!(
                (all.size() - eframe::egui::vec2(size.0, size.1)).length() < 0.1,
                "{all:?}"
            );
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_line_and_a_text_have_their_lists_driven_and_keep_them_without_a_formula() {
        let mut bench = Bench::new();
        let mut line = Engram::new(
            "Line",
            Preset::named("Line").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        line.set_in_synapse("EndCaps", true);
        line.set_option("EndCaps", "Square");
        let mut label = Engram::new(
            "Label",
            Preset::named("Text box").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        label.set_in_synapse("LinesAlign", true);
        let mut synapse = changer("Lists");
        synapse.add_object();
        synapse.slots.set_formula("EndCaps", Some("Flat"));
        synapse.slots.set_formula("LinesAlign", Some("Right"));
        let node = bench.synapse(&synapse);
        for (engram, object) in [line, label].into_iter().zip(synapse.objects().to_vec()) {
            let id = engram.id();
            bench.library.insert_engram(engram);
            let engram = bench.add(NodeKind::Engram(id));
            bench.wire((engram, Port::Fixed), (node, Port::Pin(object)));
        }
        bench.layers(vec![node]);
        bench.frame();

        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let caps = picture
            .layers
            .iter()
            .find_map(|layer| match &layer.primitive {
                Primitive::Figure { figure } => Some(figure.strokes[0].caps),
                _ => None,
            });
        let alignment = picture
            .layers
            .iter()
            .find_map(|layer| match &layer.primitive {
                Primitive::Text { alignment, .. } => Some(alignment.x()),
                _ => None,
            });
        assert_eq!(caps, Some(starvizion_render::Caps::Flat));
        assert_eq!(alignment, Some(eframe::egui::Align::RIGHT));

        bench.edit_synapse(node, |synapse| {
            synapse.slots.set_formula("EndCaps", None);
            synapse.slots.set_formula("LinesAlign", None);
        });
        bench.frame();
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let caps = picture
            .layers
            .iter()
            .find_map(|layer| match &layer.primitive {
                Primitive::Figure { figure } => Some(figure.strokes[0].caps),
                _ => None,
            });
        assert_eq!(caps, Some(starvizion_render::Caps::Square), "its own again");
    }

    #[test]
    fn an_engram_wired_straight_in_is_centred_and_layers_go_bottom_first() {
        let mut bench = Bench::new();
        let (small, large) = (bench.circle(5.0), bench.circle(50.0));
        bench.layers(vec![small, large]);
        bench.frame();
        let centre = Pos2::new(150.0, 100.0);
        assert_eq!(bench.circles(), [(centre, 50.0), (centre, 5.0)]);
    }

    #[test]
    fn one_engram_is_drawn_twice_through_two_synapses() {
        let mut bench = Bench::new();
        let dot = bench.circle(5.0);
        let nodes = ["10", "20"].map(|x| {
            let mut synapse = changer("Mover");
            synapse.slots.set_formula("PositionX", Some(x));
            let node = bench.synapse(&synapse);
            bench.edit_kinesis(node, |kinesis| kinesis.x_units = Units::Pixels);
            bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
            node
        });
        bench.layers(nodes.to_vec());
        bench.frame();
        let across: Vec<f32> = bench.circles().iter().map(|circle| circle.0.x).collect();
        assert_eq!(across, [170.0, 160.0]);
    }

    #[test]
    fn three_engrams_and_two_synapses_draw_in_the_order_of_the_list() {
        let mut bench = Bench::new();
        let engrams = [1.0, 2.0, 3.0].map(|radius| bench.circle(radius));
        let synapses = [4.0, 5.0].map(|radius| {
            let changer = changer("Changer");
            let (dot, node) = (bench.circle(radius), bench.synapse(&changer));
            bench.wire((dot, Port::Fixed), (node, Port::Pin(changer.objects()[0])));
            node
        });
        bench.layers([&synapses[..], &engrams].concat());
        // Drawn back to front, so the bottom of the list comes first.
        let drawn = |bench: &mut Bench| -> Vec<f32> {
            bench.runtime.library_changed();
            bench.frame();
            bench.circles().iter().map(|circle| circle.1).collect()
        };
        assert_eq!(drawn(&mut bench), [3.0, 2.0, 1.0, 5.0, 4.0]);

        let graph = &mut bench.vizlet.graph;
        assert!(graph.move_layer(engrams[2], 0));
        assert_eq!(
            drawn(&mut bench),
            [2.0, 1.0, 5.0, 4.0, 3.0],
            "an Engram above both Synapses"
        );

        assert!(bench.vizlet.graph.remove_layer(synapses[1]));
        assert_eq!(drawn(&mut bench), [2.0, 1.0, 4.0, 3.0]);
    }

    /// The words of the Text at the back of the bench's picture: how they show this frame.
    fn letters(bench: &Bench) -> starvizion_render::Letters {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        match &picture.layers[0].primitive {
            Primitive::Text { letters, .. } => *letters,
            other => panic!("not text: {other:?}"),
        }
    }

    #[test]
    fn a_typewriter_on_a_kinesis_types_a_text_drawing_every_frame_until_done() {
        let mut bench = Bench::new();
        let preset = Preset::named("Text box").unwrap();
        let mut engram = Engram::new("Typed", preset, Look::solid(Rgba::WHITE));
        engram.text_mut().unwrap().content = "o7 Cmdr".to_owned();
        let id = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(id));
        let synapse = changer("Types");
        let node = bench.synapse(&synapse);
        bench.kinesis(node, |kinesis| {
            kinesis.typewriter = 25.0;
        });
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let shown = |bench: &Bench| {
            let letters = letters(bench);
            letters.arriving.map(|arriving| arriving.reached)
        };

        bench.frame();
        assert_eq!(shown(&bench), Some(0.0));
        assert!(bench.ticks(), "typing draws every frame");
        bench.frame();
        assert_eq!(
            shown(&bench),
            Some(2.0),
            "a tenth of a second at 25 a second"
        );
        for _ in 0..3 {
            bench.frame();
        }
        assert_eq!(shown(&bench), None);
        assert!(!bench.ticks(), "done typing, nothing left to draw");

        bench.edit_kinesis(node, |kinesis| kinesis.rotation = 10.0);
        bench.frame();
        assert_eq!(
            shown(&bench),
            None,
            "a change to the graph does not type it again"
        );
    }

    #[test]
    fn a_button_starts_and_stops_a_wave_through_a_formula_and_at_0_nothing_redraws() {
        let mut synapse = changer("Bob");
        let fire = synapse.add_input("Fire", ValueType::Boolean);
        synapse.slots.set_formula("Wave", Some("Fire ? 4 : 0"));
        let mut bench = Bench::new();
        let dot = bench.circle(10.0);
        let node = bench.synapse(&synapse);
        let stick = bench.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 1)));
        let button = Port::Signal(SignalKind::Button, NonZeroU16::MIN);
        bench.wire((stick, button), (node, Port::Pin(fire)));
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);
        let press = |bench: &mut Bench, pressed: bool| {
            bench.signals.apply(InputEvent::SignalChanged {
                signal: SignalId {
                    device: DeviceKey::new(1),
                    kind: SignalKind::Button,
                    number: NonZeroU16::MIN,
                },
                value: SignalValue::Button(pressed),
            });
            bench.frame();
        };
        let offset = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            picture.layers[0].motion.offset.y
        };
        bench.frame();
        assert_eq!(offset(&bench), 0.0);
        assert!(!bench.ticks(), "a Wave of 0 does not move or redraw");

        press(&mut bench, true);
        assert!(bench.ticks(), "the button starts it");
        let moved = [offset(&bench), {
            bench.frame();
            offset(&bench)
        }];
        assert_ne!(moved[0], moved[1], "it moves from frame to frame");
        assert!(moved.iter().all(|y| y.abs() <= 4.0));

        press(&mut bench, false);
        assert_eq!(offset(&bench), 0.0);
        assert!(!bench.ticks(), "and stops it");
    }

    #[test]
    fn a_later_synapses_fade_in_reaches_a_drawing_whose_own_synapse_has_none() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &changer("First"), &[changer("Second")]);
        bench.kinesis(nodes[1], |kinesis| kinesis.fade_in = 0.5);
        bench.frame();
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        assert_eq!(picture.effects[0].effects.fade_in, Some(0.5));
        assert!(picture.layers[0].motion.fade < 1.0, "it fades in");
        assert!(bench.ticks());
        for _ in 0..5 {
            bench.frame();
        }
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        assert_eq!(picture.layers[0].motion.fade, 1.0);
        assert!(!bench.ticks(), "faded in, nothing left to draw");
    }

    /// A button, on a stick of its own, into the input `Fire` of `synapse`.
    fn wire_button(bench: &mut Bench, synapse: &Synapse, node: NodeId) {
        let stick = bench.add(NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 1)));
        let button = Port::Signal(SignalKind::Button, NonZeroU16::MIN);
        let fire = synapse.inputs()[0].id();
        bench.wire((stick, button), (node, Port::Pin(fire)));
    }

    fn press(bench: &mut Bench, pressed: bool) {
        press_number(bench, 1, pressed);
    }

    fn press_number(bench: &mut Bench, number: u16, pressed: bool) {
        bench.signals.apply(InputEvent::SignalChanged {
            signal: SignalId {
                device: DeviceKey::new(1),
                kind: SignalKind::Button,
                number: NonZeroU16::new(number).unwrap(),
            },
            value: SignalValue::Button(pressed),
        });
        bench.frame();
    }

    /// A circle and the text "o7 Cmdr" into a Synapse with `formulas`, which may read the button
    /// `Fire`, and a Kinesis edited by `edit`, on the Vizlet's list. Returns the Synapse's
    /// node.
    fn dot_and_words(
        bench: &mut Bench,
        formulas: &[(&str, &str)],
        edit: impl FnOnce(&mut Kinesis),
    ) -> NodeId {
        let mut synapse = changer("Plays");
        synapse.add_object();
        synapse.add_input("Fire", ValueType::Boolean);
        for (field, formula) in formulas {
            synapse.slots.set_formula(field, Some(formula));
        }
        let mut engram = Engram::new(
            "Words",
            Preset::named("Text box").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        engram.text_mut().unwrap().content = "o7 Cmdr".to_owned();
        let words = NodeKind::Engram(engram.id());
        bench.library.insert_engram(engram);
        let drawings = [bench.circle(10.0), bench.add(words)];
        for drawing in drawings {
            bench.switch_on(drawing, "Visible");
        }
        let node = bench.synapse(&synapse);
        if kinesis_on(&bench.vizlet.graph, node, &bench.library).is_some() {
            bench.edit_kinesis(node, edit);
        } else {
            bench.kinesis(node, edit);
        }
        wire_button(bench, &synapse, node);
        for (drawing, &pin) in drawings.into_iter().zip(synapse.objects()) {
            bench.wire((drawing, Port::Fixed), (node, Port::Pin(pin)));
        }
        bench.layers(vec![node]);
        node
    }

    fn motions(bench: &Bench) -> Vec<starvizion_render::Motion> {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        picture.layers.iter().map(|layer| layer.motion).collect()
    }

    #[test]
    fn drawings_leave_when_visible_goes_off_and_stay_until_they_have_left() {
        let mut bench = Bench::new();
        let node = dot_and_words(&mut bench, &[("Visible", "Fire")], |kinesis| {
            kinesis.slide_in = 0.5;
            kinesis.leave_same_way = true;
        });
        press(&mut bench, false);
        assert!(motions(&bench).iter().all(|motion| motion.fade == 0.0));
        assert!(!bench.ticks(), "off from the start: nothing leaves");

        press(&mut bench, true);
        assert!(motions(&bench).iter().all(|motion| motion.slide.is_some()));
        for _ in 0..6 {
            bench.frame();
        }
        assert!(motions(&bench).iter().all(|motion| motion.slide.is_none()));
        assert!(!bench.ticks(), "in place");

        press(&mut bench, false);
        for _ in 0..3 {
            bench.frame();
            let leaving = motions(&bench);
            assert_eq!(leaving.len(), 2, "still drawn");
            let sliding = |motion: &starvizion_render::Motion| motion.slide.is_some();
            assert!(leaving.iter().all(|m| sliding(m) && m.fade == 1.0));
            assert!(bench.ticks());
        }
        for _ in 0..4 {
            bench.frame();
        }
        assert!(motions(&bench).iter().all(|motion| motion.fade == 0.0));
        assert!(!bench.ticks(), "gone, nothing left to draw");

        press(&mut bench, true);
        assert!(bench.vizlet.graph.remove_layer(node));
        bench.runtime.library_changed();
        bench.frame();
        assert!(motions(&bench).is_empty(), "pulled off, they go at once");
    }

    #[test]
    fn without_leave_the_same_way_a_drawing_is_gone_at_once() {
        let mut bench = Bench::new();
        dot_and_words(&mut bench, &[("Visible", "Fire")], |kinesis| {
            kinesis.slide_in = 0.5;
        });
        press(&mut bench, true);
        assert_eq!(motions(&bench).len(), 2);
        press(&mut bench, false);
        assert!(motions(&bench).is_empty());
        assert!(!bench.ticks());
    }

    #[test]
    fn a_button_picks_the_side_and_drives_a_shake() {
        let formulas = [
            ("SlideFrom", "Fire ? Right : Left"),
            ("Shake", "Fire ? 5 : 0"),
        ];
        let mut bench = Bench::new();
        dot_and_words(&mut bench, &formulas, |kinesis| {
            kinesis.slide_in = 0.5;
        });
        let side = |bench: &Bench| motions(bench)[0].slide.unwrap().side;
        press(&mut bench, false);
        assert_eq!(side(&bench), starvizion_render::Side::Left);
        assert_eq!(motions(&bench)[0].offset, Vec2::ZERO);
        press(&mut bench, true);
        assert_eq!(side(&bench), starvizion_render::Side::Right);
        assert!(
            motions(&bench)
                .iter()
                .all(|motion| motion.offset != Vec2::ZERO)
        );
        assert_eq!(bench.problems(), []);
        for _ in 0..10 {
            bench.frame();
        }
        press(&mut bench, false);
        for _ in 0..10 {
            bench.frame();
        }
        assert!(!bench.ticks(), "a Shake of 0 does not redraw");
    }

    #[test]
    fn a_long_line_goes_by_while_the_window_says_so() {
        let mut bench = Bench::new();
        dot_and_words(&mut bench, &[], |kinesis| {
            kinesis.scroll_long = 60.0;
        });
        let distance = |bench: &Bench| {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let texts = picture
                .layers
                .iter()
                .filter_map(|layer| match layer.primitive {
                    Primitive::Text { letters, .. } => letters.scroll,
                    _ => None,
                });
            texts.map(|scroll| scroll.distance).sum::<f64>()
        };
        bench.frame();
        assert!(!bench.ticks(), "every line fits");
        bench.runtime.lines_go_by(bench.vizlet.id(), true);
        bench.frame();
        bench.frame();
        assert!((distance(&bench) - 6.0).abs() < 1e-9, "60 a second");
        assert!(bench.ticks());
        bench.runtime.lines_go_by(bench.vizlet.id(), false);
        bench.frame();
        assert_eq!((distance(&bench), bench.ticks()), (0.0, false));
    }

    #[test]
    fn the_first_object_pin_is_drawn_on_top() {
        let mut bench = Bench::new();
        let mut inner = changer("Inner");
        inner.add_object();
        let outer = changer("Outer");
        let engrams = [bench.circle(1.0), bench.circle(2.0)];
        let (inner_node, outer_node) = (bench.synapse(&inner), bench.synapse(&outer));
        for (engram, &pin) in engrams.into_iter().zip(inner.objects()) {
            bench.wire((engram, Port::Fixed), (inner_node, Port::Pin(pin)));
        }
        let object = Port::Pin(outer.objects()[0]);
        bench.wire((inner_node, Port::Fixed), (outer_node, object));
        bench.layers(vec![outer_node]);
        bench.frame();
        let radii: Vec<f32> = bench.circles().iter().map(|circle| circle.1).collect();
        assert_eq!(radii, [2.0, 1.0]);
    }

    #[test]
    fn what_is_not_on_the_vizlets_list_is_not_drawn() {
        let mut bench = Bench::new();
        let engram = bench.circle(3.0);
        let synapse = changer("Alone");
        let (dot, node) = (bench.circle(4.0), bench.synapse(&synapse));
        bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.frame();
        assert_eq!(bench.circles(), []);

        bench.layers(vec![engram]);
        bench.runtime.library_changed();
        bench.frame();
        let radii: Vec<f32> = bench.circles().iter().map(|circle| circle.1).collect();
        assert_eq!(radii, [3.0]);
    }

    #[test]
    fn a_rectangle_sized_from_the_vizlet_follows_the_window_when_it_is_resized() {
        let mut bench = Bench::new();
        bench.vizlet.window.size = WindowSize::new(200.0, 200.0).unwrap();
        let mut outline = Engram::new(
            "Frame",
            Preset::named("Rectangle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        for property in ["Width", "Height"] {
            outline.set_in_synapse(property, true);
        }
        let frame = outline.id();
        bench.library.insert_engram(outline);
        let frame = bench.add(NodeKind::Engram(frame));
        let mut synapse = Synapse::new("Fit the window");
        let object = synapse.add_object();
        synapse.slots.set_setting("Width", "VizletWidth - 1");
        synapse.slots.set_setting("Height", "VizletHeight - 1");
        let node = bench.synapse(&synapse);
        bench.wire((frame, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.rectangle(), (199.0, 199.0));
        assert!(bench.problems().is_empty(), "{:?}", bench.problems());

        bench.vizlet.window.size = WindowSize::new(250.0, 250.0).unwrap();
        // WHY: the app tells the runtime of every changed item, a resized Vizlet included.
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(bench.rectangle(), (249.0, 249.0));
    }

    #[test]
    fn a_frame_fills_the_window_through_a_synapse_and_an_engram_cannot_read_its_size() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("90", "20");
        bench.switch_on(frame, "Width");
        bench.switch_on(frame, "Height");
        let mut synapse = Synapse::new("Fill");
        let object = synapse.add_object();
        synapse.slots.set_setting("Width", "VizletWidth");
        synapse.slots.set_setting("Height", "VizletHeight / 2");
        let node = bench.synapse(&synapse);
        bench.wire((frame, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);

        bench.frame();
        assert_eq!(bench.rectangle(), (300.0, 100.0));
        bench.resize(120.0, 400.0);
        assert_eq!(bench.rectangle(), (120.0, 200.0));
        assert_eq!(bench.problems(), []);
        assert!(!bench.ticks());
        assert_eq!(bench.frame(), 0, "nothing runs while the size stays");

        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("VizletWidth", "20");
        bench.layers(vec![frame]);
        bench.frame();
        let before = bench.rectangle();
        bench.resize(120.0, 400.0);
        assert_eq!(bench.rectangle(), before, "the number it had");
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        let message = &problems[0].message;
        assert!(message.contains("use a Synapse"), "{message}");
    }

    #[test]
    fn a_number_follows_a_driven_one_it_is_a_formula_on_until_it_is_driven_itself() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("Height * 2", "20");
        for property in ["Width", "Height"] {
            bench.switch_on(frame, property);
        }
        let axis = bench.axis(1);
        let mut tall = changer("Tall");
        tall.add_input("Axis1", ValueType::Number);
        tall.slots.set_setting("Height", "Axis1 * 100");
        let mut wide = changer("Wide");
        wide.slots.set_formula("Rotation", Some("5"));
        let (first, second) = (bench.synapse(&tall), bench.synapse(&wide));
        bench.wire(axis, (first, Port::Pin(tall.inputs()[0].id())));
        let object = |synapse: &Synapse| Port::Pin(synapse.objects()[0]);
        bench.wire((frame, Port::Fixed), (first, object(&tall)));
        bench.wire((first, Port::Fixed), (second, object(&wide)));
        bench.layers(vec![second]);

        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(bench.rectangle(), (100.0, 50.0));
        assert_eq!(bench.frame(), 0, "nothing runs while the stick is still");
        assert!(!bench.ticks());

        bench.edit_synapse(first, |tall| tall.slots.set_setting("Width", "7"));
        bench.edit_synapse(second, |wide| {
            wide.slots.set_setting("Height", "engram.Height + 1");
        });
        bench.move_axis(1, 0.25);
        bench.frame();
        assert_eq!(
            bench.rectangle(),
            (7.0, 26.0),
            "driven in the first Synapse, it does not follow in the second"
        );

        bench.edit_synapse(first, |tall| tall.slots.set_formula("Width", None));
        bench.frame();
        assert_eq!(bench.rectangle(), (52.0, 26.0));
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_ticking_synapse_that_changes_nothing_is_not_drawn_again_for_a_formula() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("Height * 2", "20");
        bench.switch_on(frame, "Height");
        let mut synapse = changer("Still");
        synapse.slots.set_setting("Height", "time > 0 ? 30 : 30");
        let node = bench.synapse(&synapse);
        bench.wire(
            (frame, Port::Fixed),
            (node, Port::Pin(synapse.objects()[0])),
        );
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.rectangle(), (60.0, 30.0));

        assert_eq!(bench.frame(), 1, "it ticks");
        let program = &bench.runtime.programs[&bench.vizlet.id()];
        assert!(!program.layers[0].changed(&program.steps));
    }

    #[test]
    fn a_formula_that_fails_only_while_a_stick_drives_what_it_reads_is_listed_once() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("100 / Height", "20");
        bench.switch_on(frame, "Height");
        let axis = bench.axis(1);
        let mut synapse = changer("Squeeze");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.slots.set_setting("Height", "Axis1");
        let node = bench.synapse(&synapse);
        bench.wire(axis, (node, Port::Pin(synapse.inputs()[0].id())));
        bench.wire(
            (frame, Port::Fixed),
            (node, Port::Pin(synapse.objects()[0])),
        );
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.rectangle().0, 5.0, "what it is without the stick");
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].message.starts_with("Frame, Width: "));

        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(bench.rectangle().0, 200.0);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_stick_moves_one_point_of_a_path_and_the_others_stay() {
        let mut bench = Bench::new();
        let preset = Preset::named("Path").unwrap();
        let mut path = Engram::new("Zigzag", preset, Look::solid(Rgba::WHITE));
        path.set_formula("P3Y", "Thickness * 10");
        path.set_in_synapse("P2", true);
        let id = path.id();
        bench.library.insert_engram(path);
        let path = bench.add(NodeKind::Engram(id));
        let axis = bench.axis(1);
        let mut synapse = changer("Pull");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.slots.set_setting("P2X", "Axis1 * 50");
        // WHY: P1's switch is off, so this changes nothing.
        synapse.slots.set_setting("P1X", "Axis1 * 50");
        let node = bench.synapse(&synapse);
        bench.wire(axis, (node, Port::Pin(synapse.inputs()[0].id())));
        bench.wire((path, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        bench.layers(vec![node]);

        bench.move_axis(1, 0.5);
        bench.frame();
        let program = &bench.runtime.programs[&bench.vizlet.id()];
        let points = program.layers[0].engram(&program.steps).engram.points();
        let points: Vec<(f64, f64)> = points
            .iter()
            .map(|point| (point.x.value(), point.y.value()))
            .collect();
        assert_eq!(points, [(-30.0, 10.0), (25.0, -10.0), (30.0, 20.0)]);
    }

    /// A custom shape with the value `Spike`, drawn by `formula`, on a layer through a Synapse that drives
    /// Spike by the first axis.
    fn spike(bench: &mut Bench, formula: &str) -> NodeId {
        let preset = Preset::named("Custom formula").unwrap();
        let mut engram = Engram::new("Burst", preset, Look::solid(Rgba::WHITE));
        engram.add_value("Spike").unwrap();
        engram.set_number("Spike", 10.0);
        engram.set_in_synapse("Spike", true);
        engram.set_custom_formula(formula);
        let id = engram.id();
        bench.library.insert_engram(engram);
        let burst = bench.add(NodeKind::Engram(id));
        let axis = bench.axis(1);
        let mut synapse = changer("Push");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.slots.set_setting("Spike", "Axis1 * 100");
        let node = bench.synapse(&synapse);
        bench.wire(axis, (node, Port::Pin(synapse.inputs()[0].id())));
        bench.wire(
            (burst, Port::Fixed),
            (node, Port::Pin(synapse.objects()[0])),
        );
        bench.layers(vec![node]);
        node
    }

    /// The width and height of the custom shape on the only layer.
    fn drawn_size(bench: &Bench) -> (f32, f32) {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let Primitive::Figure { figure } = &picture.layers[0].primitive else {
            panic!("{:?}", picture.layers[0].primitive);
        };
        let points: Vec<Pos2> = figure.points().collect();
        let drawn = eframe::egui::Rect::from_points(&points);
        (drawn.width().round(), drawn.height().round())
    }

    #[test]
    fn a_stick_and_the_windows_size_drive_values_the_user_added() {
        let mut bench = Bench::new();
        let formula = "w = Reach / 4\n\
                       x = walkx(t, -w, 0, w, 0, w, Spike, -w, Spike)\n\
                       y = walky(t, -w, 0, w, 0, w, Spike, -w, Spike)";
        let node = spike(&mut bench, formula);
        let mut nodes = bench.vizlet.graph.nodes().iter();
        let id = nodes.find_map(|node| match node.kind {
            NodeKind::Engram(id) => Some(id),
            _ => None,
        });
        let mut burst = bench.library.engram(id.unwrap()).unwrap().clone();
        burst.add_value("Reach").unwrap();
        burst.set_in_synapse("Reach", true);
        bench.library.insert_engram(burst);
        bench.edit_synapse(node, |push| {
            push.slots.set_setting("Reach", "VizletWidth");
        });
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(drawn_size(&bench), (150.0, 50.0));
        assert_eq!(bench.frame(), 0, "nothing runs while the stick is still");
        bench.resize(200.0, 200.0);
        assert_eq!(drawn_size(&bench), (100.0, 50.0));
        bench.edit_synapse(node, |push| push.slots.set_formula("Spike", None));
        bench.frame();
        assert_eq!(drawn_size(&bench), (100.0, 10.0), "its own number again");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_custom_shape_that_fails_for_a_sticks_value_is_drawn_as_without_the_stick_and_listed() {
        let mut bench = Bench::new();
        spike(
            &mut bench,
            "x = walkx(t, 0, 0, 200 / Spike, 0, 0, 9)\ny = walky(t, 0, 0, 9, 0, 0, 9)",
        );
        bench.move_axis(1, 0.0);
        bench.frame();
        assert_eq!(drawn_size(&bench).0, 20.0);
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(
            problems[0].message,
            "Burst, STARCALC: line 1: division by zero"
        );
        bench.move_axis(1, 0.5);
        bench.frame();
        assert_eq!(drawn_size(&bench).0, 4.0);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_custom_shape_with_a_wrong_formula_draws_nothing_and_is_listed_once() {
        let mut bench = Bench::new();
        spike(&mut bench, "x = t\ny = Spikes");
        bench.move_axis(1, 0.5);
        bench.frame();
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let expected = Primitive::Figure {
            figure: starvizion_render::Figure::default(),
        };
        assert_eq!(picture.layers[0].primitive, expected);
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        let message = &problems[0].message;
        assert!(message.starts_with("STARCALC: line 2: "), "{message}");
        assert!(message.contains("Spikes"), "{message}");
    }

    #[test]
    fn a_synapse_reads_the_number_an_engrams_formula_gives() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("Height * 5", "20");
        bench.switch_on(frame, "Width");
        let mut synapse = Synapse::new("Double");
        let object = synapse.add_object();
        synapse.slots.set_setting("Width", "engram.Width * 2");
        let node = bench.synapse(&synapse);
        bench.wire((frame, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(bench.rectangle(), (200.0, 20.0));
    }

    #[test]
    fn a_property_row_comparing_the_two_switches_when_the_window_goes_from_tall_to_wide() {
        let mut bench = Bench::new();
        bench.vizlet.window.size = WindowSize::new(200.0, 300.0).unwrap();
        let dot = bench.circle(5.0);
        let mut synapse = Synapse::new("Tall or wide");
        let object = synapse.add_object();
        synapse
            .slots
            .set_formula("PositionX", Some("VizletWidth > VizletHeight ? 1 : 0"));
        let node = bench.synapse(&synapse);
        bench.wire((dot, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);

        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(100.0, 150.0));
        bench.resize(400.0, 300.0);
        assert_eq!(bench.dot(), Pos2::new(400.0, 150.0));
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_text_turns_by_a_formula_when_its_window_becomes_taller_than_wide() {
        let mut bench = Bench::new();
        let mut label = Engram::new(
            "Label",
            Preset::named("Text box").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        label.set_in_synapse("Direction", true);
        let label_id = label.id();
        bench.library.insert_engram(label);
        let text = bench.add(NodeKind::Engram(label_id));
        let mut synapse = Synapse::new("Tall or wide");
        let object = synapse.add_object();
        let formula = "VizletHeight > VizletWidth ? Up : Horizontal";
        synapse.slots.set_formula("Direction", Some(formula));
        let node = bench.synapse(&synapse);
        bench.wire((text, Port::Fixed), (node, Port::Pin(object)));
        bench.layers(vec![node]);

        bench.frame();
        assert_eq!(wrap_of(&bench, 0).0, 300.0);
        bench.resize(30.0, 250.0);
        assert_eq!(wrap_of(&bench, 0).0, 250.0);
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let turned = picture.layers[0].transform.unwrap();
        assert_eq!(turned.x_axis, Vec2::UP, "it reads up");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_wrong_formula_on_an_engram_is_listed_with_its_node() {
        let mut bench = Bench::new();
        let frame = bench.sized_rectangle("VizletWide", "20");
        bench.layers(vec![frame]);
        bench.frame();
        assert_eq!(bench.rectangle(), (40.0, 20.0));
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].node.as_deref(), Some("Frame"));
        assert!(problems[0].message.starts_with("Width: "), "{problems:?}");
        assert_eq!(problems[0].place.unwrap().node, Some(frame));
    }

    #[test]
    fn one_axis_drives_three_synapses_and_how_its_node_looks_runs_none_of_them() {
        let mut bench = Bench::new();
        let axis = bench.axis(1);
        let mut layers = Vec::new();
        for name in ["One", "Two", "Three"] {
            let mut synapse = changer(name);
            let input = synapse.add_input("Axis1", ValueType::Number);
            synapse.slots.set_formula("PositionX", Some("Axis1"));
            let dot = bench.circle(10.0);
            let node = bench.synapse(&synapse);
            bench.wire(axis, (node, Port::Pin(input)));
            bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
            layers.push(node);
        }
        bench.layers(layers);
        bench.frame();

        bench.move_axis(1, 0.5);
        assert_eq!(bench.frame(), 3);
        assert_eq!(bench.frame(), 0, "the stick is still");

        let device = bench.vizlet.graph.device_mut(axis.0).unwrap();
        device.name = "Left stick".to_owned();
        device.in_use_only = true;
        device.toggle_group(0);
        bench.runtime.library_changed();
        assert_eq!(bench.frame(), 0);
    }

    #[test]
    fn a_synapse_that_drives_one_locked_size_leaves_the_other_alone() {
        for (formula, height) in [(None, 20.0), (Some("CornerRadius * 5"), 30.0)] {
            let mut bench = Bench::new();
            let frame = bench.sized_rectangle("40", "20");
            let NodeKind::Engram(id) = bench.vizlet.graph.node(frame).unwrap().kind else {
                panic!("an Engram");
            };
            let mut engram = bench.library.engram(id).unwrap().clone();
            engram.apply_preset(Preset::named("Square").unwrap());
            crate::size_lock::set_number(&mut engram, "Width", 20.0);
            if let Some(formula) = formula {
                crate::size_lock::set_formula(&mut engram, ("Width", formula), 20.0);
            }
            engram.set_in_synapse("Width", true);
            bench.library.insert_engram(engram);
            let mut synapse = changer("Wide");
            synapse.add_input("Axis1", ValueType::Number);
            synapse.slots.set_setting("Width", "100 + Axis1 * 100");
            let node = bench.synapse(&synapse);
            let axis = bench.axis(1);
            bench.wire(axis, (node, Port::Pin(synapse.inputs()[0].id())));
            bench.wire(
                (frame, Port::Fixed),
                (node, Port::Pin(synapse.objects()[0])),
            );
            bench.layers(vec![node]);
            bench.frame();
            assert_eq!(bench.rectangle(), (100.0, height));
            bench.move_axis(1, 0.5);
            bench.frame();
            assert_eq!(bench.rectangle(), (150.0, height));
            assert!(bench.problems().is_empty());
        }
    }

    /// A Synapse with the box `text` and Copies on, `dots` circles 20 wide on it with Width on, the
    /// top one first, called Dot, Dot 2 and so on in the box.
    fn copying(bench: &mut Bench, text: &str, dots: usize) -> (NodeId, Vec<NodeId>) {
        let mut synapse = Synapse::new("Copying");
        let pins: Vec<_> = (0..dots).map(|_| synapse.add_object()).collect();
        synapse.copies = starvizion_model::Copies {
            on: true,
            text: text.to_owned(),
        };
        let node = bench.synapse(&synapse);
        let dots: Vec<NodeId> = pins
            .into_iter()
            .map(|pin| {
                let dot = bench.circle(10.0);
                bench.switch_on(dot, "Width");
                bench.wire((dot, Port::Fixed), (node, Port::Pin(pin)));
                dot
            })
            .collect();
        bench.layers(vec![node]);
        (node, dots)
    }

    fn copy_centres(bench: &Bench) -> Vec<(f32, f32)> {
        let circles = bench.circles().into_iter();
        circles
            .map(|(at, _)| (at.x.round(), at.y.round()))
            .collect()
    }

    #[test]
    fn several_engrams_on_one_synapse_are_drawn_the_top_one_last() {
        let mut bench = Bench::new();
        let (_, dots) = copying(&mut bench, "", 3);
        for (node, radius) in dots.into_iter().zip([1.0, 2.0, 3.0]) {
            let NodeKind::Engram(id) = bench.vizlet.graph.node(node).unwrap().kind else {
                panic!("not an Engram");
            };
            let mut engram = bench.library.engram(id).unwrap().clone();
            for setting in engram.settings_mut() {
                setting.set(SettingValue::Number(radius * 2.0)).unwrap();
            }
            bench.library.insert_engram(engram);
        }
        bench.frame();
        let radii: Vec<f32> = bench.circles().iter().map(|(_, radius)| *radius).collect();
        assert_eq!(radii, [3.0, 2.0, 1.0]);
    }

    #[test]
    fn four_buttons_on_when_pressed_make_a_ring_where_each_lights_its_own_copy() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, "", 1);
        bench.edit_synapse(node, |synapse| synapse.copies.on = false);
        let stick = NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 4));
        let stick = bench.add(stick);
        let buttons: Vec<(Endpoint, String)> = (1..=4)
            .map(|number| {
                let number = NonZeroU16::new(number).unwrap();
                let port = Port::Signal(SignalKind::Button, number);
                (Endpoint { node: stick, port }, format!("Button{number}"))
            })
            .collect();
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, node, &buttons, size).unwrap();
        when_pressed::turn_on(graph, library, node, when_pressed::Effect::FillIn).unwrap();
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(
            copy_centres(&bench),
            [(150.0, 10.0), (240.0, 100.0), (150.0, 190.0), (60.0, 100.0)]
        );
        let filled = |bench: &Bench| -> Vec<bool> {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            picture.layers.iter().map(|layer| layer.filled).collect()
        };
        assert_eq!(filled(&bench), [false; 4]);
        press_number(&mut bench, 3, true);
        assert_eq!(filled(&bench), [false, false, true, false]);
        press_number(&mut bench, 1, true);
        press_number(&mut bench, 3, false);
        assert_eq!(filled(&bench), [true, false, false, false]);
        assert_eq!(bench.problems(), []);

        bench.edit_synapse(node, |synapse| synapse.copies.on = false);
        bench.frame();
        assert_eq!(filled(&bench), [true], "it is drawn once, as on its node");
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_button_with_another_engram_stays_where_it_is_and_each_still_lights_its_own_copy() {
        use crate::each_button::{Change, change};
        let mut bench = Bench::new();
        let (node, dots) = copying(&mut bench, "", 2);
        bench.edit_synapse(node, |synapse| synapse.copies.on = false);
        let stick = NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 4));
        let stick = bench.add(stick);
        let buttons: Vec<(Endpoint, String)> = (1..=4)
            .map(|number| {
                let port = Port::Signal(SignalKind::Button, NonZeroU16::new(number).unwrap());
                (Endpoint { node: stick, port }, format!("Button{number}"))
            })
            .collect();
        let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
        let size = bench.vizlet.window.size;
        when_pressed::plug(graph, library, node, &buttons, size).unwrap();
        when_pressed::turn_on(graph, library, node, when_pressed::Effect::FillIn).unwrap();
        bench.runtime.library_changed();
        bench.frame();
        let sorted = |bench: &Bench| {
            let mut centres = copy_centres(bench);
            centres.sort_by(|a, b| a.partial_cmp(b).unwrap());
            centres
        };
        let ring = [(60.0, 100.0), (150.0, 10.0), (150.0, 190.0), (240.0, 100.0)];
        let with_the_one_drawn_once = {
            let mut all = ring.to_vec();
            all.insert(2, (150.0, 100.0));
            all
        };
        assert_eq!(sorted(&bench), with_the_one_drawn_once);

        let engrams: Vec<Engram> = (dots.iter())
            .map(|&dot| {
                let NodeKind::Engram(id) = bench.vizlet.graph.node(dot).unwrap().kind else {
                    panic!("not an Engram");
                };
                bench.library.engram(id).unwrap().clone()
            })
            .collect();
        let engrams: Vec<&Engram> = engrams.iter().collect();
        let names: Vec<&str> = buttons.iter().map(|(_, name)| name.as_str()).collect();
        bench.edit_synapse(node, |synapse| {
            let other = Change::Engram("Dot 2".to_owned());
            change(synapse, &names[1..3], &other, (&engrams, size)).unwrap();
        });
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(sorted(&bench), ring, "nothing moved");
        assert_eq!(bench.problems(), []);

        let filled = |bench: &Bench| -> Vec<(f32, f32)> {
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let layers = picture.layers.iter().zip(copy_centres(bench));
            let filled = layers.filter(|(layer, _)| layer.filled);
            filled.map(|(_, at)| at).collect()
        };
        assert_eq!(filled(&bench), []);
        for (number, at) in [(1, ring[1]), (2, ring[3]), (3, ring[2]), (4, ring[0])] {
            press_number(&mut bench, number, true);
            assert_eq!(filled(&bench), [at], "Button{number}");
            press_number(&mut bench, number, false);
        }
    }

    /// What a stick of 24 buttons costs with all of them pressed and glowing: working the copies out, and drawing
    /// them on the graphics card. `cargo test --release -- --ignored --nocapture twenty_four_lit`.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a graphics card, measures and prints"]
    fn twenty_four_lit_copies() {
        use crate::arrangement::{Arrangement, Kind};
        use crate::gpu_effects::tests::on_the_card::OffScreen;
        use crate::gpu_effects::{GpuEffects, Needs};
        use crate::many_buttons;

        let middle = |mut each: Vec<f64>| {
            each.sort_by(f64::total_cmp);
            (each[each.len() / 2], each[each.len() - 1])
        };
        let piled = Arrangement::Row { spacing: 1.0 };
        for (name, side, arrangement) in [
            ("a ring", 300.0, None),
            ("a grid", 300.0, Some(Kind::Grid)),
            ("on each other", 300.0, None),
            ("a ring", 1000.0, None),
        ] {
            let mut bench = Bench::new();
            bench.vizlet.window.size = WindowSize::new(side, side).unwrap();
            let size = bench.vizlet.window.size;
            let (node, dots) = copying(&mut bench, "", 1);
            bench.edit_synapse(node, |synapse| synapse.copies.on = false);
            bench.glia(node, |_| {});
            let stick = NodeKind::Device(DeviceNode::new(device(), "Stick", 0, 24));
            let stick = bench.add(stick);
            bench.signals = SignalTable::default();
            bench.signals.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(1),
                name: "Stick".to_owned(),
                identity: device(),
                axes: Vec::new(),
                buttons: vec![true; 24],
            }));
            let buttons: Vec<(Endpoint, String)> = (1..=24)
                .map(|number| {
                    let number = NonZeroU16::new(number).unwrap();
                    let port = Port::Signal(SignalKind::Button, number);
                    (Endpoint { node: stick, port }, format!("Button{number}"))
                })
                .collect();
            let (graph, library) = (&mut bench.vizlet.graph, &mut bench.library);
            when_pressed::plug(graph, library, node, &buttons, size).unwrap();
            for effect in [when_pressed::Effect::FillIn, when_pressed::Effect::LightUp] {
                when_pressed::turn_on(graph, library, node, effect).unwrap();
            }
            let NodeKind::Engram(dot) = bench.vizlet.graph.node(dots[0]).unwrap().kind else {
                panic!("not an Engram");
            };
            let dot = bench.library.engram(dot).unwrap().clone();
            let arrangement = arrangement.map(|kind| many_buttons::fitting(kind, 24, &dot, size));
            let arrangement = arrangement.or((name == "on each other").then_some(piled));
            if let Some(arrangement) = arrangement {
                bench.edit_synapse(node, |synapse| {
                    many_buttons::arrange(synapse, arrangement);
                });
            }
            bench.runtime.library_changed();
            bench.frame();
            assert_eq!(bench.problems(), []);

            let pressing = (0..200).map(|frame| {
                let start = std::time::Instant::now();
                press_number(&mut bench, 1 + frame % 24, (frame / 24) % 2 == 1);
                start.elapsed().as_secs_f64() * 1000.0
            });
            let (worked_out, worst) = middle(pressing.collect());
            println!("{name}, {side}: {worked_out:.3} ms to work out a press, {worst:.3} at worst");

            for number in 1..=24 {
                press_number(&mut bench, number, true);
            }
            let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
            let lit = picture.soft.iter().filter(|(_, soft)| soft.glow.is_some());
            assert_eq!(lit.map(|(layers, _)| layers.len()).sum::<usize>(), 24);
            let mut screen = OffScreen::new([side as u32; 2]);
            let needs = picture.soft.iter().map(|(_, soft)| Needs::of(soft));
            let gl = std::sync::Arc::clone(screen.painter.gl());
            let needs = needs.reduce(Needs::and).unwrap();
            let gpu = GpuEffects::new(gl, [side as u32; 2], needs).unwrap();
            let drawing = (0..60).map(|_| {
                let start = std::time::Instant::now();
                screen.draw(&gpu, picture);
                // WHY: reading a pixel waits until the graphics card is done.
                screen.pixel(0, 0);
                start.elapsed().as_secs_f64() * 1000.0
            });
            let (drawn, worst) = middle(drawing.skip(10).collect());
            println!("{name}, {side}: {drawn:.2} ms to draw, {worst:.2} at worst");
            gpu.destroy();
        }
    }

    #[test]
    fn four_copies_make_range_rings_that_follow_the_window() {
        let mut bench = Bench::new();
        copying(
            &mut bench,
            "Dot * 4\n  Width = VizletWidth * copy / copies",
            1,
        );
        let widths = |bench: &Bench| -> Vec<f32> {
            let circles = bench.circles().into_iter();
            circles.map(|(_, radius)| radius * 2.0).collect()
        };
        bench.frame();
        assert_eq!(
            widths(&bench),
            [75.0, 150.0, 225.0, 300.0],
            "later in front"
        );
        bench.resize(400.0, 200.0);
        assert_eq!(widths(&bench), [100.0, 200.0, 300.0, 400.0]);
        assert_eq!(bench.problems(), []);
    }

    const GRID: &str = "Dot * (5, 3)
  OffsetX = spread(column, columns, VizletWidth)
  OffsetY = spread(row, rows, VizletHeight)";

    #[test]
    fn five_by_three_makes_an_even_grid_and_a_kinesis_moves_all_of_it() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, GRID, 1);
        bench.frame();
        let grid = copy_centres(&bench);
        assert_eq!(grid.len(), 15);
        assert_eq!(grid[..2], [(30.0, 33.0), (90.0, 33.0)]);
        assert_eq!((grid[7], grid[14]), ((150.0, 100.0), (270.0, 167.0)));

        bench.kinesis(node, |kinesis| {
            kinesis.x_units = Units::Pixels;
            kinesis.position_x = 10.0;
            kinesis.set_in_synapse("PositionX", true);
        });
        bench.runtime.library_changed();
        bench.frame();
        let moved: Vec<(f32, f32)> = grid.iter().map(|(x, y)| (x + 10.0, *y)).collect();
        assert_eq!(copy_centres(&bench), moved);
    }

    #[test]
    fn kinesis_stops_at_the_edge_and_the_copies_go_over_it() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, "Dot * 3\n  OffsetX = (copy - 2) * 40", 1);
        bench.kinesis(node, |kinesis| {
            kinesis.x_units = Units::Pixels;
            kinesis.position_x = 1000.0;
            kinesis.set_in_synapse("PositionX", true);
        });
        bench.frame();
        assert_eq!(
            copy_centres(&bench),
            [(260.0, 100.0), (300.0, 100.0), (340.0, 100.0)]
        );
    }

    #[test]
    fn a_later_kinesis_turns_the_copies_as_one_picture() {
        let mut bench = Bench::new();
        let (first, _) = copying(&mut bench, "Dot * 3\n  OffsetX = (copy - 2) * 40", 1);
        let mut later = changer("Later");
        later.slots.set_formula("Rotation", Some("90"));
        let next = bench.synapse(&later);
        bench.wire((first, Port::Fixed), (next, Port::Pin(later.objects()[0])));
        bench.layers(vec![next]);
        bench.frame();
        assert_eq!(
            copy_centres(&bench),
            [(150.0, 60.0), (150.0, 100.0), (150.0, 140.0)]
        );
    }

    #[test]
    fn opacity_differs_from_copy_to_copy_and_switched_off_each_is_drawn_once() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, "Dot * 4\n  Opacity = copy / copies", 2);
        bench.glia(node, |glia| {
            glia.opacity = 0.5;
            glia.set_in_synapse("Opacity", true);
        });
        bench.frame();
        assert_eq!(bench.opacities(), [0.5, 0.25, 0.5, 0.75, 1.0]);

        bench.edit_synapse(node, |synapse| synapse.copies.on = false);
        bench.frame();
        assert_eq!(bench.opacities(), [0.5, 0.5]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_line_of_the_box_wins_over_the_row_for_the_copied_engram_only() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, "Dot * 2\n  Width = engram.Width * copy", 2);
        bench.edit_synapse(node, |synapse| {
            synapse.slots.set_formula("Width", Some("100"));
        });
        bench.frame();
        let widths: Vec<f32> = bench.circles().iter().map(|(_, r)| r * 2.0).collect();
        assert_eq!(widths, [100.0, 20.0, 40.0]);
    }

    #[test]
    fn a_variable_and_a_line_of_the_box_say_what_they_gave_or_why_not() {
        let mut bench = Bench::new();
        let text = "Dot * 3\n  Part = copy * 5\n  OffsetX = Part / (copy - 1)";
        let (node, _) = copying(&mut bench, text, 2);
        bench.edit_synapse(node, |synapse| {
            for (name, expression) in [("Two", "1 + 1"), ("None", "1 / 0"), ("Wrong", "1 +")] {
                synapse.locals.push(starvizion_model::Local {
                    name: name.to_owned(),
                    expression: expression.to_owned(),
                });
            }
        });
        bench.frame();
        let id = bench.vizlet.id();
        let variable = |name| bench.runtime.variable(id, node, name);
        assert_eq!(variable("Two"), Some(Ok(Value::Number(2.0))));
        assert_eq!(
            variable("None"),
            Some(Err(starvizion_starcalc::EvalError::DivisionByZero))
        );
        assert_eq!(variable("Wrong"), None, "it does not compile");
        assert_eq!(variable("Other"), None);
        let line = |index| bench.runtime.copy_line(id, node, index);
        assert_eq!(line(0), None, "the count gives nothing");
    }

    #[test]
    fn what_is_wrong_in_the_box_is_a_problem_with_its_line_and_draws_the_engram_once() {
        let mut bench = Bench::new();
        let (node, _) = copying(&mut bench, "Dot * (20, 6)", 1);
        bench.frame();
        assert_eq!(bench.circles().len(), 1);
        let problems = bench.problems();
        assert_eq!(
            problems[0].message,
            "Multiplier box, line 1: 120 copies of Dot: it can be 1 to 100"
        );

        bench.edit_synapse(node, |synapse| {
            synapse.copies.text = "Dot * 3\n  OffsetX = 1 / (copy - 2)".to_owned();
        });
        bench.frame();
        let messages: Vec<String> = bench.problems().into_iter().map(|p| p.message).collect();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].starts_with("Multiplier box, line 2:"));
        assert!(messages[0].ends_with("(copy 2)"));
        assert_eq!(
            bench.runtime.copies_failure(bench.vizlet.id(), node),
            messages[0]
                .strip_prefix("Multiplier box, ")
                .map(str::to_owned)
        );
    }

    /// This wide and high, with its `anchor` this far from the middle of the Vizlet, all in pixels.
    fn pixel_area([width, height, x, y]: [f64; 4], anchor: (i8, i8)) -> Area {
        let length = |value| Length {
            value,
            units: Units::Pixels,
        };
        Area {
            width: length(width),
            height: length(height),
            x: length(x),
            y: length(y),
            anchor: Anchor {
                x: anchor.0,
                y: anchor.1,
            },
        }
    }

    /// Where the Synapse at `node` draws in the window.
    fn area_of(bench: &Bench, node: NodeId) -> Rect {
        let area = bench.runtime.area(bench.vizlet.id(), node);
        area.expect("it ran").in_window()
    }

    /// What each drawing is cut at, back to front.
    fn cuts(bench: &Bench) -> Vec<Option<Rect>> {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let cuts = picture.layers.iter().map(|layer| layer.cut.as_ref());
        cuts.map(|cut| cut.map(|cut| cut.upright().expect("upright")))
            .collect()
    }

    fn in_window(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom))
    }

    #[test]
    fn a_synapse_is_all_of_its_vizlet_and_cuts_nothing_until_it_has_a_size() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &xy_position(), &[])[0];
        bench.frame();
        assert_eq!(area_of(&bench, node), in_window(0.0, 0.0, 300.0, 200.0));
        assert_eq!(cuts(&bench), [None]);
    }

    #[test]
    fn inside_a_synapse_an_axis_goes_from_its_edge_to_its_edge() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &xy_position(), &[])[0];
        bench.edit_synapse(node, |synapse| {
            synapse.area = pixel_area([100.0, 60.0, -150.0, -100.0], (-1, -1));
        });
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(50.0, 30.0), "in its middle");
        for (axes, at) in [((1.0, 1.0), (100.0, 60.0)), ((-1.0, -0.5), (0.0, 15.0))] {
            bench.move_axis(1, axes.0);
            bench.move_axis(2, axes.1);
            bench.frame();
            assert_eq!(bench.dot(), Pos2::new(at.0, at.1));
        }
        assert_eq!(cuts(&bench), [Some(in_window(0.0, 0.0, 100.0, 60.0))]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_synapse_set_partly_outside_its_vizlet_is_moved_in_and_comes_back_as_that_grows() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &xy_position(), &[])[0];
        let set = pixel_area([200.0, 100.0, 140.0, 90.0], (0, 0));
        bench.edit_synapse(node, |synapse| synapse.area = set);
        bench.frame();
        assert_eq!(area_of(&bench, node), in_window(100.0, 100.0, 300.0, 200.0));
        assert_eq!(bench.dot(), Pos2::new(200.0, 150.0));

        bench.resize(150.0, 80.0);
        assert_eq!(area_of(&bench, node), in_window(0.0, 0.0, 150.0, 80.0));
        bench.resize(600.0, 400.0);
        assert_eq!(area_of(&bench, node), in_window(340.0, 240.0, 540.0, 340.0));
    }

    #[test]
    fn an_axis_on_the_width_makes_a_synapse_narrower_around_its_anchor_down_to_a_pixel() {
        let mut synapse = xy_position();
        synapse.slots.set_formula("PositionX", None);
        synapse.slots.set_formula("SynapseWidth", Some("Axis1"));
        synapse.area = pixel_area([1.0, 50.0, -20.0, 0.0], (-1, 0));
        let mut bench = Bench::new();
        let node = chain(&mut bench, &synapse, &[])[0];
        for (width, right) in [(100.0, 230.0), (40.0, 170.0), (-7.0, 131.0)] {
            bench.move_axis(1, width);
            bench.edit_synapse(node, |synapse| {
                let formula = format!("Axis1 * 0 + {width}");
                synapse.slots.set_formula("SynapseWidth", Some(&formula));
            });
            bench.frame();
            assert_eq!(area_of(&bench, node), in_window(130.0, 75.0, right, 125.0));
        }
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn formulas_read_the_size_and_place_a_synapse_really_has_and_the_whole_window_beside_it() {
        let mut bench = Bench::new();
        let rectangle = bench.sized_rectangle("40", "30");
        for property in ["Width", "Height"] {
            bench.switch_on(rectangle, property);
        }
        let mut synapse = changer("Frame");
        synapse.area = pixel_area([500.0, 80.0, 1000.0, 0.0], (0, 0));
        let formulas = [
            ("Width", "SynapseWidth - 10"),
            ("Height", "SynapseHeight / 2"),
        ];
        for (field, formula) in formulas {
            synapse.slots.set_formula(field, Some(formula));
        }
        let node = bench.synapse(&synapse);
        let object = Port::Pin(synapse.objects()[0]);
        bench.wire((rectangle, Port::Fixed), (node, object));
        bench.layers(vec![node]);
        bench.frame();
        assert_eq!(
            bench.rectangle(),
            (290.0, 40.0),
            "never wider than the Vizlet"
        );

        bench.edit_synapse(node, |synapse| {
            synapse.area.width.value = 100.0;
            synapse.slots.set_formula("Width", Some("VizletWidth"));
            synapse.slots.set_formula("Height", Some("SynapseX"));
        });
        bench.frame();
        assert_eq!(
            bench.rectangle(),
            (300.0, 100.0),
            "x stops at 100, not 1000"
        );
        assert_eq!(bench.problems(), []);
    }

    /// A Text of these `words` in a Synapse with this `area`, which `edit` changes. Returns the Synapse's node.
    fn text_in(
        bench: &mut Bench,
        words: &str,
        area: Area,
        edit: impl FnOnce(&mut Kinesis),
    ) -> NodeId {
        let preset = Preset::named("Text box").unwrap();
        let mut engram = Engram::new("Chat box", preset, Look::solid(Rgba::WHITE));
        engram.text_mut().unwrap().content = words.to_owned();
        let id = engram.id();
        bench.library.insert_engram(engram);
        let text = bench.add(NodeKind::Engram(id));
        let mut synapse = changer("Chat");
        synapse.area = area;
        let node = bench.synapse(&synapse);
        bench.kinesis(node, edit);
        bench.wire((text, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
        node
    }

    /// How wide the lines of the Text at `at` of the picture get, and where it is placed.
    fn wrap_of(bench: &Bench, at: usize) -> (f32, Pos2) {
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        match &picture.layers[at].primitive {
            Primitive::Text { wrap, anchor, .. } => (*wrap, *anchor),
            other => panic!("not text: {other:?}"),
        }
    }

    #[test]
    fn a_chat_and_a_super_chat_each_wrap_and_stop_in_a_frame_of_their_own() {
        let mut bench = Bench::new();
        let chat = pixel_area([120.0, 150.0, -150.0, 0.0], (-1, 0));
        let chat = text_in(&mut bench, "o7", chat, |_| {});
        let paid = pixel_area([200.0, 40.0, 150.0, -100.0], (1, -1));
        let paid = text_in(&mut bench, "$5", paid, |_| {});
        bench.layers(vec![paid, chat]);
        bench.frame();
        let frames = [
            in_window(0.0, 25.0, 120.0, 175.0),
            in_window(100.0, 0.0, 300.0, 40.0),
        ];
        // They overlap, and the first in the Vizlet's list is in front.
        assert_eq!(cuts(&bench), frames.map(Some));
        assert_eq!([wrap_of(&bench, 0).0, wrap_of(&bench, 1).0], [120.0, 200.0]);

        bench.layers(vec![chat, paid]);
        bench.runtime.library_changed();
        bench.frame();
        assert_eq!(cuts(&bench), [Some(frames[1]), Some(frames[0])]);
        assert_eq!(bench.problems(), []);
    }

    #[test]
    fn a_long_line_going_by_and_a_drawing_sliding_in_stay_inside_their_synapse() {
        let mut bench = Bench::new();
        let frame = pixel_area([100.0, 40.0, 0.0, 0.0], (0, 0));
        let words = "a line that is much longer than its frame is wide";
        let node = text_in(&mut bench, words, frame, |kinesis| {
            kinesis.scroll_long = 60.0;
            kinesis.slide_in = 1.0;
        });
        bench.layers(vec![node]);
        bench.frame();
        let inside = in_window(100.0, 80.0, 200.0, 120.0);
        let picture = bench.runtime.picture(bench.vizlet.id()).unwrap();
        let layer = &picture.layers[0];
        assert_eq!(cuts(&bench), [Some(inside)]);
        assert_eq!(layer.motion.slide.expect("on its way in").room, inside);
        assert!(bench.ticks());
    }

    #[test]
    fn a_later_synapse_moves_and_turns_the_frame_with_the_picture_and_cuts_it_at_its_own() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[changer("After")]);
        bench.edit_synapse(nodes[0], |synapse| {
            synapse.area = pixel_area([100.0, 60.0, 0.0, 0.0], (0, 0));
        });
        bench.kinesis(nodes[1], |kinesis| {
            kinesis.x_units = Units::Pixels;
            kinesis.position_x = 50.0;
            kinesis.rotation = 90.0;
        });
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(200.0, 100.0));
        let is_near = |now: Rect, wanted: Rect| {
            (now.min - wanted.min).length() < 1e-3 && (now.max - wanted.max).length() < 1e-3
        };
        let turned = in_window(170.0, 50.0, 230.0, 150.0);
        let now = cuts(&bench)[0].unwrap();
        assert!(is_near(now, turned), "{now:?}");

        bench.edit_synapse(nodes[1], |synapse| {
            synapse.area = pixel_area([300.0, 40.0, 0.0, 0.0], (0, 0));
        });
        bench.frame();
        let now = cuts(&bench)[0].unwrap();
        assert!(
            is_near(now, in_window(170.0, 80.0, 230.0, 120.0)),
            "{now:?}"
        );
    }

    #[test]
    fn a_text_keeps_its_lines_in_a_later_synapse_that_turns_it_or_is_smaller() {
        let mut bench = Bench::new();
        let whole = pixel_area([300.0, 200.0, 0.0, 0.0], (0, 0));
        let words = text_in(&mut bench, "o7", whole, |kinesis| {
            kinesis.pivot_x = -1.0;
            kinesis.position_x = -0.5;
        });
        let after = changer("After");
        let later = bench.synapse(&after);
        bench.wire((words, Port::Fixed), (later, Port::Pin(after.objects()[0])));
        bench.kinesis(later, |_| {});
        bench.layers(vec![later]);
        bench.frame();
        assert_eq!(wrap_of(&bench, 0).0, 225.0);

        bench.edit_kinesis(later, |kinesis| kinesis.rotation = 90.0);
        bench.frame();
        assert_eq!(wrap_of(&bench, 0).0, 225.0, "turned");

        bench.edit_synapse(later, |synapse| {
            synapse.area = pixel_area([100.0, 100.0, 0.0, 0.0], (0, 0));
        });
        bench.frame();
        assert_eq!(wrap_of(&bench, 0).0, 225.0, "and in a smaller one");
    }

    #[test]
    fn moving_a_synapse_moves_a_picture_from_an_earlier_one_with_it() {
        let mut bench = Bench::new();
        let nodes = chain(&mut bench, &xy_position(), &[changer("After")]);
        bench.edit_synapse(nodes[1], |synapse| {
            synapse.area = pixel_area([100.0, 100.0, 80.0, -30.0], (0, 0));
        });
        bench.frame();
        assert_eq!(bench.dot(), Pos2::new(230.0, 70.0));
    }

    #[test]
    fn two_synapses_sharing_an_engram_each_draw_it_in_their_own_frame() {
        let mut bench = Bench::new();
        let dot = bench.circle(10.0);
        let nodes = [-150.0, 150.0].map(|x| {
            let mut synapse = changer("Half");
            let side = if x < 0.0 { -1 } else { 1 };
            synapse.area = pixel_area([100.0, 200.0, x, 0.0], (side, 0));
            let node = bench.synapse(&synapse);
            bench.wire((dot, Port::Fixed), (node, Port::Pin(synapse.objects()[0])));
            node
        });
        bench.layers(nodes.to_vec());
        bench.frame();
        let mut at: Vec<f32> = bench.circles().iter().map(|(at, _)| at.x).collect();
        at.sort_by(f32::total_cmp);
        assert_eq!(at, [50.0, 250.0]);
    }

    #[test]
    fn a_resting_synapse_with_a_size_of_its_own_runs_nothing() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &xy_position(), &[])[0];
        bench.edit_synapse(node, |synapse| {
            synapse.area = pixel_area([100.0, 60.0, 20.0, 0.0], (0, 0));
        });
        assert_eq!(bench.frame(), 1);
        assert_eq!(bench.frame(), 0);
        assert!(!bench.ticks());
    }

    #[test]
    fn a_size_that_reads_itself_is_a_problem_and_the_number_set_counts() {
        let mut bench = Bench::new();
        let node = chain(&mut bench, &xy_position(), &[])[0];
        bench.edit_synapse(node, |synapse| {
            synapse.area = pixel_area([100.0, 60.0, 0.0, 0.0], (0, 0));
            synapse
                .slots
                .set_formula("SynapseWidth", Some("SynapseHeight * 2"));
        });
        bench.frame();
        assert_eq!(area_of(&bench, node).width(), 100.0);
        let problems = bench.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].node.is_some(), "on its node");
    }
}
