// SPDX-License-Identifier: GPL-3.0-only

//! The graph of a whole profile (16 S1, S2): every input's binding starts, numbered among their
//! input's starts, with their connections, and the library's boxes.

use super::graph::FlowGraph;
use super::{Gate, StartRef};
use crate::profile_xml::Profile;

impl FlowGraph {
    /// The graph of `profile`: each input's starts in file order, `n` from 1 (the
    /// `BindingId.n`), with their connections, and every box of the library.
    pub fn of(profile: &Profile) -> Self {
        #[cfg(any(test, feature = "count-graph-builds"))]
        super::build_count::graph_built();
        let detached: Vec<(&str, Vec<Gate>)> = profile
            .inputs
            .iter()
            .flat_map(|input| &input.bindings)
            .map(|binding| {
                let gates = Gate::ALL
                    .into_iter()
                    .filter(|gate| !binding.gate_leaders.is_whole(*gate))
                    .collect();
                (binding.id.as_str(), gates)
            })
            .collect();
        let starts = profile
            .inputs
            .iter()
            .flat_map(|input| {
                input.bindings.iter().zip(1u32..).map(move |(binding, n)| {
                    let start = StartRef {
                        device: input.device_id.clone(),
                        input_type: input.input_type.clone(),
                        input_id: input.input_id.clone(),
                        mode: input.mode.clone(),
                        start: binding.id.clone(),
                        n,
                    };
                    (start, binding.connections.clone())
                })
            })
            .collect();
        Self::from_parts(starts, &profile.library).with_detached_gates(detached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_xml::read;

    const TWO_STARTS: &str = r#"<profile version="17">
    <inputs>
        <input>
            <device-id>dev</device-id>
            <input-type>axis</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s1">
                <behavior>axis</behavior>
                <connect id="c1" to="curve"/>
            </binding>
            <binding id="s2">
                <behavior>button</behavior>
                <virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit></virtual-button>
                <connect id="c2" to="key"/>
                <connect id="c3" to="curve"/>
            </binding>
        </input>
        <input>
            <device-id>dev</device-id>
            <input-type>button</input-type>
            <mode>Combat</mode>
            <input-id>2</input-id>
            <binding id="s3">
                <behavior>button</behavior>
                <connect id="c4" to="key"/>
            </binding>
        </input>
    </inputs>
    <library>
        <action id="curve" type="response-curve">
            <connect id="c5" point="out" to="out1"/>
        </action>
        <action id="key" type="map-to-keyboard"/>
        <action id="out1" type="map-to-vjoy"/>
    </library>
</profile>"#;

    /// 16 S1, S2: the starts carry their control, mode and place among the input's starts, and
    /// their connections in order; a box reached from two starts lists both. Old code: no graph.
    #[test]
    fn the_profile_graph_has_each_start_with_its_number_and_connections() {
        let graph = FlowGraph::of(&read(TWO_STARTS).unwrap());
        let starts: Vec<(&str, &str, &str, u32)> = graph
            .starts()
            .iter()
            .map(|s| (s.start.as_str(), s.input_id.as_str(), s.mode.as_str(), s.n))
            .collect();
        assert_eq!(
            starts,
            [
                ("s1", "1", "Default", 1),
                ("s2", "1", "Default", 2),
                ("s3", "2", "Combat", 1)
            ]
        );
        assert_eq!(graph.starts()[0].device, "dev");
        assert_eq!(graph.starts()[0].input_type, "axis");
        let to: Vec<(&str, &str, u32)> = graph
            .out("s2", crate::flow::OUT)
            .iter()
            .map(|c| (c.id.as_str(), c.to.as_str(), c.order))
            .collect();
        assert_eq!(to, [("c2", "key", 1), ("c3", "curve", 2)]);
        assert_eq!(graph.kind("curve"), Some("response-curve"));
        assert_eq!(graph.kind("s1"), None);
        let users: Vec<String> = graph
            .starts_reaching("out1")
            .into_iter()
            .map(|s| s.start)
            .collect();
        assert_eq!(users, ["s1", "s2"]);
        assert_eq!(graph.reach(&["s3"]), ["key"]);
    }
}
