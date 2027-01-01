# ve_style::typed: the style contract

One cascade output, typed. lightningcss parses every declaration into a typed longhand; the cascade applies the longhands onto
a `ComputedStyle` with one typed field per registry row. A consumer cannot name a shorthand, cannot read a string, and cannot
get a lossy length. A declaration that does not map is recorded as `Unsupported`, never dropped.

`ve_style::typed` is the only style API: the old string API is gone. Every item below is `ve_style::typed::...`. Frozen: add
rows or getters freely, do not rename or retype existing ones without telling the others.

## Entry points

```rust
let engine = typed::StyleEngine::new(collect_style_sources(&doc, base_dir));   // sources: ve_style::StyleSources
engine.set_viewport(w, h);
let map: typed::StyleMap = engine.resolve(&doc);                                // StyleMap::{get, get_mut, grow_to, with_len}
engine.resolve_subtree(&doc, &mut map, node);                                   // after a style or attribute change
engine.font_faces();                                                            // @font-face rules
engine.keyframes();                                                             // @keyframes rules (name, offsets, declaration text)
engine.unsupported() -> &[Unsupported]                                          // stylesheet-level findings (see Unsupported)
map.unsupported() -> Vec<Unsupported>                                           // element-level findings, each once
```

## ComputedStyle getters (one per registry row; `Longhand::field()` is the getter name)

Layout: `display() Display`, `position() Position`, `box_sizing()`, `overflow_x()/overflow_y() Overflow`,
`top()/right()/bottom()/left() LengthPercentageAuto`, `width()/height()/min_*()/max_*() Size`,
`margin_*() LengthPercentageAuto`, `padding_*() LengthPercentage`, `border_{top,right,bottom,left}_width() f32`
(zero when the side's style is none or hidden), `row_gap()/column_gap() LengthPercentage`, `flex_direction()`, `flex_wrap()`,
`flex_grow()/flex_shrink() f32`, `flex_basis() Size`, `order() i32`, `align_items()/align_self()/align_content()/
justify_items()/justify_self()/justify_content() Align`, `aspect_ratio() Option<f32>`, `grid_template_columns()/rows()`,
`grid_auto_columns()/rows()`, `grid_row_start()/end()`, `grid_column_start()/end()` (`&str`, lightningcss's canonical grid
syntax for taffy's parser), `grid_auto_flow()`.

Text: `font_family() &[String]`, `font_size() f32`, `font_weight() f32`, `font_style()`, `letter_spacing() f32`,
`line_height() LineHeight {Normal, Number(f32), Px(f32)}`, `white_space()`, `text_align()`, `text_transform()`,
`word_break()`, `overflow_wrap()`, `font_variant_numeric() NumericFeatures`, `font_variation_settings() &Vec<FontVariation>` (tag and value, a repeated tag keeps its last value).

Paint: `color() Rgba`, `opacity() f32`, `transform() &[TransformOp]`, `translate() Option<(Lp, Lp)>`, `rotate() f32` (rad),
`scale() (f32, f32)`, `transform_origin() Origin`, `filter() &[FilterOp]`, `box_shadow() &[Shadow]`,
`clip_path() &Option<ClipPath>` (`Css` or `Path`, the data of `path()`), `mix_blend_mode()`, `isolation()`, `z_index() Option<i32>`, `visibility()`,
`background_color() ColorValue`, `background_image() &[css::Image<'static>]`, `border_*_style()`, `border_*_color()
ColorValue`, `border_{top_left,top_right,bottom_right,bottom_left}_radius() CornerRadius`, `fill()/stroke() &Paint`,
`stroke_width() f32`, `stroke_linecap()`, `stroke_linejoin()`, `object_fit()`, `object_position() Offset2`,
`background_size() &[BackgroundSize]`, `background_position_x()/background_position_y() &[LengthPercentage]` (resolve against the
free space: area minus tile), `background_repeat() &[BackgroundRepeat]` (`space` is Unsupported). Layers cycle: layer `i` reads
entry `i % len`.

Anim (CSS animations): `animation_name() &[String]`, `animation_duration()/animation_delay() &[f32]` (ms),
`animation_timing_function() &[css::EasingFunction]`, `animation_iteration_count() &[f32]` (infinity allowed),
`animation_direction()`, `animation_fill_mode()`, `animation_play_state()`.

Helpers: `resolve_color(ColorValue) -> Rgba` (currentcolor), `length_ctx() -> LengthCtx`, `custom(name)`, `unsupported()`.

Text for scripts: `computed_text(name)` is what `getComputedStyle` prints in Chrome (px lengths, `rgb()`, a 2D `transform` as a matrix,
minimal shorthands, custom properties); `longhand_text(Longhand)` is the same except a transform keeps its function list (the value
an animation starts from); `computed_names()` lists the names. Nothing in the engine parses these strings back except the animation layer.
Initial values are the registry's, so every getter is total: an unset property reads as its initial value.

## Lengths

`LengthPercentage { px, percent }` (percent points: 50 is 50%). `calc(50% - 4px)` is `{ px: -4, percent: 50 }`, em, rem, vw, vh,
vmin, vmax, ch, ex, absolute units, `calc()`, `min()`, `max()`, `clamp()` (px only) are resolved at cascade time. The one place
a basis is applied: `lp.resolve(basis_px)`. `Size {Auto, None, Lp, MinContent, MaxContent, FitContent}`,
`LengthPercentageAuto {Auto, Lp}`. There is no API that returns percent-or-px.

For a lightningcss length inside a structured value (`background_image`, `clip_path`):
`typed::resolve_lp(&css_lp, style.length_ctx()) -> Result<LengthPercentage, String>` and `typed::resolve_length`. Also
`typed::resolve_css_color(&css_color, current)`, `typed::resolve_position(&css_position, ctx) -> Offset2` and
`typed::polygon_points(&polygon, ctx) -> Vec<Offset2>`.

## Unsupported

```rust
pub struct Unsupported { element: String, property: String, value: String, reason: String }
```
Recorded for: a property not in the registry, a value lightningcss rejects, a value the registry cannot hold (3D transform,
`filter: url()` of a file, `vertical-align: middle`, a unit we do not know, a percentage where only px is possible), and every
stylesheet parse warning (`element: "<stylesheet>"`). `engine.unsupported()` covers the sheets (rules without `var()`);
`ComputedStyle::unsupported()` and `StyleMap::unsupported()` cover elements, `style=""` and `var()` values. `check` and `render`
must fail on any entry (reuse the reliability agent's fail-render mechanism). Never default a value that failed to map.

## Examples

Layout (`ve-layout/src/map.rs`): the Taffy conversion is one exhaustive module.

```rust
#![deny(clippy::wildcard_enum_match_arm)]
fn lp(v: LengthPercentage) -> taffy::LengthPercentage {
    // taffy percent is a fraction; calc keeps both parts, so build a calc node or resolve at the container (pick one place)
}
fn dim(s: Size) -> taffy::Dimension { match s { Size::Auto | Size::None => auto(), Size::Lp(l) => ..., Size::MinContent | Size::MaxContent | Size::FitContent => ... } }
style.overflow = Point { x: overflow(cs.overflow_x()), y: overflow(cs.overflow_y()) };
style.border = Rect { left: length(cs.border_left_width()), top: length(cs.border_top_width()), .. };
```

Paint (`ve-paint/src/build.rs`): no `text_of`, no `css::value_text`, no re-parse.

```rust
fn clips_overflow(s: &ComputedStyle) -> bool { s.overflow_x() != Overflow::Visible || s.overflow_y() != Overflow::Visible }
let radii = [s.border_top_left_radius(), s.border_top_right_radius(), s.border_bottom_right_radius(), s.border_bottom_left_radius()]
    .map(|r| (r.x.resolve(rect.w), r.y.resolve(rect.h)));
let [t, r, b, l] = [s.border_top_width(), s.border_right_width(), s.border_bottom_width(), s.border_left_width()];
let color = s.resolve_color(s.border_top_color());
for op in s.transform() { match op { TransformOp::Translate { x, y } => (x.resolve(rect.w), y.resolve(rect.h)), .. } }
```

Anim (`ve-anim`): interpolate typed values and put them back with the engine.

```rust
// sample at t: a typed lightningcss property per animated longhand
let prop: ve_style::typed::css::Property<'static> = parse(property_id, keyframe_text)?;   // keep the cache of ve-style
engine.apply_property(&mut style, &interpolated_prop)?;     // expands a shorthand, resolves units at style.length_ctx()
engine.override_property(&mut style, "opacity", "0.5")?;    // text form, same typed path
// interpolate per type: LengthPercentage (px and percent separately), f32, Rgba (premultiplied), TransformOp lists
// (same length and kinds: per component; else matrix), Vec<Shadow>, Vec<FilterOp>, Origin, discrete: step at 50%.
```
`Longhand::ALL`, `Longhand::{name, field, consumer, inherited}` list the animatable set; use them in `vawe-engine check`
(supported list) instead of a second table. `ve_style::typed::INERT` lists names accepted with no effect.

## Guards

- `clippy.toml` per consumer crate bans `unwrap_or_default` on `Option` and `Result`. Fix a hit by returning `Unsupported`, not by
  allowing the lint.
- `#![deny(clippy::wildcard_enum_match_arm)]` on every module that converts a style enum to a Taffy, Parley or Vello type, so a
  new variant breaks the build there. `typed/convert.rs` has the same deny; its single allow is the fallback over
  lightningcss's property enum.
- `tests/consumers.rs`: every registry longhand has a reader (`.getter()`) in the crate its row names (`Longhand::consumer()`).
  A consumer can read nothing but registry getters, because no other style API exists.
- Consumer tests build styles through the real cascade from CSS text (`StyleEngine::new(sources).resolve(&doc)`), never by
  setting fields.
