//! Width allocation for the compact address breadcrumb row.

#[derive(Debug)]
pub(crate) struct BreadcrumbLayout {
    pub first: usize,
    pub show_older: bool,
    pub padding: f32,
    pub widths: Vec<f32>,
}

/// `labels` contains the natural text advances, excluding padding. Keep the
/// newest two levels while both can show useful text. Older levels consume
/// space only when they fit fully or through the single overflow button.
pub(crate) fn compact_breadcrumbs(
    width: f32,
    labels: &[f32],
    separator: f32,
    overflow_label: f32,
    padding: f32,
    min_padding: f32,
    min_readable: f32,
) -> BreadcrumbLayout {
    let count = labels.len();
    if count == 0 {
        return BreadcrumbLayout { first: 0, show_older: false, padding, widths: Vec::new() };
    }
    let width = width.max(0.);
    let occupied = |first: usize, show_older: bool, pad: f32| {
        let items = count - first + usize::from(show_older);
        (items - 1) as f32 * separator + 2. * pad * items as f32
            + if show_older { overflow_label } else { 0. }
    };
    let full_width = |first: usize, pad: f32| {
        labels[first..].iter().sum::<f32>() + occupied(first, first > 0, pad)
    };
    let readable_width = |first: usize| {
        labels[first..].iter().map(|w| w.min(min_readable)).sum::<f32>()
    };
    let padding_to_fit = |first: usize| {
        let items = count - first + usize::from(first > 0);
        let non_padding = readable_width(first) + occupied(first, first > 0, 0.);
        let available_padding = (width - non_padding) / (2. * items as f32);
        (available_padding >= min_padding).then_some(padding.min(available_padding))
    };

    let newest_pair = count.saturating_sub(2);
    let (mut first, show_older, pad) = if full_width(0, padding) <= width {
        (0, false, padding)
    } else if let Some(pad) = padding_to_fit(newest_pair) {
        (newest_pair, newest_pair > 0, pad)
    } else if let Some(pad) = padding_to_fit(count - 1) {
        (count - 1, count > 1, pad)
    } else {
        // When even the overflow button and one readable level cannot fit,
        // leave the tiny remainder for the current (still clickable) level.
        (count - 1, false, min_padding.min(width / 4.))
    };

    if show_older {
        // Keep the overflow affordance whenever some earlier path is hidden.
        while first > 1 && full_width(first - 1, pad) <= width {
            first -= 1;
        }
    }
    let available = (width - occupied(first, show_older, pad)).max(0.);
    let natural = labels[first..].iter().sum::<f32>();
    let minimum = readable_width(first);
    let widths = if available >= natural {
        labels[first..].iter().map(|w| w + 2. * pad).collect()
    } else if available < minimum || natural <= minimum {
        // This fits the single-level fallback, and is also safe with rounding
        // at the exact threshold for two readable levels.
        let ratio = if minimum > 0. { available / minimum } else { 0. };
        labels[first..].iter().map(|w| w.min(min_readable) * ratio + 2. * pad).collect()
    } else {
        // Give both text runs a floor, then divide the shrink proportionally.
        let ratio = (available - minimum) / (natural - minimum);
        labels[first..].iter().map(|w| {
            let floor = w.min(min_readable);
            floor + (w - floor) * ratio + 2. * pad
        }).collect()
    };
    BreadcrumbLayout { first, show_older, padding: pad, widths }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &[f32] = &[16., 30., 15., 61., 56.];

    fn plan(width: f32, labels: &[f32]) -> BreadcrumbLayout {
        compact_breadcrumbs(width, labels, 12., 12., 7., 2., 18.)
    }

    #[test]
    fn only_the_older_prefix_collapses_and_returns_on_widening() {
        assert_eq!(plan(400., PATH).first, 0);
        let collapsed = plan(238., PATH);
        assert_eq!(collapsed.first, 2);
        assert!(collapsed.show_older);
        assert_eq!(collapsed.widths, vec![29., 75., 70.]);
        assert_eq!(plan(400., PATH).widths, vec![30., 44., 29., 75., 70.]);
    }

    #[test]
    fn both_recent_levels_shrink_progressively() {
        let medium = plan(150., PATH);
        let narrow = plan(115., PATH);
        let tight = plan(90., PATH);
        for layout in [&medium, &narrow, &tight] {
            assert_eq!(layout.first, 3);
            assert!(layout.show_older);
            assert_eq!(layout.widths.len(), 2);
        }
        for i in 0..2 {
            let text = |layout: &BreadcrumbLayout| layout.widths[i] - 2. * layout.padding;
            assert!(text(&medium) < PATH[i + 3]);
            assert!(text(&narrow) < text(&medium));
            assert!(text(&tight) < text(&narrow));
        }
    }

    #[test]
    fn exact_bounds_and_current_level_survive_even_at_tiny_sizes() {
        for labels in [PATH, &PATH[3..], &PATH[4..]] {
            for w in 0..=350 {
                let width = w as f32;
                let layout = plan(width, labels);
                assert!(layout.first < labels.len());
                assert_eq!(layout.first + layout.widths.len(), labels.len());
                let mut used = layout.widths.iter().sum::<f32>()
                    + 12. * (layout.widths.len() - 1) as f32;
                if layout.show_older {
                    used += 24. + 2. * layout.padding;
                    assert!(layout.first > 0);
                }
                assert!(used <= width + 0.01, "{used} > {width}: {layout:?}");
            }
        }
    }
}
