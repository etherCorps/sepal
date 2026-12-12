//! sepal patch (17): `position: sticky`.
//!
//! Taffy lays a sticky box out in normal flow and leaves its insets alone: they
//! are thresholds against a scrollport, and "applying the sticky offset is the
//! responsibility of the caller once it knows the scroll position"
//! (`taffy::Position::Sticky`). Upstream never applied one, so a sticky box
//! scrolled away with the rest.
//!
//! The offset is worked out here, after every layout and on every scroll
//! write, and added to the box's `final_layout.location`: paint, hit testing
//! and client rectangles all read that, so they follow without a change of
//! their own. `unrounded_layout` keeps the position in flow.
//!
//! The scrollport is the nearest ancestor that clips its overflow, or the
//! viewport when there is none (the root element scrolls the viewport). The
//! box stays inside its containing block, which for a child of the scroll box
//! itself is everything that box scrolls.

use style::properties::generated::longhands::position::computed_value::T as Position;
use style::values::computed::{CSSPixelLength, LengthPercentage, Overflow};
use style::values::generics::position::GenericInset;
use taffy::Point;

use crate::{BaseDocument, NodeId};

fn inset<P>(value: &GenericInset<P, LengthPercentage>, basis: f32) -> Option<f32> {
    match value {
        GenericInset::LengthPercentage(lp) => Some(lp.resolve(CSSPixelLength::new(basis)).px()),
        _ => None,
    }
}

/// Where the border edge at the start of one axis goes. `at`: where it is in
/// flow; `port`: the scrollport's start and length; `block`: the range the
/// margin box may not leave; `start` and `end`: the insets, `None` for `auto`.
/// With both and no room for both, the start wins, as in CSS.
fn stick(
    at: f32,
    size: f32,
    margin: (f32, f32),
    port: (f32, f32),
    block: (f32, f32),
    start: Option<f32>,
    end: Option<f32>,
) -> f32 {
    let lowest = block.0 + margin.0;
    let highest = block.1 - size - margin.1;
    let mut to = at;
    if let Some(end) = end {
        let limit = port.0 + port.1 - end - size;
        if to > limit {
            to = limit.max(lowest.min(at));
        }
    }
    if let Some(start) = start {
        let limit = port.0 + start;
        if to < limit {
            to = limit.min(highest.max(at));
        }
    }
    to
}

impl BaseDocument {
    /// A node was restyled: remember it if it is sticky. One that no longer
    /// is, or is gone, is dropped by `update_sticky`.
    pub(crate) fn note_sticky(&mut self, node_id: NodeId) {
        let sticky = self.nodes[node_id]
            .primary_styles()
            .is_some_and(|style| style.clone_position() == Position::Sticky);
        if sticky {
            self.sticky.entry(node_id).or_insert(Point::ZERO);
        }
    }

    /// Move every sticky box to where it sticks now. `laid_out`: a layout has
    /// just written every `final_layout` afresh, so no offset is in them;
    /// otherwise (a scroll) the one applied last time is.
    pub(crate) fn update_sticky(&mut self, laid_out: bool) {
        if self.sticky.is_empty() {
            return;
        }
        // Ancestors first: a sticky box inside another moves with it.
        let mut ids: Vec<(usize, NodeId)> = self
            .sticky
            .keys()
            .map(|&id| (self.sticky_depth(id), id))
            .collect();
        ids.sort_unstable();
        let mut moved = false;
        for (_, id) in ids {
            let applied = if laid_out { Point::ZERO } else { self.sticky[&id] };
            let offset = self.sticky_offset(id, applied);
            if offset.is_none() {
                self.sticky.remove(&id);
            }
            let offset = offset.unwrap_or(Point::ZERO);
            if offset != applied {
                if let Some(node) = self.nodes.get_mut(id) {
                    let location = &mut node.final_layout_mut().location;
                    location.x += offset.x - applied.x;
                    location.y += offset.y - applied.y;
                    moved = true;
                }
            }
            if let Some(kept) = self.sticky.get_mut(&id) {
                *kept = offset;
            }
        }
        if moved {
            self.nodes.bump_geometry_generation();
        }
    }

    /// How far below the root a node's box is; `usize::MAX` for one that is
    /// not in the page.
    fn sticky_depth(&self, id: NodeId) -> usize {
        let mut depth = 0;
        let mut at = self.nodes.get(id);
        while let Some(node) = at {
            match node.parent {
                Some(parent) => at = self.nodes.get(parent),
                None => return if node.id == self.root_node().id { depth } else { usize::MAX },
            }
            depth += 1;
        }
        usize::MAX
    }

    /// The offset of one sticky box, whole pixels, given the one its
    /// `final_layout` holds now. `None`: it is gone, or not sticky any more.
    fn sticky_offset(&self, id: NodeId, applied: Point<f32>) -> Option<Point<f32>> {
        if self.sticky_depth(id) == usize::MAX {
            return None;
        }
        let node = self.nodes.get(id)?;
        let style = node.primary_styles()?;
        if style.clone_position() != Position::Sticky {
            return None;
        }
        let layout = *node.final_layout();
        let block_id = node.containing_block()?;

        // Up from the containing block to the scrollport: where the containing
        // block's border box is in the scroll box's own coordinates, or the
        // page's when the viewport is the scrollport.
        let root_id = self.try_root_element().map(|root| root.id);
        let mut origin = Point { x: 0.0, y: 0.0 };
        let mut scroller = None;
        let mut at = block_id;
        loop {
            let ancestor = self.nodes.get(at)?;
            let clips = Some(at) != root_id
                && ancestor.primary_styles().is_some_and(|style| {
                    let style = style.get_box();
                    let clips = |overflow| {
                        matches!(overflow, Overflow::Hidden | Overflow::Scroll | Overflow::Auto)
                    };
                    clips(style.overflow_x) || clips(style.overflow_y)
                });
            if clips {
                scroller = Some(ancestor);
                break;
            }
            let location = ancestor.final_layout().location;
            origin.x += location.x;
            origin.y += location.y;
            match ancestor.containing_block() {
                Some(next) => at = next,
                None => break,
            }
        }

        // The scrollport and the containing block, start and length or end.
        let (port_x, port_y, block_x, block_y) = match scroller {
            Some(scroller) => {
                let s = scroller.final_layout();
                let scroll = scroller.scroll_offset();
                let width = s.size.width - s.border.left - s.border.right - s.scrollbar_size.width;
                let height =
                    s.size.height - s.border.top - s.border.bottom - s.scrollbar_size.height;
                let port_x = (s.border.left + scroll.x as f32, width);
                let port_y = (s.border.top + scroll.y as f32, height);
                if scroller.id == block_id {
                    // A child of the scroll box: free over all it scrolls.
                    let left = s.border.left + s.padding.left;
                    let top = s.border.top + s.padding.top;
                    (
                        port_x,
                        port_y,
                        (left, s.border.left + width + s.scroll_width() - s.padding.right),
                        (top, s.border.top + height + s.scroll_height() - s.padding.bottom),
                    )
                } else {
                    let (block_x, block_y) = self.sticky_block(block_id, origin)?;
                    (port_x, port_y, block_x, block_y)
                }
            }
            None => {
                let scale = self.viewport.scale();
                let scroll = self.viewport_scroll();
                let (width, height) = self.viewport.window_size;
                let (block_x, block_y) = self.sticky_block(block_id, origin)?;
                (
                    (scroll.x as f32, width as f32 / scale),
                    (scroll.y as f32, height as f32 / scale),
                    block_x,
                    block_y,
                )
            }
        };

        let insets = style.get_position();
        let x = origin.x + layout.location.x - applied.x;
        let y = origin.y + layout.location.y - applied.y;
        let to_x = stick(
            x,
            layout.size.width,
            (layout.margin.left, layout.margin.right),
            port_x,
            block_x,
            inset(&insets.left, port_x.1),
            inset(&insets.right, port_x.1),
        );
        let to_y = stick(
            y,
            layout.size.height,
            (layout.margin.top, layout.margin.bottom),
            port_y,
            block_y,
            inset(&insets.top, port_y.1),
            inset(&insets.bottom, port_y.1),
        );
        // Not rounded: stuck to the edge of a box scrolled by a fraction of a
        // pixel (a thumb's drag does that), a rounded offset left up to half
        // a pixel of what scrolls showing above the box.
        Some(Point {
            x: to_x - x,
            y: to_y - y,
        })
    }

    /// The content box of a sticky box's containing block, as start and end
    /// on each axis, given where its border box is.
    #[allow(clippy::type_complexity)]
    fn sticky_block(
        &self,
        block_id: NodeId,
        origin: Point<f32>,
    ) -> Option<((f32, f32), (f32, f32))> {
        let b = self.nodes.get(block_id)?.final_layout();
        Some((
            (
                origin.x + b.border.left + b.padding.left,
                origin.x + b.size.width - b.border.right - b.padding.right,
            ),
            (
                origin.y + b.border.top + b.padding.top,
                origin.y + b.size.height - b.border.bottom - b.padding.bottom,
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::stick;

    #[test]
    fn a_box_sticks_to_the_start_inside_its_block() {
        // In flow at 100, 20 tall, in a block from 0 to 300; the scrollport is 200 long.
        let at = |scroll: f32| stick(100.0, 20.0, (0.0, 0.0), (scroll, 200.0), (0.0, 300.0), Some(0.0), None);
        assert_eq!(at(0.0), 100.0, "not reached yet");
        assert_eq!(at(150.0), 150.0, "stuck to the top");
        assert_eq!(at(290.0), 280.0, "pushed out with the end of its block");
    }

    #[test]
    fn a_box_sticks_to_the_end_and_the_start_wins() {
        let at = |scroll: f32, start| stick(500.0, 20.0, (0.0, 0.0), (scroll, 200.0), (0.0, 600.0), start, Some(10.0));
        assert_eq!(at(0.0, None), 170.0, "held 10 above the bottom");
        assert_eq!(at(400.0, None), 500.0, "in view where it is");
        // A scrollport too short for both insets: the start is kept.
        assert_eq!(stick(500.0, 20.0, (0.0, 0.0), (0.0, 25.0), (0.0, 600.0), Some(10.0), Some(10.0)), 10.0);
        assert_eq!(at(0.0, Some(0.0)), 170.0);
    }
}
