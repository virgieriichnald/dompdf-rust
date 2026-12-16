use super::*;

#[derive(Clone, Copy)]
pub(super) struct FontRefs {
    pub(super) type0: Ref,
    pub(super) cid: Ref,
    pub(super) descriptor: Ref,
    pub(super) file: Ref,
    pub(super) to_unicode: Ref,
}

#[derive(Clone, Copy)]
pub(super) struct FormFont<'a> {
    pub(super) id: Ref,
    pub(super) font: FontId,
    pub(super) embedded: Option<&'a crate::layout::EmbeddedFont>,
}

pub(super) struct FormRefs<'a> {
    pub(super) field: Ref,
    pub(super) appearances: (Ref, Ref),
    pub(super) struct_parent: i32,
    pub(super) font: FormFont<'a>,
}

pub(super) struct OutlineNode {
    pub(super) id: Ref,
    pub(super) level: usize,
    pub(super) title: String,
    pub(super) page: usize,
    pub(super) top: f32,
    pub(super) parent: Option<usize>,
    pub(super) prev: Option<usize>,
    pub(super) next: Option<usize>,
    pub(super) first: Option<usize>,
    pub(super) last: Option<usize>,
}

pub(super) fn build_outline_nodes(document: &Document, ids: &[Ref]) -> Vec<OutlineNode> {
    let mut nodes = document
        .bookmarks
        .iter()
        .zip(ids.iter().copied())
        .map(|(bookmark, id)| OutlineNode {
            id,
            level: bookmark.level,
            title: bookmark.title.clone(),
            page: bookmark.page,
            top: bookmark.top,
            parent: None,
            prev: None,
            next: None,
            first: None,
            last: None,
        })
        .collect::<Vec<_>>();
    let max_level = nodes.iter().map(|node| node.level).max().unwrap_or(1);
    let mut stack: Vec<usize> = Vec::new();
    let mut last_at_level = vec![None; max_level + 2];

    for index in 0..nodes.len() {
        let level = nodes[index].level;
        while stack
            .last()
            .is_some_and(|&parent| nodes[parent].level >= level)
        {
            stack.pop();
        }
        let parent = stack.last().copied();
        let prev = last_at_level[level];
        nodes[index].parent = parent;
        nodes[index].prev = prev;
        if let Some(prev) = prev {
            nodes[prev].next = Some(index);
        }
        if let Some(parent) = parent {
            if nodes[parent].first.is_none() {
                nodes[parent].first = Some(index);
            }
            nodes[parent].last = Some(index);
        }
        last_at_level[level] = Some(index);
        stack.push(index);
    }

    nodes
}

pub(super) fn outline_descendant_count(nodes: &[OutlineNode], index: usize) -> usize {
    let mut count = 0;
    let mut child = nodes[index].first;
    while let Some(index) = child {
        count += 1 + outline_descendant_count(nodes, index);
        child = nodes[index].next;
    }
    count
}
