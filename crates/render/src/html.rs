use crate::svg::{Svg, escape};
use rokivisual_core::{Backend, Result, Scene};

/// An offline document. User labels are serialized exclusively as escaped text.
pub struct Html;
impl Backend for Html {
    type Output = String;
    fn render(&self, scene: &Scene) -> Result<String> {
        let title = if scene.title.is_empty() {
            "Rokivisual".to_owned()
        } else {
            escape(&scene.title)
        };
        let svg = Svg.render(scene)?;
        let style = include_str!("viewer.css");
        let script = include_str!("viewer.js");
        Ok(format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" href="data:,"><title>{title}</title><style>{style}</style></head>
<body><main><nav aria-label="Figure controls">
<button id="out" aria-label="Zoom out">−</button><button id="in" aria-label="Zoom in">+</button>
<button id="reset">Reset</button><button id="measure" aria-pressed="false" title="Drag to measure or use Shift + arrows">Measure</button><button id="save">Save SVG</button>
<output aria-live="polite"></output></nav>
<div class="figure" tabindex="0" aria-label="Figure. Use plus and minus to zoom, arrows to pan, Shift and arrows to measure, 0 to reset.">{svg}</div>
<div role="tooltip" hidden></div></main><script>{script}</script></body></html>"#
        ))
    }
}
