// SPDX-License-Identifier: GPL-3.0-only

//! Building the Run's boxes from the profile's graph (16 S1, S10, S26; 06 S198, S199): each
//! box once, as the input type the connections that reach it bring (16 S6), the boxes of a
//! loop with no Wait box left out with one user-log line, and each binding start with its
//! connections, the boxes it reaches and the way to a box that runs while paused (16 S40).

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::{LeftOut, LeftOutWhy, Link, RunBox, RunPoint};
use crate::action_registry;
use crate::error::{ErrorText, GremlinError, Result};
use crate::event::{normalize_guid, InputId, InputKey, InputType};
use crate::flow::{BoxConnection, BoxId, ConnectionId, FlowGraph};
use crate::mode_notice;
use crate::profile_xml::{Binding, Element, Profile};
use crate::wiring::actions::{property_text, Requests};
use crate::wiring::callbacks::{monitor_action, MonitorAction};
use crate::wiring::context::BoxIndex;
use crate::wiring::dispatch::{describe_input, device_name};
use crate::wiring::factory::{ActionFactory, BuildContext};
use crate::wiring::logical::LogicalDevice;
use crate::wiring::observe::BindingId;
use crate::wiring::path_record::control_text;

/// One binding start as the Run keeps it.
pub(in crate::wiring) struct BuiltStart {
    pub(in crate::wiring) id: BindingId,
    pub(in crate::wiring) start: BoxId,
    pub(in crate::wiring) key: InputKey,
    pub(in crate::wiring) input_type: InputType,
    pub(in crate::wiring) mode: String,
    pub(in crate::wiring) virtual_button: Option<Element>,
    /// Its one point's connections, in order.
    pub(in crate::wiring) links: Arc<[Link]>,
    /// The boxes it reaches, each once, in run order.
    pub(in crate::wiring) reach: Vec<BoxIndex>,
    /// The first gate whose leader is detached: the start has no links and runs nothing.
    pub(in crate::wiring) cut: Option<crate::flow::Gate>,
    /// The boxes on a path to a box that runs while paused (16 S40); empty when none.
    pub(in crate::wiring) paused_path: Arc<HashSet<BoxIndex>>,
    /// The boxes its connections lead to, as the Input Monitor names them.
    pub(in crate::wiring) monitor: Vec<MonitorAction>,
}

/// The Run's boxes and starts.
pub(in crate::wiring) struct Built {
    pub(in crate::wiring) boxes: Vec<RunBox>,
    pub(in crate::wiring) index: HashMap<BoxId, BoxIndex>,
    pub(in crate::wiring) starts: Vec<BuiltStart>,
    pub(in crate::wiring) left_out: Vec<LeftOut>,
    pub(in crate::wiring) graph: FlowGraph,
}

/// What every builder of one wiring build shares.
pub(in crate::wiring) struct Shared<'a> {
    pub(in crate::wiring) profile: &'a Profile,
    pub(in crate::wiring) factory: &'a ActionFactory,
    pub(in crate::wiring) requests: Requests,
    pub(in crate::wiring) logical: &'a LogicalDevice,
    pub(in crate::wiring) next_virtual: &'a Cell<u32>,
    pub(in crate::wiring) slots: &'a RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl<'a> Shared<'a> {
    /// A build context for a box (or a build hook: no place, no input).
    pub(in crate::wiring) fn context(
        &self,
        place: String,
        source: Option<(String, String, String)>,
        behavior: InputType,
    ) -> BuildContext<'a> {
        BuildContext {
            profile: self.profile,
            factory: self.factory,
            requests: self.requests.clone(),
            logical: self.logical,
            next_virtual: self.next_virtual,
            place,
            source,
            behavior,
            slots: self.slots,
        }
    }
}

/// A start's input as the build names it.
struct StartInput {
    key: InputKey,
    input_type: InputType,
    identifier: InputId,
    mode: String,
    behavior: InputType,
    virtual_button: Option<Element>,
    place: String,
    source: (String, String, String),
}

/// Every box and start of `profile` for the Run.
pub(in crate::wiring) fn build(shared: &Shared<'_>) -> Result<Built> {
    let profile = shared.profile;
    let graph = FlowGraph::of(profile);
    let inputs = start_inputs(profile)?;
    let index: HashMap<BoxId, BoxIndex> = graph
        .boxes()
        .iter()
        .enumerate()
        .map(|(i, id)| (id.clone(), BoxIndex(u32::try_from(i).unwrap_or(u32::MAX))))
        .collect();
    let mut left_out = Vec::new();
    let mut out: HashSet<BoxId> = HashSet::new();
    for boxes in graph.loops_without_wait() {
        log::warn!(target: "user", "{}", loop_line(profile, &graph, &boxes));
        out.extend(boxes.iter().cloned());
        left_out.push(LeftOut {
            boxes,
            why: LeftOutWhy::LoopWithoutWait,
            detail: String::new(),
        });
    }
    let returns = graph.loop_returns();
    // A kind this program doesn't know passes nothing on (16 S5), so no type goes on past it.
    let unknown: HashSet<BoxId> = graph
        .boxes()
        .iter()
        .filter(|id| {
            profile.action(id.as_str()).is_some()
                && !shared
                    .factory
                    .is_registered(graph.kind(id.as_str()).unwrap_or_default())
        })
        .cloned()
        .collect();
    // So a start's reach and its way while paused stop at them too.
    let graph = graph.passing_nothing_on(unknown.iter().map(String::as_str));
    let stops: HashSet<BoxId> = out.union(&unknown).cloned().collect();
    let (types, clashes) = box_types(
        &graph,
        |start| inputs.get(start).map(|i| i.behavior),
        &stops,
    );
    for clash in &clashes {
        if let Some(input) = inputs.get(&clash.start) {
            log::warn!(target: "system", "{}", clash.line(profile, &input.place));
        }
    }
    let mut boxes = Vec::with_capacity(graph.boxes().len());
    let mut told: HashSet<String> = HashSet::new();
    for id in graph.boxes() {
        let element = profile.action(id);
        let kind = graph.kind(id).unwrap_or_default().to_owned();
        let action = match (element, types.get(id.as_str())) {
            (Some(element), Some(&(behavior, first))) if !out.contains(id.as_str()) => {
                let input = &inputs[first];
                let ctx = shared.context(input.place.clone(), Some(input.source.clone()), behavior);
                // A box of a known kind whose settings can't be read is left out and the rest
                // runs (16 S5); it is kept in the profile as written.
                let (built, why, detail) = match ctx.build(element) {
                    Ok(built) => (built, LeftOutWhy::Unfinished, String::new()),
                    Err(e) => {
                        log::warn!(
                            target: "system",
                            "can't be read: {kind} on {}: {e} (left out of the running profile)",
                            input.place
                        );
                        (None, LeftOutWhy::Unreadable, e.to_string())
                    }
                };
                if built.is_none() {
                    left_out.push(LeftOut {
                        boxes: vec![id.clone()],
                        why,
                        detail,
                    });
                }
                built
            }
            _ => None,
        };
        let place = types
            .get(id.as_str())
            .map_or_else(String::new, |&(_, first)| inputs[first].place.clone());
        boxes.push(RunBox {
            id: id.clone(),
            left_out: action.is_none(),
            unknown: unknown.contains(id.as_str()),
            action,
            points: points(&graph, id, &index, &returns, &place, &mut told),
            monitor: element
                .map(monitor_action)
                .unwrap_or_else(|| MonitorAction {
                    tag: kind.clone(),
                    vjoy: None,
                    xbox: None,
                }),
            kind,
            round: 0,
        });
    }
    let starts = starts(&graph, &inputs, &index, &boxes, &mut told);
    Ok(Built {
        boxes,
        index,
        starts,
        left_out,
        graph,
    })
}

/// Each start's input, in the graph's start order (the profile's).
fn start_inputs(profile: &Profile) -> Result<HashMap<BoxId, StartInput>> {
    let mut found = HashMap::new();
    for input in &profile.inputs {
        let input_type = InputType::from_name(&input.input_type).map_err(|_| {
            // UNLOGGED: `from_name` already made (and logged) the "Invalid type in lookup" error.
            GremlinError::Profile(ErrorText::unlogged(format!(
                "Bad input type {}",
                input.input_type
            )))
        })?;
        let identifier = InputId::parse(input_type, &input.input_id)?;
        let device_guid = normalize_guid(&input.device_id);
        let place = describe_input(profile, &device_guid, input_type, identifier, &input.mode);
        let source = (
            device_guid.clone(),
            device_name(profile, &device_guid).to_owned(),
            mode_notice::input_word(input_type, identifier),
        );
        for binding in &input.bindings {
            let behavior = start_behavior(input_type, binding);
            found.insert(
                binding.id.clone(),
                StartInput {
                    key: InputKey {
                        device_guid: device_guid.clone(),
                        input_type,
                        identifier,
                    },
                    input_type,
                    identifier,
                    mode: input.mode.clone(),
                    behavior,
                    virtual_button: binding.virtual_button.clone(),
                    place: place.clone(),
                    source: source.clone(),
                },
            );
        }
    }
    Ok(found)
}

/// The input type a binding start brings (16 S6, 05 S164): its Treat as, else its input's type;
/// an axis or hat used as a button works as a button (its virtual button's binding).
pub(crate) fn start_behavior(input_type: InputType, binding: &Binding) -> InputType {
    if binding.virtual_button.is_some() {
        InputType::JoystickButton
    } else {
        InputType::from_name(&binding.behavior).unwrap_or(input_type)
    }
}

/// A box reached by starts of two input types (a file the editor would have refused, 16 S6):
/// it keeps working as the first start's type (05 S164).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TypeClash {
    pub(crate) box_id: BoxId,
    /// The type it keeps, the first start's.
    pub(crate) kept: InputType,
    /// The type the other start brings.
    pub(crate) other: InputType,
    /// That other start.
    pub(crate) start: BoxId,
}

impl TypeClash {
    /// The warning, for the log of a load or a Run: the box by its label (else its kind's shown
    /// name) and both types; `place` is the other start's input.
    pub(crate) fn line(&self, profile: &Profile, place: &str) -> String {
        let name = profile
            .action(&self.box_id)
            .map(|action| {
                property_text(action, "action-label")
                    .filter(|label| !label.trim().is_empty())
                    .unwrap_or_else(|| {
                        action_registry::shown_name(action.attribute("type").unwrap_or_default())
                    })
            })
            .unwrap_or_else(|| self.box_id.clone());
        format!(
            "Action '{name}' is used by inputs of different types ({} and {}); at {place} it \
             keeps working as {}.",
            self.kept.name(),
            self.other.name(),
            self.kept.name()
        )
    }
}

/// The input type each box works as (16 S6, 05 S164), the one rule of the Run and of a load:
/// what the first start that reaches it brings (`behavior` of a start id; a start with none is
/// skipped), through each point's declared type (Axis Delta and Hat Buttons pass buttons), with
/// that start's id. A box reached as two types keeps the first and is listed once in the clashes.
/// The boxes in `out` get a type but pass nothing on: the Run gives its loops without a Wait box
/// and its boxes of a kind it doesn't know (16 S5), so a box only past them gets no type.
pub(crate) fn box_types<'g>(
    graph: &'g FlowGraph,
    behavior: impl Fn(&str) -> Option<InputType>,
    out: &HashSet<BoxId>,
) -> (HashMap<&'g str, (InputType, &'g str)>, Vec<TypeClash>) {
    let mut types: HashMap<&str, (InputType, &str)> = HashMap::new();
    let mut clashes: Vec<TypeClash> = Vec::new();
    for start in graph.starts() {
        let Some(brought) = behavior(&start.start) else {
            continue;
        };
        let first = start.start.as_str();
        let mut stack: Vec<(&BoxConnection, InputType)> = graph
            .outs(first)
            .into_iter()
            .rev()
            .map(|c| (c, brought))
            .collect();
        while let Some((connection, brings)) = stack.pop() {
            let to = connection.to.as_str();
            let Some(kind) = graph.kind(to) else {
                continue;
            };
            match types.get(to) {
                Some(&(had, _)) => {
                    if had != brings && !clashes.iter().any(|c| c.box_id == to) {
                        clashes.push(TypeClash {
                            box_id: to.to_owned(),
                            kept: had,
                            other: brings,
                            start: first.to_owned(),
                        });
                    }
                    continue;
                }
                None => {
                    types.insert(to, (brings, first));
                }
            }
            if out.contains(to) {
                continue;
            }
            let passes = action_registry::get(kind)
                .and_then(|d| d.point_type)
                .unwrap_or(brings);
            for next in graph.outs(to).into_iter().rev() {
                stack.push((next, passes));
            }
        }
    }
    (types, clashes)
}

/// A box's points with their connections, in point order, each lowest number first.
fn points(
    graph: &FlowGraph,
    id: &str,
    index: &HashMap<BoxId, BoxIndex>,
    returns: &HashSet<ConnectionId>,
    place: &str,
    told: &mut HashSet<String>,
) -> Vec<RunPoint> {
    let mut points: Vec<(String, Vec<Link>)> = Vec::new();
    for connection in graph.outs(id) {
        let link = link_of(connection, index, returns, place, told);
        match points.last_mut() {
            Some((name, links)) if *name == connection.point => links.push(link),
            _ => points.push((connection.point.clone(), vec![link])),
        }
    }
    points
        .into_iter()
        .map(|(name, links)| RunPoint {
            name,
            links: links.into(),
        })
        .collect()
}

fn link_of(
    connection: &BoxConnection,
    index: &HashMap<BoxId, BoxIndex>,
    returns: &HashSet<ConnectionId>,
    place: &str,
    told: &mut HashSet<String>,
) -> Link {
    let to = index.get(&connection.to).copied();
    if to.is_none() && told.insert(connection.to.clone()) {
        // 05 S67: the connection to the missing box is left out; the ones beside it run.
        log::warn!(
            target: "system",
            "{place}: the action {} is missing from the profile and is left out.",
            connection.to
        );
    }
    Link {
        connection: connection.id.clone(),
        to,
        around_loop: returns.contains(&connection.id),
    }
}

/// Each start with its links, the boxes it reaches and its way to the boxes that run while
/// paused, in the graph's order (the profile's).
fn starts(
    graph: &FlowGraph,
    inputs: &HashMap<BoxId, StartInput>,
    index: &HashMap<BoxId, BoxIndex>,
    boxes: &[RunBox],
    told: &mut HashSet<String>,
) -> Vec<BuiltStart> {
    let no_returns = HashSet::new();
    let keeps_running = |id: &str| {
        graph
            .kind(id)
            .and_then(action_registry::get)
            .is_some_and(|d| d.runs_while_paused)
    };
    graph
        .starts()
        .iter()
        .filter_map(|start| {
            let input = inputs.get(&start.start)?;
            let at = |id: &String| index.get(id).copied();
            // A cut start builds no links (38 a: it is still its mode's own binding of the
            // control, so a child mode's cut binding keeps the parent's out).
            let cut = graph.gate_cut(&start.start);
            let links: Vec<Link> = graph
                .out(&start.start, crate::flow::OUT)
                .iter()
                .filter(|_| cut.is_none())
                .map(|c| link_of(c, index, &no_returns, &input.place, told))
                .collect();
            let monitor = links
                .iter()
                .filter_map(|l| l.to)
                .filter_map(|i| boxes.get(i.0 as usize))
                .map(|b| b.monitor.clone())
                .collect();
            let paused_path: HashSet<BoxIndex> = graph
                .on_paths_to(&start.start, &keeps_running)
                .iter()
                .filter_map(at)
                .collect();
            Some(BuiltStart {
                id: BindingId {
                    device: input.key.device_guid.clone(),
                    control: control_text(input.input_type, input.identifier),
                    mode: input.mode.clone(),
                    n: start.n,
                },
                start: start.start.clone(),
                key: input.key.clone(),
                input_type: input.input_type,
                mode: input.mode.clone(),
                virtual_button: input.virtual_button.clone(),
                links: links.into(),
                reach: graph
                    .reach(&[start.start.as_str()])
                    .iter()
                    .filter_map(at)
                    .collect(),
                cut,
                paused_path: Arc::new(paused_path),
                monitor,
            })
        })
        .collect()
}

/// The one user-log line of a loop with no Wait box (16 S26, 06 S199): the boxes by their
/// shown names, and the control and mode of the first binding that reaches it.
pub(in crate::wiring) fn loop_line(
    profile: &Profile,
    graph: &FlowGraph,
    boxes: &[BoxId],
) -> String {
    let names: Vec<String> = boxes
        .iter()
        .map(|id| action_registry::shown_name(graph.kind(id).unwrap_or_default()))
        .collect();
    let first = boxes.first().map(String::as_str).unwrap_or_default();
    let at = graph
        .starts_reaching(first)
        .into_iter()
        .find_map(|start| {
            let input_type = InputType::from_name(&start.input_type).ok()?;
            let identifier = InputId::parse(input_type, &start.input_id).ok()?;
            let guid = normalize_guid(&start.device);
            Some(format!(
                " ({} {}, Mode {})",
                device_name(profile, &guid),
                mode_notice::input_word(input_type, identifier),
                start.mode
            ))
        })
        .unwrap_or_default();
    format!(
        "These boxes loop without a Wait box, so the profile leaves them out: {}{at}.",
        names.join(", ")
    )
}
