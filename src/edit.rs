//! Changes to a body. What comes out passes the same checks as what went in.

use crate::{Cell, Component, Content, Layout, Node, Place};

/// Where a node goes when it is moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Destination {
    /// The path of a `div`: the position of each node in its container, from the root.
    pub container: Vec<usize>,
    /// It goes before what is there now, or last when it is the number of children.
    pub index: usize,
    /// It replaces the one the node had, which was for another container.
    pub place: Option<Place>,
}

impl Node {
    /// What is in a `div`, in order.
    pub fn children(&self) -> &[Content] {
        self.slots.get("children").map_or(&[], Vec::as_slice)
    }

    fn at(&self, path: &[usize]) -> Option<&Node> {
        path.iter()
            .try_fold(self, |node, index| match node.children().get(*index)? {
                Content::Node(node) => Some(&**node),
                _ => None,
            })
    }

    fn at_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        path.iter().try_fold(self, |node, index| {
            match node.slots.get_mut("children")?.get_mut(*index)? {
                Content::Node(node) => Some(&mut **node),
                _ => None,
            }
        })
    }
}

impl Component {
    /// The node of the body in this path. The root is in the empty one.
    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        self.body.as_ref()?.at(path)
    }

    /// What is in this path of the body, which can be a text. The root is always a node, so it is
    /// not here.
    pub fn content(&self, path: &[usize]) -> Option<&Content> {
        let (index, container) = path.split_last()?;
        self.node(container)?.children().get(*index)
    }

    pub fn content_mut(&mut self, path: &[usize]) -> Option<&mut Content> {
        let (index, container) = path.split_last()?;
        let slots = &mut self.node_mut(container)?.slots;
        slots.get_mut("children")?.get_mut(*index)
    }

    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        self.body.as_mut()?.at_mut(path)
    }

    /// Changes how a `div` places its children. What they said about their cells is kept as far
    /// as it fits in the new layout. Nothing changes when it is not a `div`.
    pub fn set_layout(&mut self, path: &[usize], layout: Option<Layout>) -> Option<()> {
        let node = self.node_mut(path).filter(|node| node.element == "div")?;
        for content in node.slots.values_mut().flatten() {
            let Content::Node(child) = content else {
                continue;
            };
            let Some(Place::Cell(cell)) = &mut child.place else {
                continue;
            };
            let Some(Layout::Grid(grid)) = &layout else {
                child.place = None;
                continue;
            };
            fit(&mut cell.column, &mut cell.column_span, Some(grid.columns));
            fit(&mut cell.row, &mut cell.row_span, grid.rows);
            if *cell == Cell::default() {
                child.place = None;
            }
        }
        node.layout = layout;
        Some(())
    }

    /// Moves a node with all that is in it, or a text, and returns its new path. Nothing changes
    /// when it can't go there: the root can't be moved, nothing goes inside itself, and only a node
    /// can say its place.
    pub fn move_node(&mut self, from: &[usize], to: Destination) -> Option<Vec<usize>> {
        let (&position, parent) = from.split_last()?;
        let Destination {
            mut container,
            mut index,
            place,
        } = to;
        if !matches!(self.content(from)?, Content::Node(_)) && place.is_some() {
            return None;
        }
        let target = self.node(&container)?;
        if container.starts_with(from) || target.element != "div" || index > target.children().len()
        {
            return None;
        }

        // Without it, what came after it in its container is one position before.
        if container == parent {
            index -= usize::from(index > position);
        } else if container.starts_with(parent) && container[parent.len()] > position {
            container[parent.len()] -= 1;
        }

        let body = self.body.as_mut()?;
        let slots = &mut body.at_mut(parent)?.slots;
        let siblings = slots.get_mut("children")?;
        let mut content = siblings.remove(position);
        if siblings.is_empty() {
            slots.remove("children");
        }
        if let Content::Node(node) = &mut content {
            node.place = place;
        }
        let target = body.at_mut(&container)?;
        let siblings = target.slots.entry("children".into()).or_default();
        siblings.insert(index, content);
        container.push(index);
        Some(container)
    }
}

/// Takes a cell back into a grid that has fewer columns or rows.
fn fit(start: &mut Option<u16>, span: &mut u16, count: Option<u16>) {
    if let Some(count) = count {
        *span = (*span).min(count);
        *start = start.map(|start| start.min(count - *span + 1));
    }
}
