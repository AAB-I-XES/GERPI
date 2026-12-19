# Architecture

## Current implementation

This is a native Rust application, not an embedded browser engine. `winit` owns the
window/event loop, and `pixels` presents an RGBA framebuffer through its wgpu-backed
surface. Browser UI and page content are painted by this project into that framebuffer.

```text
winit events
    |
    v
App (src/main.rs) ---- pixels framebuffer / presentation
    |
    v
Browser (src/browser.rs)
    |                         \ async resources
    | navigation worker        \ image/font workers -> poll -> relayout
    v                                                   |
network::fetch                                          v
    |                                                layout_document
    | HTML + linked CSS                                  |
    +--> javascript::execute -> html::parse -> computed Style
                                           |              |
                                           +----------> LayoutBox
                                                          |
                                                     DisplayList
                                                          |
                                             CPU rasterization
                                                          |
                                                     framebuffer

Audio: DOM source scan -> background HTTP fetch -> rodio output
Video: DOM source scan -> external FFmpeg process -> RGBA frame queue
       -> compositor -> fixed framebuffer position
```

### Main components

- `src/main.rs` creates the window and pixel surface, translates window events to
  `Browser`, requests redraws, and polls navigation, image/font loading, and media.
- `src/browser.rs` owns the address bar, document DOM, stylesheet, layout, navigation
  receiver, decoded image cache, and media state. Navigation, image, and font requests
  run on workers; resource completion is polled on the UI thread and triggers relayout.
- `src/network.rs` uses blocking `reqwest` for navigation and linked stylesheets. The
  caller runs in a worker for navigation, follows redirects through reqwest, resolves
  stylesheet URLs against the final document URL, and currently returns document text
  rather than a typed response/resource.
- `src/html.rs` implements a custom tokenizer, a small recovering tree builder, and
  `DomNode`. It is not an HTML5 parser; it skips the `html`, `head`, and `body` tags
  while constructing a synthetic document/body tree.
- `src/css.rs` extracts inline `<style>` content and `@font-face` URLs, parses simple
  declaration blocks, and computes supported style values. Tag/class/id compounds,
  descendant and child selectors, selector specificity, inline precedence, and
  inheritance of color/font size/family are implemented. External stylesheets are
  fetched and injected by `network.rs`; parsing is still a custom subset, not a
  standards-complete CSS parser.
- `src/layout.rs` recursively creates positioned boxes and wraps text into lines.
  `<img>` nodes use resolved CSS/HTML pixel dimensions and decoded image sizes; viewport
  width changes recalculate layout. Flex and grid remain heuristic, not standards-based.
  `src/display_list.rs` records solid rectangles, text, and image commands, and layout
  now emits image commands for loaded `<img>` resources.
- `src/graphics.rs` and `src/text/` rasterize rectangles, text, and images on the CPU.
  `fontdue` renders the bundled SIXTY font as fallback and a `FontManager` selects
  registered families for measurement and paint. `@font-face` HTTP resources load on a
  worker and register when complete; weight/style selection and platform font fallback
  are not implemented.
- `src/image.rs` decodes PNG, JPEG, GIF, and WebP to RGBA; image URLs are fetched away
  from the UI thread, decoded, cached for the current page, and painted with alpha
  blending. SVG rendering is limited to filled `<rect>` elements; general SVG is not
  supported. CSS background images and local-file image URLs are not connected.
- `src/javascript.rs` evaluates inline script bodies with Boa, but uses a synthetic
  document object and rewrites document text after execution. It does not expose or
  mutate the `DomNode` tree that CSS and layout consume. Its current `fetch` binding
  uses the blocking network path.
- `src/media.rs` scans for audio/video source strings. Audio bytes are loaded on a
  worker and played with rodio. `src/video.rs` can invoke an installed `ffmpeg`,
  validate/queue RGBA frames, and composite a frame; browser integration currently
  displays it at a fixed framebuffer coordinate rather than at a laid-out `<video>`.
- `src/events.rs` contains a small tag-keyed listener dispatcher and hit-target type.
  DOM event attributes are not yet connected to this dispatcher or Boa.

Dependencies in `Cargo.toml` are `winit`, `pixels`, `fontdue`, blocking `reqwest`,
`rodio`, Boa, and `image` (PNG/JPEG/GIF/WebP features). The project does not currently
depend on html5ever, cssparser, selectors, Taffy, cosmic-text, or a browser engine.

## Why pages are not yet visually rendered like browsers

- **CSS:** The subset described above does not implement pseudo-classes, sibling or
  attribute selectors, media queries, `!important`, full CSS tokenization, or most CSS
  units/properties. Parsing a declaration does not imply it is laid out or painted.
- **Images:** End-to-end `<img>` support covers HTTP(S) resources in the current page
  pipeline and a narrow SVG rectangle subset. CSS backgrounds, lazy loading, persistent
  caching, local-file URLs, and GPU texture uploads are not implemented.
- **Video:** There is an FFmpeg frame pipeline for direct media URLs, but it is not
  attached to an element's layout box, has no element controls or timing/seek model,
  and needs the FFmpeg executable. It is not a general HTML media implementation.
- **Layout and painting:** The layout is a custom vertical-flow approximation with
  heuristic widths and line wrapping. It does not calculate the CSS box model, inline
  formatting contexts, positioning, clipping/scrolling, stacking, transforms, or
  responsive constraints beyond width recalculation. Flex and grid placement are
  heuristic rather than interoperable implementations. The display list has no GPU
  resource/texture path; `pixels` presents the framebuffer, while page painting is CPU
  rasterization.
- **JavaScript and loading:** Script execution does not operate on the rendered DOM.
  Navigation is asynchronous relative to the UI, but there is no centralized resource
  loader/cache, MIME-aware response handling, background-image fetch path, or
  independent asynchronous loading for all resource types. The local manual fixture is
  `tests/fixtures/rendering.html`; serve the repository root over HTTP to use it because
  `file://` document navigation is not supported.

## Design constraints

- Keep browser-engine behavior in this project; do not embed Chromium, WebKit, Gecko,
  CEF, or a system WebView.
- Preserve the existing native UI, navigation flow, and framebuffer renderer while
  replacing narrow internals incrementally.
- Treat parsing, style computation, layout, display-list generation, and painting as
  explicit stages. Resource decoding should feed the same layout/paint pipeline rather
  than bypassing it.
- Expand support in small testable steps. Do not describe a feature as supported until
  it is connected end-to-end and validated.
