# M5 First-Product Feature Contract

This document records the bounded HTML/CSS/animation/callback additions implemented in `wallpaper-compiler` and `wallpaper-scene` for M5.

## Supported Additions

1. **Percentage Sizing (`css::Length::Percent`)**:
   - `left`, `top`, `width`, and `height` accept finite `%` values (`-1000%..=1000%` for offsets, `0%..=1000%` for dimensions) alongside `px`, resolved against the parent box (or viewport at the root).
2. **Flexbox Subset (`css::{FlexDirection, JustifyContent, AlignItems}`)**:
   - `display: flex`, `flex-direction: row | column`, `justify-content: flex-start | center | flex-end | space-between`, `align-items: flex-start | center | flex-end | stretch`, and `gap: <px>` lay out direct children deterministically during compilation.
3. **Limited Borders, Rounding, and Gradients (`compile::BoxDecoration`, `css::LinearGradient`)**:
   - `border-width: <0..=64px>`, `border-color: <color>`, `border-radius: <0..=256px>`, and `background-image: linear-gradient(<deg>deg, <color1>, <color2>)` are validated and stored in `BoxDecoration` per node/group; visible borders emit an outer border rectangle and inset inner fill rectangle without altering `Scene` v1/v2 wire compatibility.
4. **Selectors (`css::Selector`)**:
   - Supports `#id` (specificity `100`), `tag.class` (`11`), `.class` (`10`), allowlisted element tags `div | span | p | img` (`1`), and comma-separated selector lists within `MAX_RULES`.
5. **Keyframes (`css::parse_keyframes`, `animation::Spec::from_keyframes`)**:
   - Parses `@keyframes <name> { from|0% { ... } ... to|100% { ... } }` blocks for `opacity` and `transform` (`translate` / `scale`) with strictly increasing stop percentages and compiles them into `ValidatedAnimation`.
6. **Restricted Events and Frame Callbacks (`wallpaper_scene::timer::{RestrictedEvent, FrameCallbackScheduler}`)**:
   - Provides host-owned `ViewportResize`, `VisibilityChange`, and `FrameTick` events with monotonic timestamp validation, pause/resume support, and `1..=60` FPS cadence enforcement.
