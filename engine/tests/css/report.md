# CSS diff report: vawe-engine against Chrome

Pages 524, pass 420, fail 33, error 71, no ref 0. SSIM threshold 0.98 (mean of R, G, B, 7x7 windows), the 320x180 corner of a 1920x1080 render at t=0.
Engine binary `target/release/vawe-engine`, repo at bc0be4c. Regenerate: `node scripts/gen-css-pages.mjs && node scripts/css-diff.mjs`.
Side-by-side (Chrome, engine, difference x4) for each failure: `tests/css/diffs/<page>.png` (not committed).

## By property (worst first)

| property | pages | not passing | worst SSIM |
|---|---|---|---|
| background-position | 5 | 5 | 0.0000 |
| background-repeat | 5 | 5 | 0.0000 |
| background-size | 6 | 6 | 0.0000 |
| filter | 7 | 2 | 0.0000 |
| font-feature-settings | 4 | 4 | 0.0000 |
| font-optical-sizing | 2 | 2 | 0.0000 |
| font-stretch | 3 | 3 | 0.0000 |
| list-style | 4 | 4 | 0.0000 |
| mask-image | 4 | 4 | 0.0000 |
| mask-position | 4 | 4 | 0.0000 |
| mask-repeat | 3 | 3 | 0.0000 |
| mask-size | 4 | 4 | 0.0000 |
| stroke-dasharray | 4 | 4 | 0.0000 |
| stroke-dashoffset | 4 | 4 | 0.0000 |
| text-decoration | 3 | 3 | 0.0000 |
| transform-box | 4 | 4 | 0.0000 |
| vertical-align | 6 | 5 | 0.0000 |
| word-spacing | 5 | 5 | 0.0000 |
| margin-left | 5 | 1 | 0.8673 |
| transform | 12 | 5 | 0.8754 |
| font-family | 6 | 1 | 0.8838 |
| font-size | 7 | 1 | 0.8930 |
| height | 6 | 1 | 0.8931 |
| width | 6 | 1 | 0.8985 |
| translate | 5 | 1 | 0.9067 |
| background-image | 5 | 1 | 0.9170 |
| padding-top | 4 | 1 | 0.9183 |
| left | 6 | 1 | 0.9268 |
| opacity | 9 | 2 | 0.9273 |
| column-gap | 4 | 1 | 0.9363 |
| gap | 11 | 2 | 0.9373 |
| position | 4 | 1 | 0.9468 |
| row-gap | 3 | 1 | 0.9603 |
| bottom | 6 | 1 | 0.9627 |
| top | 6 | 1 | 0.9636 |
| border-radius | 7 | 1 | 0.9721 |
| z-index | 5 | 1 | 0.9734 |
| border | 7 | 1 | 0.9751 |
| object-fit | 5 | 5 | 0.9772 |
| content | 4 | 2 | 0.9775 |
| align-content | 9 | 0 | 0.9837 |
| border-top | 3 | 0 | 0.9848 |
| margin-right | 4 | 0 | 0.9869 |
| border-top-width | 4 | 0 | 0.9876 |
| box-shadow | 7 | 0 | 0.9898 |
| border-bottom | 4 | 0 | 0.9900 |
| border-top-left-radius | 4 | 0 | 0.9931 |
| overflow | 5 | 0 | 0.9938 |
| display | 7 | 0 | 0.9944 |
| border-right | 4 | 0 | 0.9945 |
| margin | 10 | 0 | 0.9950 |
| inset | 6 | 0 | 0.9957 |
| padding | 6 | 0 | 0.9964 |
| mix-blend-mode | 5 | 0 | 0.9967 |
| padding-bottom | 4 | 0 | 0.9971 |
| grid-template-columns | 6 | 0 | 0.9977 |
| justify-content | 10 | 0 | 0.9977 |
| isolation | 2 | 0 | 0.9977 |
| border-color | 5 | 0 | 0.9984 |
| margin-bottom | 4 | 0 | 0.9984 |
| font | 5 | 0 | 0.9987 |
| letter-spacing | 7 | 0 | 0.9987 |
| font-weight | 7 | 0 | 0.9992 |
| white-space | 5 | 0 | 0.9993 |
| text-transform | 5 | 0 | 0.9993 |
| text-align | 5 | 0 | 0.9994 |
| background | 6 | 0 | 0.9995 |
| font-style | 4 | 0 | 0.9995 |
| line-height | 7 | 0 | 0.9996 |
| font-variant-numeric | 4 | 0 | 0.9996 |
| color | 6 | 0 | 0.9996 |
| stroke-linecap | 4 | 0 | 0.9996 |
| transform-origin | 6 | 0 | 0.9997 |
| stroke | 6 | 0 | 0.9997 |
| stroke-width | 6 | 0 | 0.9998 |
| clip-path | 7 | 0 | 0.9998 |
| rotate | 4 | 0 | 0.9998 |
| fill | 5 | 0 | 0.9998 |
| stroke-linejoin | 4 | 0 | 0.9998 |
| box-sizing | 2 | 0 | 0.9999 |
| scale | 4 | 0 | 1.0000 |
| align-items | 9 | 0 | 1.0000 |
| align-self | 4 | 0 | 1.0000 |
| background-color | 5 | 0 | 1.0000 |
| flex | 6 | 0 | 1.0000 |
| flex-basis | 4 | 0 | 1.0000 |
| flex-direction | 4 | 0 | 1.0000 |
| flex-grow | 3 | 0 | 1.0000 |
| flex-wrap | 3 | 0 | 1.0000 |
| grid-area | 5 | 0 | 1.0000 |
| justify-items | 4 | 0 | 1.0000 |
| margin-top | 5 | 0 | 1.0000 |
| max-height | 5 | 0 | 1.0000 |
| max-width | 5 | 0 | 1.0000 |
| min-height | 5 | 0 | 1.0000 |
| min-width | 4 | 0 | 1.0000 |
| padding-left | 4 | 0 | 1.0000 |
| place-content | 5 | 0 | 1.0000 |
| place-items | 4 | 0 | 1.0000 |
| pointer-events | 3 | 0 | 1.0000 |
| right | 5 | 0 | 1.0000 |
| visibility | 4 | 0 | 1.0000 |

## Every page (worst first)

| # | property | kind | value | SSIM | status | note | page |
|---|---|---|---|---|---|---|---|
| 1 | background-position | bgimg | `0 0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-position--bgimg-01-0-0 |
| 2 | background-position | bgimg | `center` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-position--bgimg-02-center |
| 3 | background-position | bgimg | `100% 100%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-position--bgimg-03-100-100 |
| 4 | background-position | bgimg | `10px 20px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-position--bgimg-04-10px-20px |
| 5 | background-position | bgimg | `calc(100% - 10px) 50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-position--bgimg-05-calc-100-10px-50 |
| 6 | background-repeat | bgimg | `no-repeat` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-01-no-repeat |
| 7 | background-repeat | bgimg | `repeat-x` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-02-repeat-x |
| 8 | background-repeat | bgimg | `repeat-y` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-03-repeat-y |
| 9 | background-repeat | bgimg | `space` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-04-space |
| 10 | background-repeat | bgimg | `round` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-05-round |
| 11 | background-size | bgimg | `20px 20px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-01-20px-20px |
| 12 | background-size | bgimg | `256px 256px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-02-256px-256px |
| 13 | background-size | bgimg | `50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-03-50 |
| 14 | background-size | bgimg | `cover` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-04-cover |
| 15 | background-size | bgimg | `contain` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-05-contain |
| 16 | background-size | bgimg | `100% 50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-size--bgimg-06-100-50 |
| 17 | filter | box | `brightness(1.4)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | filter--box-05-brightness-1-4 |
| 18 | filter | box | `grayscale(1)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | filter--box-06-grayscale-1 |
| 19 | font-feature-settings | text | `'tnum' 1` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-feature-settings--text-01-tnum-1 |
| 20 | font-feature-settings | text | `'liga' 0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-feature-settings--text-02-liga-0 |
| 21 | font-feature-settings | text | `'smcp' 1` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-feature-settings--text-03-smcp-1 |
| 22 | font-feature-settings | text | `normal` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-feature-settings--text-04-normal |
| 23 | font-optical-sizing | text | `auto` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-optical-sizing--text-01-auto |
| 24 | font-optical-sizing | text | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-optical-sizing--text-02-none |
| 25 | font-stretch | text | `75%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-stretch--text-01-75 |
| 26 | font-stretch | text | `125%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-stretch--text-02-125 |
| 27 | font-stretch | text | `condensed` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-stretch--text-03-condensed |
| 28 | list-style | list | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-01-none |
| 29 | list-style | list | `disc` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-02-disc |
| 30 | list-style | list | `square` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-03-square |
| 31 | list-style | list | `decimal` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-04-decimal |
| 32 | mask-image | maskbox | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-image--maskbox-01-linear-gradient-to-top-000-50-transp |
| 33 | mask-image | maskbox | `linear-gradient(90deg, #000 45%, transparent 55%)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-image--maskbox-02-linear-gradient-90deg-000-45-transpa |
| 34 | mask-image | maskbox | `radial-gradient(circle, #000 40%, transparent 41%)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-image--maskbox-03-radial-gradient-circle-000-40-transp |
| 35 | mask-image | maskbox | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-image--maskbox-04-none |
| 36 | mask-position | maskbox | `0 0%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-position--maskbox-01-0-0 |
| 37 | mask-position | maskbox | `100% 0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-position--maskbox-02-100-0 |
| 38 | mask-position | maskbox | `50% 0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-position--maskbox-03-50-0 |
| 39 | mask-position | maskbox | `20px 0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-position--maskbox-04-20px-0 |
| 40 | mask-repeat | maskbox | `no-repeat` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-repeat--maskbox-01-no-repeat |
| 41 | mask-repeat | maskbox | `repeat` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-repeat--maskbox-02-repeat |
| 42 | mask-repeat | maskbox | `repeat-x` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-repeat--maskbox-03-repeat-x |
| 43 | mask-size | maskbox | `100% 300%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-size--maskbox-01-100-300 |
| 44 | mask-size | maskbox | `250% 100%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-size--maskbox-02-250-100 |
| 45 | mask-size | maskbox | `50% 100%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-size--maskbox-03-50-100 |
| 46 | mask-size | maskbox | `cover` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | mask-size--maskbox-04-cover |
| 47 | stroke-dasharray | svg | `1` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dasharray--svg-01-1 |
| 48 | stroke-dasharray | svg | `0.5 0.25` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dasharray--svg-02-0-5-0-25 |
| 49 | stroke-dasharray | svg | `0.1` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dasharray--svg-03-0-1 |
| 50 | stroke-dasharray | svg | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dasharray--svg-04-none |
| 51 | stroke-dashoffset | svg | `0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dashoffset--svg-01-0 |
| 52 | stroke-dashoffset | svg | `0.25` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dashoffset--svg-02-0-25 |
| 53 | stroke-dashoffset | svg | `1` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dashoffset--svg-03-1 |
| 54 | stroke-dashoffset | svg | `-0.3` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | stroke-dashoffset--svg-04-0-3 |
| 55 | text-decoration | text | `underline` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | text-decoration--text-01-underline |
| 56 | text-decoration | text | `line-through` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | text-decoration--text-02-line-through |
| 57 | text-decoration | text | `underline #d6336c` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | text-decoration--text-03-underline-d6336c |
| 58 | transform-box | svgorigin | `view-box` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-01-view-box |
| 59 | transform-box | svgorigin | `fill-box` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-02-fill-box |
| 60 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:50% 50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-03-transform-box-fill-box-transform-ori |
| 61 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:left` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-04-transform-box-fill-box-transform-ori |
| 62 | vertical-align | inline | `calc(var(--u) * -0.9)` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | vertical-align--inline-01-calc-var-u-0-9 |
| 63 | vertical-align | inline | `-0.17em` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | vertical-align--inline-02-0-17em |
| 64 | vertical-align | inline | `top` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | vertical-align--inline-03-top |
| 65 | vertical-align | inline | `middle` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | vertical-align--inline-05-middle |
| 66 | vertical-align | inline | `10px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | vertical-align--inline-06-10px |
| 67 | word-spacing | text | `0.14em` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | word-spacing--text-01-0-14em |
| 68 | word-spacing | text | `10px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | word-spacing--text-02-10px |
| 69 | word-spacing | text | `-3px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | word-spacing--text-03-3px |
| 70 | word-spacing | text | `normal` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | word-spacing--text-04-normal |
| 71 | word-spacing | text | `(host) word-spacing:12px` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | word-spacing--text-05-host-word-spacing-12px |
| 72 | margin-left | box | `calc(var(--vw) * 0.08)` | 0.8673 | fail |  | margin-left--box-01-calc-var-vw-0-08 |
| 73 | transform | svgorigin | `translate(20px, 10px)` | 0.8754 | fail |  | transform--svgorigin-03-translate-20px-10px |
| 74 | font-family | text | `serif` | 0.8838 | fail |  | font-family--text-04-serif |
| 75 | transform | svgorigin | `scale(0.6)` | 0.8929 | fail |  | transform--svgorigin-02-scale-0-6 |
| 76 | font-size | text | `calc(var(--vh) * 10)` | 0.8930 | fail |  | font-size--text-03-calc-var-vh-10 |
| 77 | height | box | `calc(var(--vh) * 20)` | 0.8931 | fail |  | height--box-02-calc-var-vh-20 |
| 78 | width | box | `calc(var(--vw) * 30)` | 0.8985 | fail |  | width--box-02-calc-var-vw-30 |
| 79 | transform | box | `translateX(calc(100% - 40px))` | 0.9067 | fail |  | transform--box-08-translatex-calc-100-40px |
| 80 | translate | box | `calc(100% - 40px) 0` | 0.9067 | fail |  | translate--box-05-calc-100-40px-0 |
| 81 | background-image | box | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.9170 | fail |  | background-image--box-02-linear-gradient-to-top-000-50-transp |
| 82 | padding-top | box | `calc(var(--vh) * 0.06)` | 0.9183 | fail |  | padding-top--box-01-calc-var-vh-0-06 |
| 83 | left | abs | `calc(var(--vw) * 0.08)` | 0.9268 | fail |  | left--abs-05-calc-var-vw-0-08 |
| 84 | opacity | svg | `0` | 0.9273 | fail |  | opacity--svg-02-0 |
| 85 | transform | svgorigin | `rotate(-90deg)` | 0.9273 | fail |  | transform--svgorigin-01-rotate-90deg |
| 86 | transform | svgorigin | `scaleX(0)` | 0.9273 | fail |  | transform--svgorigin-04-scalex-0 |
| 87 | column-gap | flex | `calc(var(--vh) * 4)` | 0.9363 | fail |  | column-gap--flex-02-calc-var-vh-4 |
| 88 | gap | flex | `calc(var(--vw) * 5)` | 0.9373 | fail |  | gap--flex-03-calc-var-vw-5 |
| 89 | position | abs | `fixed` | 0.9468 | fail |  | position--abs-04-fixed |
| 90 | gap | grid | `calc(var(--vw) * 3)` | 0.9506 | fail |  | gap--grid-03-calc-var-vw-3 |
| 91 | row-gap | flex | `calc(var(--vh) * 4)` | 0.9603 | fail |  | row-gap--flex-02-calc-var-vh-4 |
| 92 | bottom | abs | `calc(var(--vh) * 8)` | 0.9627 | fail |  | bottom--abs-05-calc-var-vh-8 |
| 93 | top | abs | `calc(var(--vh) * 10)` | 0.9636 | fail |  | top--abs-05-calc-var-vh-10 |
| 94 | border-radius | box | `50%` | 0.9721 | fail |  | border-radius--box-01-50 |
| 95 | z-index | stack | `-1` | 0.9734 | fail |  | z-index--stack-01-1 |
| 96 | border | padbox | `6px dashed #2b6cb0` | 0.9751 | fail |  | border--padbox-03-6px-dashed-2b6cb0 |
| 97 | object-fit | img | `contain` | 0.9772 | fail |  | object-fit--img-01-contain |
| 98 | object-fit | img | `cover` | 0.9772 | fail |  | object-fit--img-02-cover |
| 99 | object-fit | img | `fill` | 0.9772 | fail |  | object-fit--img-03-fill |
| 100 | object-fit | img | `none` | 0.9772 | fail |  | object-fit--img-04-none |
| 101 | object-fit | img | `scale-down` | 0.9772 | fail |  | object-fit--img-05-scale-down |
| 102 | content | pseudo | `'Ag'` | 0.9775 | fail |  | content--pseudo-02-ag |
| 103 | content | pseudo | `attr(data-x)` | 0.9798 | fail |  | content--pseudo-04-attr-data-x |
| 104 | opacity | svg | `0.5` | 0.9800 | fail |  | opacity--svg-01-0-5 |
| 105 | content | pseudo | `'\2192'` | 0.9814 | pass |  | content--pseudo-03-2192 |
| 106 | border | padbox | `calc(var(--u) * 0.35) solid #444` | 0.9833 | pass |  | border--padbox-01-calc-var-u-0-35-solid-444 |
| 107 | align-content | flex | `space-around` | 0.9837 | pass |  | align-content--flex-05-space-around |
| 108 | border | padbox | `3px dotted #222` | 0.9838 | pass |  | border--padbox-07-3px-dotted-222 |
| 109 | content | pseudo | `''` | 0.9840 | pass |  | content--pseudo-01-v |
| 110 | border-top | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9848 | pass |  | border-top--padbox-01-calc-var-u-0-12-solid-444 |
| 111 | margin-right | inlinebox | `5%` | 0.9869 | pass |  | margin-right--inlinebox-04-5 |
| 112 | border-top-width | padbox | `calc(var(--u) * 2)` | 0.9876 | pass |  | border-top-width--padbox-04-calc-var-u-2 |
| 113 | box-shadow | box | `0 0 0 calc(var(--u) * 2) #2b6cb0, 0 0 20px #d6336c` | 0.9898 | pass |  | box-shadow--box-05-0-0-0-calc-var-u-2-2b6cb0-0-0-20px-d |
| 114 | border-bottom | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9900 | pass |  | border-bottom--padbox-03-calc-var-u-0-12-solid-444 |
| 115 | border-radius | box | `10px / 30px` | 0.9928 | pass |  | border-radius--box-05-10px-30px |
| 116 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4))` | 0.9928 | pass |  | filter--box-02-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 117 | border-top-left-radius | box | `50%` | 0.9931 | pass |  | border-top-left-radius--box-02-50 |
| 118 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4)) blur(1px)` | 0.9936 | pass |  | filter--box-04-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 119 | overflow | overflow | `overflow:hidden;border-radius:30px` | 0.9938 | pass |  | overflow--overflow-05-overflow-hidden-border-radius-30px |
| 120 | overflow | overflow | `hidden` | 0.9939 | pass |  | overflow--overflow-01-hidden |
| 121 | overflow | overflow | `clip` | 0.9939 | pass |  | overflow--overflow-03-clip |
| 122 | overflow | overflow | `auto` | 0.9939 | pass |  | overflow--overflow-04-auto |
| 123 | display | box | `inline-block` | 0.9944 | pass |  | display--box-02-inline-block |
| 124 | display | box | `inline-grid` | 0.9944 | pass |  | display--box-06-inline-grid |
| 125 | border-right | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9945 | pass |  | border-right--padbox-01-calc-var-u-0-12-solid-444 |
| 126 | margin | box | `calc(var(--u) * 3.2) 0 0 0` | 0.9950 | pass |  | margin--box-03-calc-var-u-3-2-0-0-0 |
| 127 | border-top-left-radius | box | `30px 10px` | 0.9955 | pass |  | border-top-left-radius--box-04-30px-10px |
| 128 | inset | abs | `calc(var(--u) * -0.35)` | 0.9957 | pass |  | inset--abs-04-calc-var-u-0-35 |
| 129 | font-size | text | `12px` | 0.9958 | pass |  | font-size--text-01-12px |
| 130 | align-content | grid | `space-evenly` | 0.9959 | pass |  | align-content--grid-04-space-evenly |
| 131 | border-top-left-radius | box | `40px` | 0.9962 | pass |  | border-top-left-radius--box-01-40px |
| 132 | padding | box | `calc(var(--u) * 3)` | 0.9964 | pass |  | padding--box-03-calc-var-u-3 |
| 133 | mix-blend-mode | blend | `overlay` | 0.9967 | pass |  | mix-blend-mode--blend-01-overlay |
| 134 | font-family | text | `monospace` | 0.9970 | pass |  | font-family--text-03-monospace |
| 135 | font-family | text | `(host) font-family:monospace` | 0.9970 | pass |  | font-family--text-06-host-font-family-monospace |
| 136 | box-shadow | box | `0 10px 20px rgba(0,0,0,0.35)` | 0.9970 | pass |  | box-shadow--box-02-0-10px-20px-rgba-0-0-0-0-35 |
| 137 | padding-bottom | box | `0.08em` | 0.9971 | pass |  | padding-bottom--box-02-0-08em |
| 138 | mix-blend-mode | blend | `difference` | 0.9974 | pass |  | mix-blend-mode--blend-04-difference |
| 139 | box-shadow | box | `var(--shadow)` | 0.9974 | pass |  | box-shadow--box-06-var-shadow |
| 140 | bottom | abs | `13%` | 0.9975 | pass |  | bottom--abs-01-13 |
| 141 | grid-template-columns | grid | `auto auto auto` | 0.9977 | pass |  | grid-template-columns--grid-06-auto-auto-auto |
| 142 | justify-content | flex | `space-evenly` | 0.9977 | pass |  | justify-content--flex-05-space-evenly |
| 143 | justify-content | grid | `space-evenly` | 0.9977 | pass |  | justify-content--grid-04-space-evenly |
| 144 | isolation | isolation | `auto` | 0.9977 | pass |  | isolation--isolation-02-auto |
| 145 | gap | flex | `calc(50% - 30px)` | 0.9979 | pass |  | gap--flex-06-calc-50-30px |
| 146 | mix-blend-mode | blend | `screen` | 0.9979 | pass |  | mix-blend-mode--blend-03-screen |
| 147 | mix-blend-mode | blend | `multiply` | 0.9979 | pass |  | mix-blend-mode--blend-02-multiply |
| 148 | isolation | isolation | `isolate` | 0.9981 | pass |  | isolation--isolation-01-isolate |
| 149 | padding-bottom | box | `calc(var(--u) * 1.2)` | 0.9982 | pass |  | padding-bottom--box-01-calc-var-u-1-2 |
| 150 | margin-left | box | `0.07em` | 0.9983 | pass |  | margin-left--box-02-0-07em |
| 151 | border-color | padbox | `#2b6cb0 #d6336c #2f9e44 #f59f00` | 0.9984 | pass |  | border-color--padbox-05-2b6cb0-d6336c-2f9e44-f59f00 |
| 152 | border-color | padbox | `#2b6cb0 #d6336c` | 0.9984 | pass |  | border-color--padbox-02-2b6cb0-d6336c |
| 153 | gap | flex | `0.22em` | 0.9984 | pass |  | gap--flex-04-0-22em |
| 154 | margin-bottom | box | `calc(var(--u) * 1)` | 0.9984 | pass |  | margin-bottom--box-01-calc-var-u-1 |
| 155 | mix-blend-mode | blend | `normal` | 0.9985 | pass |  | mix-blend-mode--blend-05-normal |
| 156 | justify-content | flex | `space-around` | 0.9985 | pass |  | justify-content--flex-04-space-around |
| 157 | inset | abs | `-6% -10%` | 0.9986 | pass |  | inset--abs-02-6-10 |
| 158 | font | text | `500 24px/34px 'Archivo'` | 0.9987 | pass |  | font--text-03-500-24px-34px-archivo |
| 159 | letter-spacing | text | `(host) letter-spacing:0.08em` | 0.9987 | pass |  | letter-spacing--text-07-host-letter-spacing-0-08em |
| 160 | font-size | text | `2rem` | 0.9987 | pass |  | font-size--text-05-2rem |
| 161 | font-size | text | `(host) font-size:28px` | 0.9988 | pass |  | font-size--text-07-host-font-size-28px |
| 162 | font-size | text | `1.5em` | 0.9989 | pass |  | font-size--text-02-1-5em |
| 163 | font-size | text | `150%` | 0.9989 | pass |  | font-size--text-04-150 |
| 164 | font-size | text | `calc(50% + 1em)` | 0.9989 | pass |  | font-size--text-06-calc-50-1em |
| 165 | grid-template-columns | grid | `calc(var(--u) * 34) 1fr` | 0.9990 | pass |  | grid-template-columns--grid-04-calc-var-u-34-1fr |
| 166 | box-shadow | box | `inset 0 8px 16px rgba(0,0,0,0.3)` | 0.9990 | pass |  | box-shadow--box-04-inset-0-8px-16px-rgba-0-0-0-0-3 |
| 167 | font | text | `400 1.2em 'Archivo'` | 0.9990 | pass |  | font--text-05-400-1-2em-archivo |
| 168 | letter-spacing | text | `calc(var(--u) * -0.5)` | 0.9991 | pass |  | letter-spacing--text-06-calc-var-u-0-5 |
| 169 | letter-spacing | text | `-0.02em` | 0.9991 | pass |  | letter-spacing--text-01-0-02em |
| 170 | left | abs | `38%` | 0.9991 | pass |  | left--abs-01-38 |
| 171 | filter | box | `blur(4px)` | 0.9992 | pass |  | filter--box-01-blur-4px |
| 172 | border-bottom | padbox | `8px solid #2b6cb0` | 0.9992 | pass |  | border-bottom--padbox-02-8px-solid-2b6cb0 |
| 173 | background-image | box | `linear-gradient(0deg, rgba(0,0,0,0.5), transparent), linear-gradient(90deg, #f59f00, #d6336c)` | 0.9992 | pass |  | background-image--box-05-linear-gradient-0deg-rgba-0-0-0-0-5 |
| 174 | font-weight | text | `800` | 0.9992 | pass |  | font-weight--text-04-800 |
| 175 | font-weight | text | `(host) font-weight:800` | 0.9992 | pass |  | font-weight--text-07-host-font-weight-800 |
| 176 | border-top | padbox | `8px solid #2b6cb0` | 0.9993 | pass |  | border-top--padbox-02-8px-solid-2b6cb0 |
| 177 | white-space | text | `nowrap` | 0.9993 | pass |  | white-space--text-01-nowrap |
| 178 | white-space | text | `(host) white-space:nowrap` | 0.9993 | pass |  | white-space--text-05-host-white-space-nowrap |
| 179 | text-transform | text | `lowercase` | 0.9993 | pass |  | text-transform--text-02-lowercase |
| 180 | letter-spacing | text | `-0.06em` | 0.9993 | pass |  | letter-spacing--text-02-0-06em |
| 181 | vertical-align | inline | `baseline` | 0.9994 | pass |  | vertical-align--inline-04-baseline |
| 182 | text-align | text | `right` | 0.9994 | pass |  | text-align--text-02-right |
| 183 | text-align | text | `center` | 0.9994 | pass |  | text-align--text-01-center |
| 184 | text-align | text | `(host) text-align:center` | 0.9994 | pass |  | text-align--text-05-host-text-align-center |
| 185 | border-right | padbox | `8px solid #2b6cb0` | 0.9994 | pass |  | border-right--padbox-03-8px-solid-2b6cb0 |
| 186 | text-align | text | `justify` | 0.9994 | pass |  | text-align--text-04-justify |
| 187 | background | box | `radial-gradient(90% 80% at 50% 45%, #2a2729 0%, #0b0d10 100%)` | 0.9995 | pass |  | background--box-04-radial-gradient-90-80-at-50-45-2a272 |
| 188 | font-weight | text | `100` | 0.9995 | pass |  | font-weight--text-01-100 |
| 189 | font-style | text | `italic` | 0.9995 | pass |  | font-style--text-02-italic |
| 190 | font-style | text | `oblique` | 0.9995 | pass |  | font-style--text-03-oblique |
| 191 | font-style | text | `(host) font-style:italic` | 0.9995 | pass |  | font-style--text-04-host-font-style-italic |
| 192 | text-transform | text | `capitalize` | 0.9995 | pass |  | text-transform--text-03-capitalize |
| 193 | filter | box | `blur(calc(var(--u) * 2))` | 0.9995 | pass |  | filter--box-03-blur-calc-var-u-2 |
| 194 | letter-spacing | text | `3px` | 0.9995 | pass |  | letter-spacing--text-04-3px |
| 195 | background-image | box | `linear-gradient(90deg, #f59f00 0%, #1971c2 100%)` | 0.9995 | pass |  | background-image--box-01-linear-gradient-90deg-f59f00-0-1971c |
| 196 | text-transform | text | `uppercase` | 0.9995 | pass |  | text-transform--text-01-uppercase |
| 197 | text-transform | text | `(host) text-transform:uppercase` | 0.9995 | pass |  | text-transform--text-05-host-text-transform-uppercase |
| 198 | background | box | `linear-gradient(135deg, #f59f00, #1971c2)` | 0.9995 | pass |  | background--box-02-linear-gradient-135deg-f59f00-1971c2 |
| 199 | letter-spacing | text | `0.1em` | 0.9995 | pass |  | letter-spacing--text-03-0-1em |
| 200 | white-space | text | `pre-wrap` | 0.9995 | pass |  | white-space--text-04-pre-wrap |
| 201 | background-image | box | `radial-gradient(circle at 30% 40%, #fff, #2b6cb0)` | 0.9995 | pass |  | background-image--box-03-radial-gradient-circle-at-30-40-fff |
| 202 | left | abs | `-12%` | 0.9995 | pass |  | left--abs-03-12 |
| 203 | line-height | text | `30px` | 0.9996 | pass |  | line-height--text-04-30px |
| 204 | line-height | text | `150%` | 0.9996 | pass |  | line-height--text-05-150 |
| 205 | line-height | text | `(host) line-height:1.8` | 0.9996 | pass |  | line-height--text-07-host-line-height-1-8 |
| 206 | line-height | text | `calc(var(--u) * 14)` | 0.9996 | pass |  | line-height--text-06-calc-var-u-14 |
| 207 | font-family | text | `'Archivo', sans-serif` | 0.9996 | pass |  | font-family--text-01-archivo-sans-serif |
| 208 | font-family | text | `'Missing Font', 'Archivo'` | 0.9996 | pass |  | font-family--text-02-missing-font-archivo |
| 209 | font-family | text | `'Archivo'` | 0.9996 | pass |  | font-family--text-05-archivo |
| 210 | font-style | text | `normal` | 0.9996 | pass |  | font-style--text-01-normal |
| 211 | font-variant-numeric | text | `normal` | 0.9996 | pass |  | font-variant-numeric--text-02-normal |
| 212 | font-variant-numeric | text | `oldstyle-nums` | 0.9996 | pass |  | font-variant-numeric--text-03-oldstyle-nums |
| 213 | font-weight | text | `400` | 0.9996 | pass |  | font-weight--text-02-400 |
| 214 | letter-spacing | text | `normal` | 0.9996 | pass |  | letter-spacing--text-05-normal |
| 215 | text-align | text | `left` | 0.9996 | pass |  | text-align--text-03-left |
| 216 | text-transform | text | `none` | 0.9996 | pass |  | text-transform--text-04-none |
| 217 | white-space | text | `normal` | 0.9996 | pass |  | white-space--text-03-normal |
| 218 | line-height | text | `1.1` | 0.9996 | pass |  | line-height--text-01-1-1 |
| 219 | font-variant-numeric | text | `tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-01-tabular-nums |
| 220 | font-variant-numeric | text | `(host) font-variant-numeric:tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-04-host-font-variant-numeric-tabular-nu |
| 221 | line-height | text | `1` | 0.9996 | pass |  | line-height--text-03-1 |
| 222 | color | text | `hsl(150 60% 30%)` | 0.9996 | pass |  | color--text-05-hsl-150-60-30 |
| 223 | line-height | text | `0.85` | 0.9996 | pass |  | line-height--text-02-0-85 |
| 224 | color | text | `rgba(0, 0, 0, 0.5)` | 0.9996 | pass |  | color--text-04-rgba-0-0-0-0-5 |
| 225 | font-weight | text | `900` | 0.9996 | pass |  | font-weight--text-05-900 |
| 226 | color | text | `rgb(43 108 176)` | 0.9996 | pass |  | color--text-02-rgb-43-108-176 |
| 227 | color | text | `(host) color:#2b6cb0` | 0.9996 | pass |  | color--text-06-host-color-2b6cb0 |
| 228 | border-radius | box | `(host) border-radius:40px inherit` | 0.9996 | pass |  | border-radius--box-07-host-border-radius-40px-inherit |
| 229 | stroke-linecap | svg | `square` | 0.9996 | pass |  | stroke-linecap--svg-03-square |
| 230 | margin-right | inlinebox | `calc(var(--u) * -1)` | 0.9996 | pass |  | margin-right--inlinebox-01-calc-var-u-1 |
| 231 | font | text | `italic 800 18px 'Archivo'` | 0.9997 | pass |  | font--text-04-italic-800-18px-archivo |
| 232 | color | text | `#d6336c` | 0.9997 | pass |  | color--text-01-d6336c |
| 233 | color | text | `var(--c)` | 0.9997 | pass |  | color--text-03-var-c |
| 234 | transform-origin | origin | `50% 50%` | 0.9997 | pass |  | transform-origin--origin-02-50-50 |
| 235 | border-color | padbox | `#2b6cb0` | 0.9997 | pass |  | border-color--padbox-01-2b6cb0 |
| 236 | font | text | `400 calc(var(--u) * 6) 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-02-400-calc-var-u-6-archivo-sans-serif |
| 237 | stroke-linecap | svg | `round` | 0.9997 | pass |  | stroke-linecap--svg-01-round |
| 238 | stroke-linecap | svg | `(host) stroke-linecap:round` | 0.9997 | pass |  | stroke-linecap--svg-04-host-stroke-linecap-round |
| 239 | white-space | text | `pre` | 0.9997 | pass |  | white-space--text-02-pre |
| 240 | background | box | `radial-gradient(120% 90% at 50% 0%, #ffffff 0%, #d6336c 60%)` | 0.9997 | pass |  | background--box-03-radial-gradient-120-90-at-50-0-fffff |
| 241 | font-weight | text | `700` | 0.9997 | pass |  | font-weight--text-03-700 |
| 242 | font-weight | text | `bold` | 0.9997 | pass |  | font-weight--text-06-bold |
| 243 | font | text | `700 20px/1 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-01-700-20px-1-archivo-sans-serif |
| 244 | box-shadow | box | `0 0 0 1px rgba(18,35,43,0.08), 0 3px 3px -1.5px rgba(0,0,0,0.2)` | 0.9997 | pass |  | box-shadow--box-01-0-0-0-1px-rgba-18-35-43-0-08-0-3px-3 |
| 245 | stroke | svg | `(host) stroke:#2f9e44` | 0.9997 | pass |  | stroke--svg-06-host-stroke-2f9e44 |
| 246 | transform-origin | origin | `50% 70%` | 0.9998 | pass |  | transform-origin--origin-05-50-70 |
| 247 | stroke | svg | `#2b6cb0` | 0.9998 | pass |  | stroke--svg-01-2b6cb0 |
| 248 | stroke | svg | `currentColor` | 0.9998 | pass |  | stroke--svg-02-currentcolor |
| 249 | stroke-width | svg | `(host) stroke-width:22px` | 0.9998 | pass |  | stroke-width--svg-06-host-stroke-width-22px |
| 250 | clip-path | box | `circle(30px at 50% 50%)` | 0.9998 | pass |  | clip-path--box-02-circle-30px-at-50-50 |
| 251 | rotate | box | `var(--r, 20deg)` | 0.9998 | pass |  | rotate--box-03-var-r-20deg |
| 252 | fill | svg | `none` | 0.9998 | pass |  | fill--svg-01-none |
| 253 | opacity | svg | `1` | 0.9998 | pass |  | opacity--svg-03-1 |
| 254 | stroke | svg | `var(--c)` | 0.9998 | pass |  | stroke--svg-04-var-c |
| 255 | stroke-linecap | svg | `butt` | 0.9998 | pass |  | stroke-linecap--svg-02-butt |
| 256 | stroke-linejoin | svg | `miter` | 0.9998 | pass |  | stroke-linejoin--svg-02-miter |
| 257 | border-radius | box | `12px` | 0.9998 | pass |  | border-radius--box-02-12px |
| 258 | clip-path | box | `inset(0 round 12px)` | 0.9998 | pass |  | clip-path--box-06-inset-0-round-12px |
| 259 | transform | box | `rotate(15deg)` | 0.9998 | pass |  | transform--box-02-rotate-15deg |
| 260 | fill | svg | `#2b6cb0` | 0.9998 | pass |  | fill--svg-02-2b6cb0 |
| 261 | fill | svg | `currentColor` | 0.9998 | pass |  | fill--svg-04-currentcolor |
| 262 | stroke-width | svg | `3.2` | 0.9998 | pass |  | stroke-width--svg-02-3-2 |
| 263 | fill | svg | `(host) fill:#f59f00` | 0.9998 | pass |  | fill--svg-05-host-fill-f59f00 |
| 264 | stroke-width | svg | `24` | 0.9998 | pass |  | stroke-width--svg-03-24 |
| 265 | rotate | box | `30deg` | 0.9998 | pass |  | rotate--box-02-30deg |
| 266 | stroke-width | svg | `0.5em` | 0.9998 | pass |  | stroke-width--svg-05-0-5em |
| 267 | stroke-linejoin | svg | `bevel` | 0.9998 | pass |  | stroke-linejoin--svg-03-bevel |
| 268 | stroke-linejoin | svg | `(host) stroke-linejoin:bevel` | 0.9998 | pass |  | stroke-linejoin--svg-04-host-stroke-linejoin-bevel |
| 269 | fill | svg | `var(--c)` | 0.9998 | pass |  | fill--svg-03-var-c |
| 270 | stroke-linejoin | svg | `round` | 0.9998 | pass |  | stroke-linejoin--svg-01-round |
| 271 | transform-origin | origin | `left` | 0.9998 | pass |  | transform-origin--origin-03-left |
| 272 | transform-origin | origin | `left center` | 0.9998 | pass |  | transform-origin--origin-04-left-center |
| 273 | stroke-width | svg | `2.2` | 0.9998 | pass |  | stroke-width--svg-01-2-2 |
| 274 | stroke-width | svg | `2px` | 0.9999 | pass |  | stroke-width--svg-04-2px |
| 275 | padding | box | `0 calc(var(--u) * 3.4) 0 calc(var(--u) * 4.4)` | 0.9999 | pass |  | padding--box-04-0-calc-var-u-3-4-0-calc-var-u-4-4 |
| 276 | transform-origin | origin | `50px 50px` | 0.9999 | pass |  | transform-origin--origin-01-50px-50px |
| 277 | transform-origin | origin | `100% 0` | 0.9999 | pass |  | transform-origin--origin-06-100-0 |
| 278 | box-sizing | padbox | `border-box` | 0.9999 | pass |  | box-sizing--padbox-01-border-box |
| 279 | box-sizing | padbox | `content-box` | 0.9999 | pass |  | box-sizing--padbox-02-content-box |
| 280 | rotate | box | `0.1turn` | 0.9999 | pass |  | rotate--box-04-0-1turn |
| 281 | border-radius | box | `30px 0 30px 0` | 0.9999 | pass |  | border-radius--box-04-30px-0-30px-0 |
| 282 | border | padbox | `2px solid #b8c2c4` | 0.9999 | pass |  | border--padbox-02-2px-solid-b8c2c4 |
| 283 | stroke | svg | `#ffffff` | 0.9999 | pass |  | stroke--svg-03-ffffff |
| 284 | border-color | padbox | `rgba(0,0,0,0.3)` | 0.9999 | pass |  | border-color--padbox-04-rgba-0-0-0-0-3 |
| 285 | border-radius | box | `calc(var(--u) * 2.2)` | 0.9999 | pass |  | border-radius--box-03-calc-var-u-2-2 |
| 286 | border-bottom | padbox | `1px solid rgba(20, 25, 27, 0.07)` | 0.9999 | pass |  | border-bottom--padbox-01-1px-solid-rgba-20-25-27-0-07 |
| 287 | clip-path | box | `inset(-0.1em -0.5em 66% -0.5em)` | 0.9999 | pass |  | clip-path--box-03-inset-0-1em-0-5em-66-0-5em |
| 288 | transform | box | `translate(-50%, -50%) rotate(10deg)` | 0.9999 | pass |  | transform--box-06-translate-50-50-rotate-10deg |
| 289 | transform | box | `matrix(1, 0.2, -0.2, 1, 10, 5)` | 0.9999 | pass |  | transform--box-07-matrix-1-0-2-0-2-1-10-5 |
| 290 | opacity | box | `(host) opacity:0.5` | 0.9999 | pass |  | opacity--box-06-host-opacity-0-5 |
| 291 | clip-path | box | `polygon(50% 0, 100% 100%, 0 100%)` | 0.9999 | pass |  | clip-path--box-05-polygon-50-0-100-100-0-100 |
| 292 | border-top-left-radius | box | `calc(var(--u) * 14)` | 1.0000 | pass |  | border-top-left-radius--box-03-calc-var-u-14 |
| 293 | transform | box | `skewX(-12deg)` | 1.0000 | pass |  | transform--box-05-skewx-12deg |
| 294 | overflow | overflow | `visible` | 1.0000 | pass |  | overflow--overflow-02-visible |
| 295 | opacity | box | `0.08` | 1.0000 | pass |  | opacity--box-01-0-08 |
| 296 | border | padbox | `1px solid rgba(20, 25, 27, 0.08)` | 1.0000 | pass |  | border--padbox-04-1px-solid-rgba-20-25-27-0-08 |
| 297 | opacity | box | `0.5` | 1.0000 | pass |  | opacity--box-02-0-5 |
| 298 | transform | box | `scale(1.3)` | 1.0000 | pass |  | transform--box-03-scale-1-3 |
| 299 | scale | box | `0.5 1.5` | 1.0000 | pass |  | scale--box-03-0-5-1-5 |
| 300 | align-content | flex | `space-between` | 1.0000 | pass |  | align-content--flex-01-space-between |
| 301 | align-content | flex | `end` | 1.0000 | pass |  | align-content--flex-02-end |
| 302 | align-content | flex | `center` | 1.0000 | pass |  | align-content--flex-03-center |
| 303 | align-content | flex | `stretch` | 1.0000 | pass |  | align-content--flex-04-stretch |
| 304 | align-content | grid | `center` | 1.0000 | pass |  | align-content--grid-01-center |
| 305 | align-content | grid | `end` | 1.0000 | pass |  | align-content--grid-02-end |
| 306 | align-content | grid | `space-between` | 1.0000 | pass |  | align-content--grid-03-space-between |
| 307 | align-items | flex | `center` | 1.0000 | pass |  | align-items--flex-01-center |
| 308 | align-items | flex | `baseline` | 1.0000 | pass |  | align-items--flex-02-baseline |
| 309 | align-items | flex | `flex-start` | 1.0000 | pass |  | align-items--flex-03-flex-start |
| 310 | align-items | flex | `flex-end` | 1.0000 | pass |  | align-items--flex-04-flex-end |
| 311 | align-items | flex | `stretch` | 1.0000 | pass |  | align-items--flex-05-stretch |
| 312 | align-items | grid | `center` | 1.0000 | pass |  | align-items--grid-01-center |
| 313 | align-items | grid | `start` | 1.0000 | pass |  | align-items--grid-02-start |
| 314 | align-items | grid | `end` | 1.0000 | pass |  | align-items--grid-03-end |
| 315 | align-items | grid | `stretch` | 1.0000 | pass |  | align-items--grid-04-stretch |
| 316 | align-self | flexitem | `center` | 1.0000 | pass |  | align-self--flexitem-01-center |
| 317 | align-self | flexitem | `flex-end` | 1.0000 | pass |  | align-self--flexitem-02-flex-end |
| 318 | align-self | flexitem | `stretch` | 1.0000 | pass |  | align-self--flexitem-03-stretch |
| 319 | align-self | flexitem | `baseline` | 1.0000 | pass |  | align-self--flexitem-04-baseline |
| 320 | background | box | `#0b0d10` | 1.0000 | pass |  | background--box-01-0b0d10 |
| 321 | background | box | `var(--c)` | 1.0000 | pass |  | background--box-05-var-c |
| 322 | background | box | `rgba(214, 51, 108, 0.5)` | 1.0000 | pass |  | background--box-06-rgba-214-51-108-0-5 |
| 323 | background-color | box | `#2b6cb0` | 1.0000 | pass |  | background-color--box-01-2b6cb0 |
| 324 | background-color | box | `rgb(43 108 176 / 50%)` | 1.0000 | pass |  | background-color--box-02-rgb-43-108-176-50 |
| 325 | background-color | box | `var(--c)` | 1.0000 | pass |  | background-color--box-03-var-c |
| 326 | background-color | box | `hsl(150 60% 40%)` | 1.0000 | pass |  | background-color--box-04-hsl-150-60-40 |
| 327 | background-color | box | `transparent` | 1.0000 | pass |  | background-color--box-05-transparent |
| 328 | background-image | box | `$CHECK` | 1.0000 | pass |  | background-image--box-04-check |
| 329 | border | padbox | `none` | 1.0000 | pass |  | border--padbox-05-none |
| 330 | border | padbox | `4px double #d6336c` | 1.0000 | pass |  | border--padbox-06-4px-double-d6336c |
| 331 | border-bottom | padbox | `none` | 1.0000 | pass |  | border-bottom--padbox-04-none |
| 332 | border-color | padbox | `var(--c)` | 1.0000 | pass |  | border-color--padbox-03-var-c |
| 333 | border-radius | box | `0` | 1.0000 | pass |  | border-radius--box-06-0 |
| 334 | border-right | padbox | `1px solid #444` | 1.0000 | pass |  | border-right--padbox-02-1px-solid-444 |
| 335 | border-right | padbox | `none` | 1.0000 | pass |  | border-right--padbox-04-none |
| 336 | border-top | padbox | `none` | 1.0000 | pass |  | border-top--padbox-03-none |
| 337 | border-top-width | padbox | `0` | 1.0000 | pass |  | border-top-width--padbox-01-0 |
| 338 | border-top-width | padbox | `12px` | 1.0000 | pass |  | border-top-width--padbox-02-12px |
| 339 | border-top-width | padbox | `1em` | 1.0000 | pass |  | border-top-width--padbox-03-1em |
| 340 | bottom | abs | `calc(100% - 100px)` | 1.0000 | pass |  | bottom--abs-02-calc-100-100px |
| 341 | bottom | abs | `-40%` | 1.0000 | pass |  | bottom--abs-03-40 |
| 342 | bottom | abs | `calc(50% + 1em)` | 1.0000 | pass |  | bottom--abs-04-calc-50-1em |
| 343 | bottom | abs | `0` | 1.0000 | pass |  | bottom--abs-06-0 |
| 344 | box-shadow | box | `inset 0 0 0 6px #2b6cb0` | 1.0000 | pass |  | box-shadow--box-03-inset-0-0-0-6px-2b6cb0 |
| 345 | box-shadow | box | `none` | 1.0000 | pass |  | box-shadow--box-07-none |
| 346 | clip-path | box | `inset(10% 20% 30% 5%)` | 1.0000 | pass |  | clip-path--box-01-inset-10-20-30-5 |
| 347 | clip-path | box | `circle(0 at 50% 50%)` | 1.0000 | pass |  | clip-path--box-04-circle-0-at-50-50 |
| 348 | clip-path | box | `inset(100% 0 0 0)` | 1.0000 | pass |  | clip-path--box-07-inset-100-0-0-0 |
| 349 | column-gap | flex | `10px` | 1.0000 | pass |  | column-gap--flex-01-10px |
| 350 | column-gap | flex | `1em` | 1.0000 | pass |  | column-gap--flex-03-1em |
| 351 | column-gap | flex | `5%` | 1.0000 | pass |  | column-gap--flex-04-5 |
| 352 | display | box | `block` | 1.0000 | pass |  | display--box-01-block |
| 353 | display | box | `flex` | 1.0000 | pass |  | display--box-03-flex |
| 354 | display | box | `grid` | 1.0000 | pass |  | display--box-04-grid |
| 355 | display | box | `none` | 1.0000 | pass |  | display--box-05-none |
| 356 | display | box | `inline` | 1.0000 | pass |  | display--box-07-inline |
| 357 | filter | box | `none` | 1.0000 | pass |  | filter--box-07-none |
| 358 | flex | flexitem | `none` | 1.0000 | pass |  | flex--flexitem-01-none |
| 359 | flex | flexitem | `1` | 1.0000 | pass |  | flex--flexitem-02-1 |
| 360 | flex | flexitem | `0 0 80px` | 1.0000 | pass |  | flex--flexitem-03-0-0-80px |
| 361 | flex | flexitem | `2 1 auto` | 1.0000 | pass |  | flex--flexitem-04-2-1-auto |
| 362 | flex | flexitem | `1 1 0` | 1.0000 | pass |  | flex--flexitem-05-1-1-0 |
| 363 | flex | flexitem | `1 0 calc(50% - 20px)` | 1.0000 | pass |  | flex--flexitem-06-1-0-calc-50-20px |
| 364 | flex-basis | flexitem | `100px` | 1.0000 | pass |  | flex-basis--flexitem-01-100px |
| 365 | flex-basis | flexitem | `50%` | 1.0000 | pass |  | flex-basis--flexitem-02-50 |
| 366 | flex-basis | flexitem | `calc(100% - 140px)` | 1.0000 | pass |  | flex-basis--flexitem-03-calc-100-140px |
| 367 | flex-basis | flexitem | `auto` | 1.0000 | pass |  | flex-basis--flexitem-04-auto |
| 368 | flex-direction | flex | `column` | 1.0000 | pass |  | flex-direction--flex-01-column |
| 369 | flex-direction | flex | `row-reverse` | 1.0000 | pass |  | flex-direction--flex-02-row-reverse |
| 370 | flex-direction | flex | `column-reverse` | 1.0000 | pass |  | flex-direction--flex-03-column-reverse |
| 371 | flex-direction | flex | `row` | 1.0000 | pass |  | flex-direction--flex-04-row |
| 372 | flex-grow | flexitem | `1` | 1.0000 | pass |  | flex-grow--flexitem-01-1 |
| 373 | flex-grow | flexitem | `3` | 1.0000 | pass |  | flex-grow--flexitem-02-3 |
| 374 | flex-grow | flexitem | `0` | 1.0000 | pass |  | flex-grow--flexitem-03-0 |
| 375 | flex-wrap | flex | `wrap` | 1.0000 | pass |  | flex-wrap--flex-01-wrap |
| 376 | flex-wrap | flex | `nowrap` | 1.0000 | pass |  | flex-wrap--flex-02-nowrap |
| 377 | flex-wrap | flex | `wrap-reverse` | 1.0000 | pass |  | flex-wrap--flex-03-wrap-reverse |
| 378 | gap | flex | `0` | 1.0000 | pass |  | gap--flex-01-0 |
| 379 | gap | flex | `10px` | 1.0000 | pass |  | gap--flex-02-10px |
| 380 | gap | flex | `5px 20px` | 1.0000 | pass |  | gap--flex-05-5px-20px |
| 381 | gap | grid | `0` | 1.0000 | pass |  | gap--grid-01-0 |
| 382 | gap | grid | `10px` | 1.0000 | pass |  | gap--grid-02-10px |
| 383 | gap | grid | `0.5em` | 1.0000 | pass |  | gap--grid-04-0-5em |
| 384 | gap | grid | `4px 16px` | 1.0000 | pass |  | gap--grid-05-4px-16px |
| 385 | grid-area | griditem | `1 / 1` | 1.0000 | pass |  | grid-area--griditem-01-1-1 |
| 386 | grid-area | griditem | `2 / 2` | 1.0000 | pass |  | grid-area--griditem-02-2-2 |
| 387 | grid-area | griditem | `1 / 2 / 2 / 3` | 1.0000 | pass |  | grid-area--griditem-03-1-2-2-3 |
| 388 | grid-area | griditem | `1 / 1 / 3 / 2` | 1.0000 | pass |  | grid-area--griditem-04-1-1-3-2 |
| 389 | grid-area | griditem | `2 / 1 / span 1 / span 2` | 1.0000 | pass |  | grid-area--griditem-05-2-1-span-1-span-2 |
| 390 | grid-template-columns | grid | `60px 1fr` | 1.0000 | pass |  | grid-template-columns--grid-01-60px-1fr |
| 391 | grid-template-columns | grid | `1fr 2fr` | 1.0000 | pass |  | grid-template-columns--grid-02-1fr-2fr |
| 392 | grid-template-columns | grid | `repeat(2, 1fr)` | 1.0000 | pass |  | grid-template-columns--grid-03-repeat-2-1fr |
| 393 | grid-template-columns | grid | `50% 50%` | 1.0000 | pass |  | grid-template-columns--grid-05-50-50 |
| 394 | height | box | `100%` | 1.0000 | pass |  | height--box-01-100 |
| 395 | height | box | `calc(100% - 40px)` | 1.0000 | pass |  | height--box-03-calc-100-40px |
| 396 | height | box | `calc(50% + 1em)` | 1.0000 | pass |  | height--box-04-calc-50-1em |
| 397 | height | box | `6em` | 1.0000 | pass |  | height--box-05-6em |
| 398 | height | box | `30px` | 1.0000 | pass |  | height--box-06-30px |
| 399 | inset | abs | `0` | 1.0000 | pass |  | inset--abs-01-0 |
| 400 | inset | abs | `10px 20px` | 1.0000 | pass |  | inset--abs-03-10px-20px |
| 401 | inset | abs | `5% 10% 15% 20%` | 1.0000 | pass |  | inset--abs-05-5-10-15-20 |
| 402 | inset | abs | `calc(50% - 30px) auto auto calc(50% - 40px)` | 1.0000 | pass |  | inset--abs-06-calc-50-30px-auto-auto-calc-50-40px |
| 403 | justify-content | flex | `space-between` | 1.0000 | pass |  | justify-content--flex-01-space-between |
| 404 | justify-content | flex | `center` | 1.0000 | pass |  | justify-content--flex-02-center |
| 405 | justify-content | flex | `flex-end` | 1.0000 | pass |  | justify-content--flex-03-flex-end |
| 406 | justify-content | flex | `flex-start` | 1.0000 | pass |  | justify-content--flex-06-flex-start |
| 407 | justify-content | grid | `center` | 1.0000 | pass |  | justify-content--grid-01-center |
| 408 | justify-content | grid | `end` | 1.0000 | pass |  | justify-content--grid-02-end |
| 409 | justify-content | grid | `space-between` | 1.0000 | pass |  | justify-content--grid-03-space-between |
| 410 | justify-items | grid | `center` | 1.0000 | pass |  | justify-items--grid-01-center |
| 411 | justify-items | grid | `start` | 1.0000 | pass |  | justify-items--grid-02-start |
| 412 | justify-items | grid | `end` | 1.0000 | pass |  | justify-items--grid-03-end |
| 413 | justify-items | grid | `stretch` | 1.0000 | pass |  | justify-items--grid-04-stretch |
| 414 | left | abs | `calc(100% - 40px)` | 1.0000 | pass |  | left--abs-02-calc-100-40px |
| 415 | left | abs | `calc(50% + 1em)` | 1.0000 | pass |  | left--abs-04-calc-50-1em |
| 416 | left | abs | `0` | 1.0000 | pass |  | left--abs-06-0 |
| 417 | margin | box | `0` | 1.0000 | pass |  | margin--box-01-0 |
| 418 | margin | box | `10px 20px` | 1.0000 | pass |  | margin--box-02-10px-20px |
| 419 | margin | box | `-10px 0 0 30px` | 1.0000 | pass |  | margin--box-04-10px-0-0-30px |
| 420 | margin | box | `1em` | 1.0000 | pass |  | margin--box-05-1em |
| 421 | margin | box | `5% 0 0 10%` | 1.0000 | pass |  | margin--box-06-5-0-0-10 |
| 422 | margin | box | `0 auto` | 1.0000 | pass |  | margin--box-07-0-auto |
| 423 | margin | flexitem | `0 auto` | 1.0000 | pass |  | margin--flexitem-01-0-auto |
| 424 | margin | flexitem | `auto 0 0 auto` | 1.0000 | pass |  | margin--flexitem-02-auto-0-0-auto |
| 425 | margin | flexitem | `10px 0 0 20px` | 1.0000 | pass |  | margin--flexitem-03-10px-0-0-20px |
| 426 | margin-bottom | box | `0.4em` | 1.0000 | pass |  | margin-bottom--box-02-0-4em |
| 427 | margin-bottom | box | `20px` | 1.0000 | pass |  | margin-bottom--box-03-20px |
| 428 | margin-bottom | box | `-10px` | 1.0000 | pass |  | margin-bottom--box-04-10px |
| 429 | margin-left | box | `30px` | 1.0000 | pass |  | margin-left--box-03-30px |
| 430 | margin-left | box | `10%` | 1.0000 | pass |  | margin-left--box-04-10 |
| 431 | margin-left | box | `-12px` | 1.0000 | pass |  | margin-left--box-05-12px |
| 432 | margin-right | inlinebox | `20px` | 1.0000 | pass |  | margin-right--inlinebox-02-20px |
| 433 | margin-right | inlinebox | `1em` | 1.0000 | pass |  | margin-right--inlinebox-03-1em |
| 434 | margin-top | box | `0` | 1.0000 | pass |  | margin-top--box-01-0 |
| 435 | margin-top | box | `calc(var(--u) * 5)` | 1.0000 | pass |  | margin-top--box-02-calc-var-u-5 |
| 436 | margin-top | box | `1em` | 1.0000 | pass |  | margin-top--box-03-1em |
| 437 | margin-top | box | `10%` | 1.0000 | pass |  | margin-top--box-04-10 |
| 438 | margin-top | box | `-8px` | 1.0000 | pass |  | margin-top--box-05-8px |
| 439 | max-height | box | `40px` | 1.0000 | pass |  | max-height--box-01-40px |
| 440 | max-height | box | `20%` | 1.0000 | pass |  | max-height--box-02-20 |
| 441 | max-height | box | `calc(100% - 100px)` | 1.0000 | pass |  | max-height--box-03-calc-100-100px |
| 442 | max-height | box | `3em` | 1.0000 | pass |  | max-height--box-04-3em |
| 443 | max-height | box | `none` | 1.0000 | pass |  | max-height--box-05-none |
| 444 | max-width | box | `80px` | 1.0000 | pass |  | max-width--box-01-80px |
| 445 | max-width | box | `50%` | 1.0000 | pass |  | max-width--box-02-50 |
| 446 | max-width | box | `calc(100% - 180px)` | 1.0000 | pass |  | max-width--box-03-calc-100-180px |
| 447 | max-width | box | `4em` | 1.0000 | pass |  | max-width--box-04-4em |
| 448 | max-width | box | `none` | 1.0000 | pass |  | max-width--box-05-none |
| 449 | min-height | boxsmall | `40px` | 1.0000 | pass |  | min-height--boxsmall-01-40px |
| 450 | min-height | boxsmall | `1.5em` | 1.0000 | pass |  | min-height--boxsmall-02-1-5em |
| 451 | min-height | boxsmall | `1.2em` | 1.0000 | pass |  | min-height--boxsmall-03-1-2em |
| 452 | min-height | boxsmall | `calc(var(--u) * 6.2)` | 1.0000 | pass |  | min-height--boxsmall-04-calc-var-u-6-2 |
| 453 | min-height | boxsmall | `50%` | 1.0000 | pass |  | min-height--boxsmall-05-50 |
| 454 | min-width | boxsmall | `120px` | 1.0000 | pass |  | min-width--boxsmall-01-120px |
| 455 | min-width | boxsmall | `10em` | 1.0000 | pass |  | min-width--boxsmall-02-10em |
| 456 | min-width | boxsmall | `calc(100% + 40px)` | 1.0000 | pass |  | min-width--boxsmall-03-calc-100-40px |
| 457 | min-width | boxsmall | `50%` | 1.0000 | pass |  | min-width--boxsmall-04-50 |
| 458 | opacity | box | `0.8` | 1.0000 | pass |  | opacity--box-03-0-8 |
| 459 | opacity | box | `0` | 1.0000 | pass |  | opacity--box-04-0 |
| 460 | opacity | box | `1` | 1.0000 | pass |  | opacity--box-05-1 |
| 461 | padding | box | `0` | 1.0000 | pass |  | padding--box-01-0 |
| 462 | padding | box | `10px 20px` | 1.0000 | pass |  | padding--box-02-10px-20px |
| 463 | padding | box | `1em` | 1.0000 | pass |  | padding--box-05-1em |
| 464 | padding | box | `5%` | 1.0000 | pass |  | padding--box-06-5 |
| 465 | padding-bottom | box | `20px` | 1.0000 | pass |  | padding-bottom--box-03-20px |
| 466 | padding-bottom | box | `10%` | 1.0000 | pass |  | padding-bottom--box-04-10 |
| 467 | padding-left | box | `20px` | 1.0000 | pass |  | padding-left--box-01-20px |
| 468 | padding-left | box | `2em` | 1.0000 | pass |  | padding-left--box-02-2em |
| 469 | padding-left | box | `10%` | 1.0000 | pass |  | padding-left--box-03-10 |
| 470 | padding-left | box | `calc(100% / 4)` | 1.0000 | pass |  | padding-left--box-04-calc-100-4 |
| 471 | padding-top | box | `20px` | 1.0000 | pass |  | padding-top--box-02-20px |
| 472 | padding-top | box | `1em` | 1.0000 | pass |  | padding-top--box-03-1em |
| 473 | padding-top | box | `10%` | 1.0000 | pass |  | padding-top--box-04-10 |
| 474 | place-content | grid | `center` | 1.0000 | pass |  | place-content--grid-01-center |
| 475 | place-content | grid | `end` | 1.0000 | pass |  | place-content--grid-02-end |
| 476 | place-content | grid | `space-between` | 1.0000 | pass |  | place-content--grid-03-space-between |
| 477 | place-content | grid | `start center` | 1.0000 | pass |  | place-content--grid-04-start-center |
| 478 | place-content | grid | `space-around` | 1.0000 | pass |  | place-content--grid-05-space-around |
| 479 | place-items | grid | `center` | 1.0000 | pass |  | place-items--grid-01-center |
| 480 | place-items | grid | `end start` | 1.0000 | pass |  | place-items--grid-02-end-start |
| 481 | place-items | grid | `start` | 1.0000 | pass |  | place-items--grid-03-start |
| 482 | place-items | grid | `stretch center` | 1.0000 | pass |  | place-items--grid-04-stretch-center |
| 483 | pointer-events | box | `none` | 1.0000 | pass |  | pointer-events--box-01-none |
| 484 | pointer-events | box | `auto` | 1.0000 | pass |  | pointer-events--box-02-auto |
| 485 | pointer-events | box | `(host) pointer-events:none` | 1.0000 | pass |  | pointer-events--box-03-host-pointer-events-none |
| 486 | position | abs | `absolute` | 1.0000 | pass |  | position--abs-01-absolute |
| 487 | position | abs | `relative` | 1.0000 | pass |  | position--abs-02-relative |
| 488 | position | abs | `static` | 1.0000 | pass |  | position--abs-03-static |
| 489 | right | abs | `15%` | 1.0000 | pass |  | right--abs-01-15 |
| 490 | right | abs | `calc(100% - 140px)` | 1.0000 | pass |  | right--abs-02-calc-100-140px |
| 491 | right | abs | `-10%` | 1.0000 | pass |  | right--abs-03-10 |
| 492 | right | abs | `calc(50% + 1em)` | 1.0000 | pass |  | right--abs-04-calc-50-1em |
| 493 | right | abs | `0` | 1.0000 | pass |  | right--abs-05-0 |
| 494 | rotate | box | `-90deg` | 1.0000 | pass |  | rotate--box-01-90deg |
| 495 | row-gap | flex | `10px` | 1.0000 | pass |  | row-gap--flex-01-10px |
| 496 | row-gap | flex | `1em` | 1.0000 | pass |  | row-gap--flex-03-1em |
| 497 | scale | box | `0 1` | 1.0000 | pass |  | scale--box-01-0-1 |
| 498 | scale | box | `1.4` | 1.0000 | pass |  | scale--box-02-1-4 |
| 499 | scale | box | `1` | 1.0000 | pass |  | scale--box-04-1 |
| 500 | stroke | svg | `none` | 1.0000 | pass |  | stroke--svg-05-none |
| 501 | top | abs | `20%` | 1.0000 | pass |  | top--abs-01-20 |
| 502 | top | abs | `calc(100% - 40px)` | 1.0000 | pass |  | top--abs-02-calc-100-40px |
| 503 | top | abs | `-30%` | 1.0000 | pass |  | top--abs-03-30 |
| 504 | top | abs | `calc(50% + 1em)` | 1.0000 | pass |  | top--abs-04-calc-50-1em |
| 505 | top | abs | `0` | 1.0000 | pass |  | top--abs-06-0 |
| 506 | transform | box | `translate(20px, 10px)` | 1.0000 | pass |  | transform--box-01-translate-20px-10px |
| 507 | transform | box | `scaleX(0)` | 1.0000 | pass |  | transform--box-04-scalex-0 |
| 508 | translate | box | `-50% 0` | 1.0000 | pass |  | translate--box-01-50-0 |
| 509 | translate | box | `-50% -50%` | 1.0000 | pass |  | translate--box-02-50-50 |
| 510 | translate | box | `20px` | 1.0000 | pass |  | translate--box-03-20px |
| 511 | translate | box | `20px 10px` | 1.0000 | pass |  | translate--box-04-20px-10px |
| 512 | visibility | box | `hidden` | 1.0000 | pass |  | visibility--box-01-hidden |
| 513 | visibility | box | `visible` | 1.0000 | pass |  | visibility--box-02-visible |
| 514 | visibility | box | `collapse` | 1.0000 | pass |  | visibility--box-03-collapse |
| 515 | visibility | box | `(host) visibility:hidden` | 1.0000 | pass |  | visibility--box-04-host-visibility-hidden |
| 516 | width | box | `100%` | 1.0000 | pass |  | width--box-01-100 |
| 517 | width | box | `calc(100% - 40px)` | 1.0000 | pass |  | width--box-03-calc-100-40px |
| 518 | width | box | `calc(50% + 1em)` | 1.0000 | pass |  | width--box-04-calc-50-1em |
| 519 | width | box | `12em` | 1.0000 | pass |  | width--box-05-12em |
| 520 | width | box | `auto` | 1.0000 | pass |  | width--box-06-auto |
| 521 | z-index | stack | `0` | 1.0000 | pass |  | z-index--stack-02-0 |
| 522 | z-index | stack | `2` | 1.0000 | pass |  | z-index--stack-03-2 |
| 523 | z-index | stack | `4` | 1.0000 | pass |  | z-index--stack-04-4 |
| 524 | z-index | stack | `auto` | 1.0000 | pass |  | z-index--stack-05-auto |
