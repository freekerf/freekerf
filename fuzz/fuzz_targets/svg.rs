//! Any bytes as an SVG file: import, then plan the document (fillings included).
#![no_main]

use freekerf_document::LayerMode;
use freekerf_import::svg::{SvgOptions, import};
use freekerf_planner::{PlanOptions, plan};
use libfuzzer_sys::fuzz_target;

/// The largest side planned, in mm (beds of hobby and shop lasers are well under it).
const MAX_SIDE_MM: f64 = 2000.0;

fuzz_target!(|data: &[u8]| {
    let Ok(imp) = import(data, &SvgOptions::default()) else {
        return;
    };
    let mut doc = imp.into_document_with_defaults(1000, 1000, None);
    // Planning time grows with the area to fill (a 10 mm x 100 m rectangle: about
    // a million hatch lines, seconds in release, over the 30 s timeout here). That
    // is a big job, not a hang: plan only documents that fit a large laser bed.
    let b = doc.bounds();
    if b.max_x - b.min_x > MAX_SIDE_MM || b.max_y - b.min_y > MAX_SIDE_MM {
        return;
    }
    // alternate the layer modes so the fillings run too
    for (i, l) in doc.layers.iter_mut().enumerate() {
        l.mode = [LayerMode::Line, LayerMode::FillAndLine, LayerMode::Cut][i % 3];
    }
    let _ = plan(&doc, &PlanOptions::default());
});
