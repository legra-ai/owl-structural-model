//! Iterative strongly-connected-component condensation (Tarjan).

/// Condenses the part of a graph reachable from one start node.
///
/// Uses an explicit work stack instead of recursion, so depth is bounded by
/// memory rather than the call stack. Work is linear in reachable nodes and
/// edges.
pub(super) struct Condensation<'g> {
    successors: &'g [Vec<usize>],
    order: Vec<Option<usize>>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    stack: Vec<usize>,
    components: Vec<Vec<usize>>,
}

impl<'g> Condensation<'g> {
    pub(super) fn new(successors: &'g [Vec<usize>]) -> Self {
        let count = successors.len();
        Self {
            successors,
            order: vec![None; count],
            low: vec![0; count],
            on_stack: vec![false; count],
            stack: Vec::new(),
            components: Vec::new(),
        }
    }

    /// Components reachable from `start`, each emitted after every component
    /// it reaches: successors first, `start`'s component last.
    pub(super) fn run(mut self, start: usize) -> Vec<Vec<usize>> {
        let mut next_order = 0;
        let mut work: Vec<(usize, usize)> = Vec::new();
        self.enter(start, &mut next_order);
        work.push((start, 0));
        while let Some(frame) = work.last_mut() {
            let (node, edge) = *frame;
            if let Some(&successor) = self.successors[node].get(edge) {
                frame.1 += 1;
                match self.order[successor] {
                    None => {
                        self.enter(successor, &mut next_order);
                        work.push((successor, 0));
                    }
                    Some(order) if self.on_stack[successor] => {
                        self.low[node] = self.low[node].min(order);
                    }
                    Some(_) => {}
                }
            } else {
                work.pop();
                if let Some(&(parent, _)) = work.last() {
                    self.low[parent] = self.low[parent].min(self.low[node]);
                }
                if Some(self.low[node]) == self.order[node] {
                    self.close(node);
                }
            }
        }
        self.components
    }

    fn enter(&mut self, node: usize, next_order: &mut usize) {
        self.order[node] = Some(*next_order);
        self.low[node] = *next_order;
        *next_order += 1;
        self.stack.push(node);
        self.on_stack[node] = true;
    }

    fn close(&mut self, root: usize) {
        let mut component = Vec::new();
        while let Some(member) = self.stack.pop() {
            self.on_stack[member] = false;
            component.push(member);
            if member == root {
                break;
            }
        }
        self.components.push(component);
    }
}
