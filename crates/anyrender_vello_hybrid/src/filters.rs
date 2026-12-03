use std::sync::Arc;

use anyrender::filters::{EdgeMode, Filter, FilterEffect};
use vello_common::filter_effects::FilterPrimitive;

/// sepal patch: whether this renderer draws CSS backdrop filters. It does
/// not (`VelloHybridScenePainter::push_layer` ignores them), so a layer whose only
/// filter is a backdrop filter draws exactly like one without. Damage tracking
/// (`damage::is_filter_layer`) and drawing such a layer as a clip
/// (`damage::grouping_only`) rely on it; both have to change when backdrop
/// filters are drawn.
pub(crate) const BACKDROP_FILTERS_DRAWN: bool = false;

/// sepal patch: whether `filter` changes what this renderer draws. Only its
/// first node is drawn (`convert_filter`), and a blur of radius 0 or an
/// offset of (0, 0) leaves the pixels as they are: tw-animate-css's `enter`
/// and `exit` keyframes write `filter: blur(var(--tw-enter-blur, 0))`, which
/// made every element they animate a filter layer, two filter passes a frame,
/// for nothing. A layer whose filter draws nothing is drawn without it, and
/// damage tracking treats it as having none (`damage::is_filter_layer`,
/// `damage::grouping_only`). blitz-paint still pushes the layer, so the element
/// keeps its stacking context. Filters this renderer cannot draw count as
/// drawing nothing, as they do.
pub fn draws_filter(filter: &Filter) -> bool {
    filter.nodes().first().is_some_and(|node| match &node.effect {
        FilterEffect::GaussianBlur(blur) => blur.std_deviation > 0.0,
        FilterEffect::Offset(offset) => offset.x != 0.0 || offset.y != 0.0,
        effect => convert_filter_effect(effect).is_some(),
    })
}

pub(crate) fn convert_filter(filter: Arc<Filter>) -> Option<vello_common::filter_effects::Filter> {
    // sepal patch: was `filter.nodes().is_empty()`.
    if !draws_filter(&filter) {
        return None;
    }

    // Vello Hybrid only supports single-node filters at the moment
    let node = &filter.nodes()[0];
    let primitive = convert_filter_effect(&node.effect)?;
    Some(vello_common::filter_effects::Filter::from_primitive(
        primitive,
    ))
}

pub(crate) fn convert_filter_effect(effect: &FilterEffect) -> Option<FilterPrimitive> {
    Some(match effect {
        FilterEffect::Flood(color) => FilterPrimitive::Flood { color: *color },
        FilterEffect::GaussianBlur(blur) => FilterPrimitive::GaussianBlur {
            std_deviation: blur.std_deviation,
            edge_mode: convert_edge_mode(blur.edge_mode),
        },
        FilterEffect::DropShadow(shadow) => FilterPrimitive::DropShadow {
            dx: shadow.dx,
            dy: shadow.dy,
            std_deviation: shadow.std_deviation,
            color: shadow.color,
            edge_mode: convert_edge_mode(shadow.edge_mode),
        },
        FilterEffect::Offset(offset) => FilterPrimitive::Offset {
            dx: offset.x as f32,
            dy: offset.y as f32,
        },
        FilterEffect::ColorMatrix(_matrix) => return None, //FilterPrimitive::ColorMatrix { matrix: matrix.0 },
        FilterEffect::Blend(_mode) => return None,         //FilterPrimitive::Blend { mode: *mode },
        FilterEffect::ComponentTransfer(_component_transfer_filter) => return None,
        FilterEffect::Composite(_composite_operator) => return None,
        FilterEffect::Morphology(_morphology_filter) => return None,
        FilterEffect::ConvolveMatrix(_convolution_kernel) => return None,
        FilterEffect::Turbulence(_turbulence_filter) => return None,
        FilterEffect::DisplacementMap(_displacement_map_filter) => return None,
        FilterEffect::Image(_external_image_source) => return None,
        FilterEffect::Tile => return None,
        FilterEffect::DiffuseLighting(_diffuse_lighting_filter) => return None,
        FilterEffect::SpecularLighting(_specular_lighting_filter) => return None,
    })
}

fn convert_edge_mode(edge_mode: EdgeMode) -> vello_common::filter_effects::EdgeMode {
    match edge_mode {
        EdgeMode::Duplicate => vello_common::filter_effects::EdgeMode::Duplicate,
        EdgeMode::Wrap => vello_common::filter_effects::EdgeMode::Wrap,
        EdgeMode::Mirror => vello_common::filter_effects::EdgeMode::Mirror,
        EdgeMode::None => vello_common::filter_effects::EdgeMode::None,
    }
}

// sepal patch
#[cfg(test)]
mod tests {
    use super::*;
    use peniko::color::palette::css::BLACK;

    fn one(effect: FilterEffect) -> Filter {
        Filter::linear_list([effect].into_iter())
    }

    #[test]
    fn filters_that_change_nothing_draw_nothing() {
        assert!(!draws_filter(&one(FilterEffect::blur(0.0))));
        assert!(!draws_filter(&one(FilterEffect::Offset(kurbo::Vec2::ZERO))));
        // A colour matrix is not drawn by this renderer at all.
        assert!(!draws_filter(&one(FilterEffect::brightness(1.5))));
        assert!(!draws_filter(&Filter::linear_list([].into_iter())));
        assert!(convert_filter(Arc::new(one(FilterEffect::blur(0.0)))).is_none());
    }

    #[test]
    fn filters_that_change_something_draw() {
        assert!(draws_filter(&one(FilterEffect::blur(0.01))));
        assert!(draws_filter(&one(FilterEffect::Offset(kurbo::Vec2::new(0.0, 1.0)))));
        // A shadow with no offset and no blur still draws a shadow under the shape.
        assert!(draws_filter(&one(FilterEffect::drop_shadow(0.0, 0.0, 0.0, BLACK))));
        assert!(convert_filter(Arc::new(one(FilterEffect::blur(2.0)))).is_some());
    }
}
