# Rendering roadmap

The checkboxes track end-to-end implementation and validation, not just the presence
of a module or dependency. Existing partial foundations are recorded separately so
they are not mistaken for complete browser features.

## Phase 1 — Architecture inspection and documentation

- [x] Inventory the existing crate, modules, dependencies, and runtime data flow.
- [x] Record implemented foundations and the reasons CSS, images, and video are not
  yet connected to a complete rendering pipeline.
- [x] Establish the staged roadmap without replacing working code.

## Existing foundations (partial; not standards-complete)

- Native window, address-bar UI, HTTPS navigation, search input, reload, and async
  navigation worker.
- Custom HTML tokenizer/tree construction and basic DOM helper methods.
- Custom CSS parsing with limited tag/class/id compound, descendant/child selector
  matching, specificity ordering, inline precedence, and inherited text color/size/family.
- Heuristic block/text layout, basic flex/grid placement, display list, CPU text/rect
  painting, responsive width recalculation, bundled font, and `pixels` framebuffer
  presentation.
- Asynchronous HTTP(S) `<img>` loading for PNG/JPEG/GIF/WebP, per-page decoded-image
  caching, alpha compositing, and a narrow SVG `<rect>` raster path.
- `@font-face` HTTP resource loading into the `fontdue` family manager, embedded font
  fallback, existing audio playback path, FFmpeg raw-frame path, and experimental Boa
  integration.

## Phase 2 — HTML DOM and CSS parsing integration

- [ ] Choose and integrate an HTML5-compatible parser while preserving the `DomNode`
  interfaces used by existing rendering code, or document a tested migration boundary.
- [ ] Represent document head, text, attributes, and tree relationships robustly.
- [ ] Replace source scanning/injected styles with stylesheet discovery from parsed DOM.
- [ ] Parse internal, external, and inline CSS through a proper CSS parser.
- [ ] Add focused parser and resource-discovery tests.

## Phase 3 — CSS cascade and computed styles

- [ ] Add selectors, combinators, pseudo-class handling, and specificity/source order.
- [ ] Add inherited and initial values and resolve computed styles per element.
- [ ] Define supported value parsing and explicit behavior for unsupported declarations.
- [x] Validate the implemented specificity, supported selectors, and text inheritance
  behavior with unit tests.

## Phase 4 — Box model, block and inline layout

- [ ] Calculate content/padding/border/margin sizes and block flow.
- [ ] Implement inline formatting, text measurement, line breaking, and wrapping.
- [ ] Use viewport dimensions for width resolution and resize recalculation.
- [ ] Validate geometry and text wrapping with deterministic layout tests.

## Phase 5 — Flexbox and Grid

- [ ] Replace heuristic flex/grid placement with a tested layout implementation.
- [ ] Map computed styles and DOM relationships into layout nodes.
- [ ] Validate common flex/grid sizing and responsive cases.

## Phase 6 — Text and fonts

- [ ] Implement font-weight/style selection and platform font fallback.
- [ ] Add local-font discovery and broader web-font format support.
- [x] Connect CSS family selection, downloaded `@font-face` bytes, fallback, text
  measurement, wrapping, and rasterization.
- [ ] Validate Unicode, baselines, line metrics, and fallback behavior.

## Phase 7 — Images and SVG

- [ ] Add a shared resource path for CSS background images.
- [x] Resolve HTTP(S) `<img>` URLs, decode PNG/JPEG/GIF/WebP, keep a per-page cache, and
  report load/decode failures without crashing.
- [x] Emit positioned/sized image display-list commands from layout.
- [ ] Define SVG support beyond the current rectangle utility and validate rendering.

## Phase 8 — Backgrounds, borders and positioning

- [ ] Implement borders, radius, gradients, shadows, opacity, and visibility in paint.
- [ ] Add relative, absolute, fixed, and sticky positioning and stacking order.
- [ ] Validate painting and hit testing together.

## Phase 9 — Scrolling, clipping and compositing

- [ ] Add page/element overflow, clipping, scroll state, and input handling.
- [ ] Define layer/compositing behavior and resize invalidation.
- [ ] Validate stable scrolling, clipping, and compositing.

## Phase 10 — Audio and video

- [ ] Attach video frame presentation to the laid-out `<video>` element.
- [ ] Add media controls, video playback state/seeking, and volume controls.
- [ ] Keep network/decode work off the UI thread and validate supported formats.
- [ ] Test real audio/video files and record the codecs that actually work.

## Phase 11 — JavaScript and the shared DOM

- [ ] Bind Boa operations to the same DOM used by style/layout/paint.
- [ ] Add event listeners and DOM mutation-triggered style/layout/paint updates.
- [ ] Move network APIs off the UI thread and define asynchronous completion behavior.
- [ ] Test DOM updates and event dispatch without claiming framework compatibility.

## Phase 12 — Additional browser APIs and compatibility

- [ ] Add a centralized typed resource loader, cache policy, MIME handling, and
  appropriate cross-origin checks.
- [ ] Improve navigation controls, loading/stop behavior, error reporting, and zoom.
- [ ] Add focused local rendering fixtures for simple HTML, CSS, nested layouts,
  flex/grid, images/SVG, media, responsive sizing, and DOM mutation.
- [x] Add an HTTP-served manual fixture for plain HTML, internal/external/inline CSS,
  heuristic flex/grid, SVG image loading, font loading, and viewport resizing.
- [ ] Add real audio/video media assets and dedicated playback fixtures before claiming
  media-element playback support.
- [ ] Expand compatibility only as end-to-end features and tests are added.
