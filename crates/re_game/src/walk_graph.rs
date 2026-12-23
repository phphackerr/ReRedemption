//! The floors of a level and the ways between them, which a walk is routed along.

use re_formats::{NilPathLink, NilPathNode};

/// The link's start is a wall end: a walker keeps its radius away from it.
const LINK_STARTS_AT_WALL: u16 = 1;
/// The link's far end is a wall end.
const LINK_ENDS_AT_WALL: u16 = 2;
/// Only the player may take the link.
const LINK_PLAYER_ONLY: u16 = 4;
/// The link leaves a stair: stepping onto such a floor is no stop on the way.
const LINK_FROM_STAIR: u16 = 8;

/// The longest walk that is routed.
const LONGEST_ROUTE: f32 = 5000.0;
/// What each further floor on the way counts for.
const FLOOR_COST: f32 = 10.0;
/// How near a link's end is ever walked through.
const LINK_END_MARGIN: f32 = 0.5;
/// The most stops a walk is made of.
const MOST_STOPS: usize = 255;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WalkGraph {
    nodes: Vec<NilPathNode>,
}

#[derive(Debug, Clone, Copy)]
struct Reached {
    /// Where the walk steps onto the floor.
    at: [f32; 3],
    walked: f32,
    estimate: f32,
    from: Option<usize>,
}

impl WalkGraph {
    pub(crate) fn new(nodes: Vec<NilPathNode>) -> Self {
        Self { nodes }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub(crate) fn edges(&self, node: u32) -> Option<&[[f32; 3]]> {
        self.nodes
            .get(node as usize)
            .map(|node| node.edges.as_slice())
    }

    /// The ways from a floor onto the ones beside it.
    pub(crate) fn links(&self, node: u32) -> &[NilPathLink] {
        self.nodes
            .get(node as usize)
            .map_or(&[], |node| node.links.as_slice())
    }

    /// The stops on the way from `start` on floor `start_node` to `goal` on floor `goal_node`:
    /// the spot where each floor in between is stepped onto, leaving out `goal` itself. A walker
    /// of `radius` keeps clear of the walls beside each way through. `None` when there is no way.
    pub(crate) fn route(
        &self,
        start: [f32; 3],
        start_node: u32,
        goal: [f32; 3],
        goal_node: u32,
        radius: f32,
        is_player: bool,
    ) -> Option<Vec<[f32; 3]>> {
        let (start_node, goal_node) = (start_node as usize, goal_node as usize);
        if start_node >= self.nodes.len() || goal_node >= self.nodes.len() {
            return None;
        }
        if start_node == goal_node {
            return Some(Vec::new());
        }
        let start_at = glam::Vec3::from_array(start);
        let goal_at = glam::Vec3::from_array(goal);
        let heading = (goal_at - start_at).normalize_or_zero();

        let mut reached: Vec<Option<Reached>> = vec![None; self.nodes.len()];
        reached[start_node] = Some(Reached {
            at: start,
            walked: 0.0,
            estimate: start_at.distance(goal_at),
            from: None,
        });
        // The floors still to look round from, the most promising last.
        let mut open = vec![start_node];
        while let Some(current) = open.pop() {
            if current == goal_node {
                return self.stops(&reached, goal_node);
            }
            let here = reached[current].expect("an open floor was reached");
            for link in &self.nodes[current].links {
                let Some(next) = link.node.map(|node| node as usize) else {
                    continue;
                };
                if (link.flags & LINK_PLAYER_ONLY != 0 && !is_player)
                    || next >= self.nodes.len()
                    || leads_through(&reached, current, next)
                {
                    continue;
                }
                let at = link_crossing(link, start_at, heading, radius);
                let walked = at.distance(glam::Vec3::from_array(here.at)) + here.walked;
                if !(walked <= LONGEST_ROUTE) {
                    continue;
                }
                let estimate = at.distance(goal_at) + walked + FLOOR_COST;
                if reached[next].is_some_and(|before| before.estimate <= estimate) {
                    continue;
                }
                open.retain(|&floor| floor != next);
                reached[next] = Some(Reached {
                    at: at.to_array(),
                    walked,
                    estimate,
                    from: Some(current),
                });
                let place = open.partition_point(|&floor| {
                    reached[floor].is_some_and(|other| other.estimate > estimate)
                });
                open.insert(place, next);
            }
        }
        None
    }

    fn stops(&self, reached: &[Option<Reached>], goal_node: usize) -> Option<Vec<[f32; 3]>> {
        let mut stops = Vec::new();
        let mut node = goal_node;
        while let Some(Reached {
            at,
            from: Some(from),
            ..
        }) = reached[node]
        {
            let on_stair = self.nodes[node]
                .links
                .iter()
                .any(|link| link.flags & LINK_FROM_STAIR != 0);
            if !on_stair {
                stops.push(at);
                if stops.len() > MOST_STOPS {
                    return None;
                }
            }
            node = from;
        }
        stops.reverse();
        Some(stops)
    }
}

/// Whether the way to floor `node` already leads over floor `other`.
fn leads_through(reached: &[Option<Reached>], node: usize, other: usize) -> bool {
    let mut node = node;
    loop {
        if node == other {
            return true;
        }
        match reached[node].and_then(|reached| reached.from) {
            Some(from) => node = from,
            None => return false,
        }
    }
}

/// Where a walk heading straight from `start` along `heading` best crosses `link`: the spot
/// nearest that line which is clear of the walls at the link's ends.
fn link_crossing(
    link: &NilPathLink,
    start: glam::Vec3,
    heading: glam::Vec3,
    radius: f32,
) -> glam::Vec3 {
    let link_start = glam::Vec3::from_array(link.start);
    let along = glam::Vec3::from_array(link.direction);
    let across = heading.cross(along);
    let mut distance = 0.0;
    if across.length() >= 0.001 {
        let side = across.normalize().cross(heading).normalize_or_zero();
        let nearest = -(link_start - start).dot(side) / side.dot(along);
        let first = if link.flags & LINK_STARTS_AT_WALL != 0 {
            radius
        } else {
            0.0
        };
        let last = if link.flags & LINK_ENDS_AT_WALL != 0 {
            link.length - radius
        } else {
            link.length
        };
        let wanted = if first <= last {
            nearest.clamp(first, last)
        } else if nearest >= 0.0 {
            // Too narrow to keep clear of both walls.
            nearest.min(link.length)
        } else {
            LINK_END_MARGIN
        };
        distance = if wanted < LINK_END_MARGIN {
            LINK_END_MARGIN
        } else {
            wanted.min(link.length - LINK_END_MARGIN)
        };
    }
    link_start + along * distance
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(node: u32, flags: u16, start: [f32; 3], end: [f32; 3]) -> NilPathLink {
        let (start_at, end_at) = (glam::Vec3::from_array(start), glam::Vec3::from_array(end));
        NilPathLink {
            flags,
            node: Some(node),
            length: start_at.distance(end_at),
            direction: (end_at - start_at).normalize().to_array(),
            start,
        }
    }

    /// Two ways of going: an upper floor (0), a ramp (1) at its far end and a lower floor (2)
    /// lying right under the upper floor's edge.
    fn ledge(ramp_flags: u16) -> WalkGraph {
        let node = |links| NilPathNode {
            links,
            edges: Vec::new(),
        };
        let top = ([100.0, 200.0, 100.0], [100.0, 260.0, 100.0]);
        let bottom = ([200.0, 200.0, 0.0], [200.0, 260.0, 0.0]);
        WalkGraph::new(vec![
            node(vec![link(1, ramp_flags | 3, top.0, top.1)]),
            node(vec![
                link(0, ramp_flags | 3, top.0, top.1),
                link(2, ramp_flags | 3, bottom.0, bottom.1),
            ]),
            node(vec![link(1, ramp_flags | 3, bottom.0, bottom.1)]),
        ])
    }

    #[test]
    fn a_walk_below_a_ledge_goes_down_the_ramp() {
        let stops = ledge(0)
            .route([90.0, 10.0, 100.0], 0, [220.0, 10.0, 0.0], 2, 20.0, true)
            .expect("a way down");
        assert_eq!(stops.len(), 2);
        // Each way through is taken a radius off the wall at its near end.
        for (stop, expected) in stops
            .iter()
            .zip([[100.0, 220.0, 100.0], [200.0, 220.0, 0.0]])
        {
            for axis in 0..3 {
                assert!((stop[axis] - expected[axis]).abs() < 0.01, "{stops:?}");
            }
        }
    }

    #[test]
    fn floors_with_no_way_between_them_have_no_route() {
        let mut graph = ledge(0);
        graph.nodes[1].links.pop();
        assert_eq!(
            graph.route([90.0, 10.0, 100.0], 0, [220.0, 10.0, 0.0], 2, 20.0, true),
            None
        );
    }

    #[test]
    fn a_way_for_the_player_only_is_closed_to_others() {
        let graph = ledge(LINK_PLAYER_ONLY);
        let route = |is_player| {
            graph.route(
                [90.0, 10.0, 100.0],
                0,
                [220.0, 10.0, 0.0],
                2,
                20.0,
                is_player,
            )
        };
        assert!(route(true).is_some());
        assert!(route(false).is_none());
    }

    #[test]
    fn a_stair_is_walked_without_stops_on_its_risers() {
        let stops = ledge(LINK_FROM_STAIR)
            .route([90.0, 10.0, 100.0], 0, [220.0, 10.0, 0.0], 2, 20.0, true)
            .expect("a way down");
        assert!(stops.is_empty());
    }

    #[test]
    fn a_walk_on_one_floor_has_no_stops() {
        assert_eq!(
            ledge(0).route([0.0; 3], 0, [50.0, 0.0, 0.0], 0, 20.0, true),
            Some(Vec::new())
        );
    }
}
