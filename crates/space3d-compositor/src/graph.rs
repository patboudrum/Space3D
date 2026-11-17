//! The graph: nodes, links, validation, ordering and the file format.

use serde::{Deserialize, Serialize};

use crate::error::GraphError;
use crate::kind::NodeKind;

/// Version of the graph file; bump when the format changes incompatibly.
pub const GRAPH_FORMAT_VERSION: u32 = 1;

/// Identifier of a node, unique in its graph and never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// A node and what feeds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Identifier.
    pub id: NodeId,
    /// What it does.
    pub kind: NodeKind,
    /// The node feeding each input (`None` = nothing: that input reads black).
    pub inputs: Vec<Option<NodeId>>,
    /// Place on the editor's canvas.
    pub position: [f32; 2],
}

/// A compositing graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    nodes: Vec<Node>,
    next_id: u32,
}

#[derive(Serialize, Deserialize)]
struct GraphFile {
    version: u32,
    graph: Graph,
}

impl Default for Graph {
    /// The usual start: the image `"image"`, exposure, saturation, output.
    fn default() -> Self {
        let mut graph = Self::empty();
        let source = graph.add(NodeKind::Source {
            name: "image".into(),
        });
        let exposure = graph.add(NodeKind::Exposure { stops: 0.0 });
        let saturation = graph.add(NodeKind::Saturation { amount: 1.0 });
        let output = graph.add(NodeKind::Output);
        for (to, from) in [
            (exposure, source),
            (saturation, exposure),
            (output, saturation),
        ] {
            graph
                .connect(to, 0, from)
                .expect("the default chain is valid");
        }
        for (i, node) in graph.nodes.iter_mut().enumerate() {
            node.position = [20.0 + 250.0 * i as f32, 30.0];
        }
        graph
    }
}

impl Graph {
    /// A graph without any node.
    pub fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            next_id: 0,
        }
    }

    /// The nodes, by increasing id.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The node with this id.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Edits the parameters of a node. Changing the *kind* of node is not possible (the inputs
    /// would no longer fit): the new kind must take as many inputs as the old one.
    pub fn set_kind(&mut self, id: NodeId, kind: NodeKind) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or(GraphError::NoNode(id))?;
        if kind.input_count() != node.inputs.len() {
            return Err(GraphError::NoInput(id, kind.input_count()));
        }
        node.kind = kind;
        Ok(())
    }

    /// Moves a node on the editor's canvas (this changes nothing in the image).
    pub fn set_position(&mut self, id: NodeId, position: [f32; 2]) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or(GraphError::NoNode(id))?;
        node.position = position;
        Ok(())
    }

    /// Adds an unconnected node.
    pub fn add(&mut self, kind: NodeKind) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(Node {
            id,
            inputs: vec![None; kind.input_count()],
            kind,
            position: [0.0, 0.0],
        });
        id
    }

    /// Removes a node and every link from it.
    pub fn remove(&mut self, id: NodeId) -> Result<(), GraphError> {
        let at = self
            .nodes
            .iter()
            .position(|n| n.id == id)
            .ok_or(GraphError::NoNode(id))?;
        self.nodes.remove(at);
        for slot in self.nodes.iter_mut().flat_map(|n| &mut n.inputs) {
            if *slot == Some(id) {
                *slot = None;
            }
        }
        Ok(())
    }

    /// Feeds input `slot` of `to` with the result of `from` (replacing what fed it).
    pub fn connect(&mut self, to: NodeId, slot: usize, from: NodeId) -> Result<(), GraphError> {
        let source = self.node(from).ok_or(GraphError::NoNode(from))?;
        if source.kind == NodeKind::Output {
            return Err(GraphError::FromOutput(from));
        }
        let target = self.node(to).ok_or(GraphError::NoNode(to))?;
        if slot >= target.inputs.len() {
            return Err(GraphError::NoInput(to, slot));
        }
        if self.depends_on(from, to) {
            return Err(GraphError::Cycle { from, to });
        }
        let target = self.nodes.iter_mut().find(|n| n.id == to).expect("checked");
        target.inputs[slot] = Some(from);
        Ok(())
    }

    /// Empties input `slot` of `to`.
    pub fn disconnect(&mut self, to: NodeId, slot: usize) -> Result<(), GraphError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.id == to)
            .ok_or(GraphError::NoNode(to))?;
        *node
            .inputs
            .get_mut(slot)
            .ok_or(GraphError::NoInput(to, slot))? = None;
        Ok(())
    }

    /// Whether `node` is `upstream` or is fed, however far, by it.
    fn depends_on(&self, node: NodeId, upstream: NodeId) -> bool {
        let mut stack = vec![node];
        let mut seen = vec![];
        while let Some(id) = stack.pop() {
            if id == upstream {
                return true;
            }
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            if let Some(n) = self.node(id) {
                stack.extend(n.inputs.iter().flatten());
            }
        }
        false
    }

    /// The first output node.
    pub fn output(&self) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|n| n.kind == NodeKind::Output)
            .map(|n| n.id)
    }

    /// The nodes `target` needs, feeders first, `target` last. Each appears once.
    pub fn order_for(&self, target: NodeId) -> Vec<NodeId> {
        let mut order = Vec::new();
        // Depth-first, post-order, with an explicit stack (graphs may be deep).
        let mut stack = vec![(target, false)];
        while let Some((id, expanded)) = stack.pop() {
            if expanded {
                order.push(id);
                continue;
            }
            if order.contains(&id) {
                continue;
            }
            stack.push((id, true));
            if let Some(node) = self.node(id) {
                for &input in node.inputs.iter().rev().flatten() {
                    if !order.contains(&input) {
                        stack.push((input, false));
                    }
                }
            }
        }
        order
    }

    /// The names of the sources the output reads, each once, in evaluation order. Sources the
    /// output does not reach are not evaluated and so not listed.
    pub fn source_names(&self) -> Vec<&str> {
        let Some(output) = self.output() else {
            return Vec::new();
        };
        let mut names: Vec<&str> = Vec::new();
        for id in self.order_for(output) {
            if let Some(NodeKind::Source { name }) = self.node(id).map(|n| &n.kind)
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        names
    }

    /// The text of the graph file.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&GraphFile {
            version: GRAPH_FORMAT_VERSION,
            graph: self.clone(),
        })
        .expect("a graph always serialises")
    }

    /// Reads and checks a graph file: version, ids, number of inputs, links and cycles.
    pub fn from_json(text: &str) -> Result<Self, GraphError> {
        #[derive(Deserialize)]
        struct Probe {
            version: u32,
        }
        let probe: Probe =
            serde_json::from_str(text).map_err(|e| GraphError::Parse(e.to_string()))?;
        if probe.version != GRAPH_FORMAT_VERSION {
            return Err(GraphError::Version(probe.version));
        }
        let mut file: GraphFile =
            serde_json::from_str(text).map_err(|e| GraphError::Parse(e.to_string()))?;
        file.graph.pad_inputs();
        file.graph.validate()?;
        Ok(file.graph)
    }

    /// Gives nodes saved when they had fewer inputs the empty inputs they have gained since (a
    /// mix gained its mask), so that older files still read.
    fn pad_inputs(&mut self) {
        for node in &mut self.nodes {
            let wanted = node.kind.input_count();
            if node.inputs.len() < wanted {
                node.inputs.resize(wanted, None);
            }
        }
    }

    fn validate(&self) -> Result<(), GraphError> {
        for (i, node) in self.nodes.iter().enumerate() {
            let duplicate = self.nodes[..i].iter().any(|n| n.id == node.id);
            if duplicate || node.id.0 >= self.next_id {
                return Err(GraphError::Parse(format!("bad node id {}", node.id.0)));
            }
            if node.inputs.len() != node.kind.input_count() {
                return Err(GraphError::NoInput(node.id, node.inputs.len()));
            }
            for &from in node.inputs.iter().flatten() {
                let source = self.node(from).ok_or(GraphError::NoNode(from))?;
                if source.kind == NodeKind::Output {
                    return Err(GraphError::FromOutput(from));
                }
                if self.depends_on(from, node.id) {
                    return Err(GraphError::Cycle { from, to: node.id });
                }
            }
        }
        Ok(())
    }
}
