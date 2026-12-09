# CSS diff report: vawe-engine against Chrome

Pages 524, pass 318, fail 206, error 0, no ref 0. SSIM threshold 0.98 (mean of R, G, B, 7x7 windows), the 320x180 corner of a 1920x1080 render at t=0.
Engine binary `../vawe-engine-integrate/target/release/vawe-engine`, repo at 98bcdb3. Regenerate: `node scripts/gen-css-pages.mjs && node scripts/css-diff.mjs`.
Side-by-side (Chrome, engine, difference x4) for each failure: `tests/css/diffs/<page>.png` (not committed).

## By property (worst first)

| property | pages | not passing | worst SSIM |
|---|---|---|---|
| background-size | 6 | 6 | 0.6683 |
| background-repeat | 5 | 4 | 0.7233 |
| font | 5 | 5 | 0.8220 |
| font-size | 7 | 7 | 0.8332 |
| grid-area | 5 | 4 | 0.8482 |
| font-weight | 7 | 7 | 0.8495 |
| overflow | 5 | 5 | 0.8535 |
| word-spacing | 5 | 5 | 0.8672 |
| margin-left | 5 | 1 | 0.8673 |
| mask-repeat | 3 | 3 | 0.8683 |
| mask-image | 4 | 3 | 0.8726 |
| transform | 12 | 5 | 0.8754 |
| mask-position | 4 | 4 | 0.8767 |
| text-decoration | 3 | 3 | 0.8840 |
| text-transform | 5 | 5 | 0.8853 |
| transform-box | 4 | 4 | 0.8862 |
| font-family | 6 | 6 | 0.8867 |
| mask-size | 4 | 3 | 0.8888 |
| letter-spacing | 7 | 7 | 0.8898 |
| height | 6 | 3 | 0.8931 |
| font-style | 4 | 4 | 0.8976 |
| width | 6 | 2 | 0.8985 |
| white-space | 5 | 5 | 0.9033 |
| text-align | 5 | 5 | 0.9040 |
| translate | 5 | 1 | 0.9067 |
| line-height | 7 | 7 | 0.9124 |
| font-feature-settings | 4 | 4 | 0.9129 |
| font-optical-sizing | 2 | 2 | 0.9129 |
| font-stretch | 3 | 3 | 0.9129 |
| font-variant-numeric | 4 | 4 | 0.9129 |
| color | 6 | 6 | 0.9146 |
| padding-top | 4 | 1 | 0.9184 |
| left | 6 | 2 | 0.9268 |
| opacity | 9 | 1 | 0.9273 |
| border | 7 | 4 | 0.9321 |
| inset | 6 | 1 | 0.9361 |
| column-gap | 4 | 1 | 0.9363 |
| border-color | 5 | 4 | 0.9368 |
| gap | 11 | 3 | 0.9373 |
| max-height | 5 | 1 | 0.9374 |
| flex-basis | 4 | 1 | 0.9386 |
| border-bottom | 4 | 4 | 0.9415 |
| vertical-align | 6 | 5 | 0.9422 |
| border-top | 3 | 3 | 0.9433 |
| border-right | 4 | 4 | 0.9462 |
| bottom | 6 | 3 | 0.9465 |
| border-top-width | 4 | 4 | 0.9467 |
| position | 4 | 1 | 0.9468 |
| top | 6 | 3 | 0.9475 |
| background-image | 5 | 1 | 0.9517 |
| box-sizing | 2 | 2 | 0.9519 |
| right | 5 | 1 | 0.9521 |
| stroke-dasharray | 4 | 2 | 0.9557 |
| border-radius | 7 | 2 | 0.9575 |
| list-style | 4 | 4 | 0.9599 |
| row-gap | 3 | 1 | 0.9602 |
| stroke-dashoffset | 4 | 4 | 0.9606 |
| filter | 7 | 2 | 0.9690 |
| z-index | 5 | 1 | 0.9734 |
| object-fit | 5 | 5 | 0.9772 |
| content | 4 | 2 | 0.9779 |
| background-position | 5 | 0 | 0.9800 |
| max-width | 5 | 0 | 0.9822 |
| align-content | 9 | 0 | 0.9837 |
| margin-right | 4 | 0 | 0.9869 |
| box-shadow | 7 | 0 | 0.9897 |
| border-top-left-radius | 4 | 0 | 0.9900 |
| min-width | 4 | 0 | 0.9942 |
| display | 7 | 0 | 0.9944 |
| margin | 10 | 0 | 0.9952 |
| padding | 6 | 0 | 0.9962 |
| mix-blend-mode | 5 | 0 | 0.9963 |
| padding-bottom | 4 | 0 | 0.9970 |
| isolation | 2 | 0 | 0.9974 |
| grid-template-columns | 6 | 0 | 0.9975 |
| justify-content | 10 | 0 | 0.9977 |
| margin-bottom | 4 | 0 | 0.9983 |
| background | 6 | 0 | 0.9994 |
| transform-origin | 6 | 0 | 0.9998 |
| stroke-linecap | 4 | 0 | 0.9998 |
| clip-path | 7 | 0 | 0.9998 |
| rotate | 4 | 0 | 0.9999 |
| stroke-width | 6 | 0 | 0.9999 |
| stroke | 6 | 0 | 0.9999 |
| fill | 5 | 0 | 0.9999 |
| stroke-linejoin | 4 | 0 | 0.9999 |
| background-color | 5 | 0 | 1.0000 |
| scale | 4 | 0 | 1.0000 |
| align-items | 9 | 0 | 1.0000 |
| align-self | 4 | 0 | 1.0000 |
| flex | 6 | 0 | 1.0000 |
| flex-direction | 4 | 0 | 1.0000 |
| flex-grow | 3 | 0 | 1.0000 |
| flex-wrap | 3 | 0 | 1.0000 |
| justify-items | 4 | 0 | 1.0000 |
| margin-top | 5 | 0 | 1.0000 |
| min-height | 5 | 0 | 1.0000 |
| padding-left | 4 | 0 | 1.0000 |
| place-content | 5 | 0 | 1.0000 |
| place-items | 4 | 0 | 1.0000 |
| pointer-events | 3 | 0 | 1.0000 |
| visibility | 4 | 0 | 1.0000 |

## Every page (worst first)

| # | property | kind | value | SSIM | status | note | page |
|---|---|---|---|---|---|---|---|
| 1 | background-size | bgimg | `20px 20px` | 0.6683 | fail |  | background-size--bgimg-01-20px-20px |
| 2 | background-repeat | bgimg | `round` | 0.7233 | fail |  | background-repeat--bgimg-05-round |
| 3 | background-repeat | bgimg | `space` | 0.7650 | fail |  | background-repeat--bgimg-04-space |
| 4 | font | text | `400 1.2em 'Archivo'` | 0.8220 | fail |  | font--text-05-400-1-2em-archivo |
| 5 | font-size | text | `2rem` | 0.8332 | fail |  | font-size--text-05-2rem |
| 6 | background-size | bgimg | `100% 50%` | 0.8453 | fail |  | background-size--bgimg-06-100-50 |
| 7 | font | text | `500 24px/34px 'Archivo'` | 0.8462 | fail |  | font--text-03-500-24px-34px-archivo |
| 8 | grid-area | griditem | `1 / 1 / 3 / 2` | 0.8482 | fail |  | grid-area--griditem-04-1-1-3-2 |
| 9 | font-weight | text | `800` | 0.8495 | fail |  | font-weight--text-04-800 |
| 10 | font-weight | text | `(host) font-weight:800` | 0.8495 | fail |  | font-weight--text-07-host-font-weight-800 |
| 11 | font-weight | text | `900` | 0.8498 | fail |  | font-weight--text-05-900 |
| 12 | overflow | overflow | `overflow:hidden;border-radius:30px` | 0.8535 | fail |  | overflow--overflow-05-overflow-hidden-border-radius-30px |
| 13 | overflow | overflow | `hidden` | 0.8608 | fail |  | overflow--overflow-01-hidden |
| 14 | overflow | overflow | `clip` | 0.8608 | fail |  | overflow--overflow-03-clip |
| 15 | overflow | overflow | `auto` | 0.8608 | fail |  | overflow--overflow-04-auto |
| 16 | background-size | bgimg | `50%` | 0.8628 | fail |  | background-size--bgimg-03-50 |
| 17 | background-size | bgimg | `contain` | 0.8628 | fail |  | background-size--bgimg-05-contain |
| 18 | background-size | bgimg | `256px 256px` | 0.8658 | fail |  | background-size--bgimg-02-256px-256px |
| 19 | word-spacing | text | `10px` | 0.8672 | fail |  | word-spacing--text-02-10px |
| 20 | margin-left | box | `calc(var(--vw) * 0.08)` | 0.8673 | fail |  | margin-left--box-01-calc-var-vw-0-08 |
| 21 | mask-repeat | maskbox | `repeat` | 0.8683 | fail |  | mask-repeat--maskbox-02-repeat |
| 22 | mask-repeat | maskbox | `repeat-x` | 0.8683 | fail |  | mask-repeat--maskbox-03-repeat-x |
| 23 | mask-image | maskbox | `radial-gradient(circle, #000 40%, transparent 41%)` | 0.8726 | fail |  | mask-image--maskbox-03-radial-gradient-circle-000-40-transp |
| 24 | word-spacing | text | `(host) word-spacing:12px` | 0.8727 | fail |  | word-spacing--text-05-host-word-spacing-12px |
| 25 | mask-repeat | maskbox | `no-repeat` | 0.8729 | fail |  | mask-repeat--maskbox-01-no-repeat |
| 26 | transform | svgorigin | `translate(20px, 10px)` | 0.8754 | fail |  | transform--svgorigin-03-translate-20px-10px |
| 27 | font-size | text | `1.5em` | 0.8758 | fail |  | font-size--text-02-1-5em |
| 28 | font-size | text | `150%` | 0.8758 | fail |  | font-size--text-04-150 |
| 29 | font-size | text | `calc(50% + 1em)` | 0.8758 | fail |  | font-size--text-06-calc-50-1em |
| 30 | grid-area | griditem | `2 / 2` | 0.8758 | fail |  | grid-area--griditem-02-2-2 |
| 31 | mask-position | maskbox | `20px 0` | 0.8767 | fail |  | mask-position--maskbox-04-20px-0 |
| 32 | mask-position | maskbox | `50% 0` | 0.8767 | fail |  | mask-position--maskbox-03-50-0 |
| 33 | mask-position | maskbox | `100% 0` | 0.8767 | fail |  | mask-position--maskbox-02-100-0 |
| 34 | font | text | `italic 800 18px 'Archivo'` | 0.8793 | fail |  | font--text-04-italic-800-18px-archivo |
| 35 | word-spacing | text | `0.14em` | 0.8799 | fail |  | word-spacing--text-01-0-14em |
| 36 | word-spacing | text | `-3px` | 0.8810 | fail |  | word-spacing--text-03-3px |
| 37 | text-decoration | text | `underline` | 0.8840 | fail |  | text-decoration--text-01-underline |
| 38 | text-transform | text | `uppercase` | 0.8853 | fail |  | text-transform--text-01-uppercase |
| 39 | text-transform | text | `(host) text-transform:uppercase` | 0.8853 | fail |  | text-transform--text-05-host-text-transform-uppercase |
| 40 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:left` | 0.8862 | fail |  | transform-box--svgorigin-04-transform-box-fill-box-transform-ori |
| 41 | transform-box | svgorigin | `fill-box` | 0.8866 | fail |  | transform-box--svgorigin-02-fill-box |
| 42 | font-family | text | `'Missing Font', 'Archivo'` | 0.8867 | fail |  | font-family--text-02-missing-font-archivo |
| 43 | font-family | text | `'Archivo'` | 0.8867 | fail |  | font-family--text-05-archivo |
| 44 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:50% 50%` | 0.8876 | fail |  | transform-box--svgorigin-03-transform-box-fill-box-transform-ori |
| 45 | mask-position | maskbox | `0 0%` | 0.8888 | fail |  | mask-position--maskbox-01-0-0 |
| 46 | mask-size | maskbox | `50% 100%` | 0.8888 | fail |  | mask-size--maskbox-03-50-100 |
| 47 | font-weight | text | `100` | 0.8890 | fail |  | font-weight--text-01-100 |
| 48 | letter-spacing | text | `calc(var(--u) * -0.5)` | 0.8898 | fail |  | letter-spacing--text-06-calc-var-u-0-5 |
| 49 | background-size | bgimg | `cover` | 0.8904 | fail |  | background-size--bgimg-04-cover |
| 50 | font-size | text | `(host) font-size:28px` | 0.8928 | fail |  | font-size--text-07-host-font-size-28px |
| 51 | transform | svgorigin | `scale(0.6)` | 0.8929 | fail |  | transform--svgorigin-02-scale-0-6 |
| 52 | font-size | text | `calc(var(--vh) * 10)` | 0.8930 | fail |  | font-size--text-03-calc-var-vh-10 |
| 53 | transform-box | svgorigin | `view-box` | 0.8930 | fail |  | transform-box--svgorigin-01-view-box |
| 54 | height | box | `calc(var(--vh) * 20)` | 0.8931 | fail |  | height--box-02-calc-var-vh-20 |
| 55 | text-decoration | text | `underline #d6336c` | 0.8951 | fail |  | text-decoration--text-03-underline-d6336c |
| 56 | font-style | text | `italic` | 0.8976 | fail |  | font-style--text-02-italic |
| 57 | font-style | text | `oblique` | 0.8976 | fail |  | font-style--text-03-oblique |
| 58 | font-style | text | `(host) font-style:italic` | 0.8976 | fail |  | font-style--text-04-host-font-style-italic |
| 59 | width | box | `calc(var(--vw) * 30)` | 0.8985 | fail |  | width--box-02-calc-var-vw-30 |
| 60 | white-space | text | `pre-wrap` | 0.9033 | fail |  | white-space--text-04-pre-wrap |
| 61 | text-align | text | `right` | 0.9040 | fail |  | text-align--text-02-right |
| 62 | text-transform | text | `capitalize` | 0.9042 | fail |  | text-transform--text-03-capitalize |
| 63 | letter-spacing | text | `3px` | 0.9043 | fail |  | letter-spacing--text-04-3px |
| 64 | text-decoration | text | `line-through` | 0.9056 | fail |  | text-decoration--text-02-line-through |
| 65 | transform | box | `translateX(calc(100% - 40px))` | 0.9067 | fail |  | transform--box-08-translatex-calc-100-40px |
| 66 | translate | box | `calc(100% - 40px) 0` | 0.9067 | fail |  | translate--box-05-calc-100-40px-0 |
| 67 | letter-spacing | text | `-0.06em` | 0.9077 | fail |  | letter-spacing--text-02-0-06em |
| 68 | text-align | text | `center` | 0.9084 | fail |  | text-align--text-01-center |
| 69 | text-align | text | `(host) text-align:center` | 0.9084 | fail |  | text-align--text-05-host-text-align-center |
| 70 | mask-image | maskbox | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.9112 | fail |  | mask-image--maskbox-01-linear-gradient-to-top-000-50-transp |
| 71 | background-repeat | bgimg | `repeat-x` | 0.9114 | fail |  | background-repeat--bgimg-02-repeat-x |
| 72 | letter-spacing | text | `0.1em` | 0.9114 | fail |  | letter-spacing--text-03-0-1em |
| 73 | grid-area | griditem | `2 / 1 / span 1 / span 2` | 0.9119 | fail |  | grid-area--griditem-05-2-1-span-1-span-2 |
| 74 | line-height | text | `30px` | 0.9124 | fail |  | line-height--text-04-30px |
| 75 | line-height | text | `150%` | 0.9124 | fail |  | line-height--text-05-150 |
| 76 | line-height | text | `(host) line-height:1.8` | 0.9124 | fail |  | line-height--text-07-host-line-height-1-8 |
| 77 | font-family | text | `'Archivo', sans-serif` | 0.9129 | fail |  | font-family--text-01-archivo-sans-serif |
| 78 | font-feature-settings | text | `'tnum' 1` | 0.9129 | fail |  | font-feature-settings--text-01-tnum-1 |
| 79 | font-feature-settings | text | `'liga' 0` | 0.9129 | fail |  | font-feature-settings--text-02-liga-0 |
| 80 | font-feature-settings | text | `'smcp' 1` | 0.9129 | fail |  | font-feature-settings--text-03-smcp-1 |
| 81 | font-feature-settings | text | `normal` | 0.9129 | fail |  | font-feature-settings--text-04-normal |
| 82 | font-optical-sizing | text | `auto` | 0.9129 | fail |  | font-optical-sizing--text-01-auto |
| 83 | font-optical-sizing | text | `none` | 0.9129 | fail |  | font-optical-sizing--text-02-none |
| 84 | font-stretch | text | `75%` | 0.9129 | fail |  | font-stretch--text-01-75 |
| 85 | font-stretch | text | `125%` | 0.9129 | fail |  | font-stretch--text-02-125 |
| 86 | font-stretch | text | `condensed` | 0.9129 | fail |  | font-stretch--text-03-condensed |
| 87 | font-style | text | `normal` | 0.9129 | fail |  | font-style--text-01-normal |
| 88 | font-variant-numeric | text | `tabular-nums` | 0.9129 | fail |  | font-variant-numeric--text-01-tabular-nums |
| 89 | font-variant-numeric | text | `normal` | 0.9129 | fail |  | font-variant-numeric--text-02-normal |
| 90 | font-variant-numeric | text | `oldstyle-nums` | 0.9129 | fail |  | font-variant-numeric--text-03-oldstyle-nums |
| 91 | font-variant-numeric | text | `(host) font-variant-numeric:tabular-nums` | 0.9129 | fail |  | font-variant-numeric--text-04-host-font-variant-numeric-tabular-nu |
| 92 | font-weight | text | `400` | 0.9129 | fail |  | font-weight--text-02-400 |
| 93 | letter-spacing | text | `normal` | 0.9129 | fail |  | letter-spacing--text-05-normal |
| 94 | text-align | text | `left` | 0.9129 | fail |  | text-align--text-03-left |
| 95 | text-transform | text | `none` | 0.9129 | fail |  | text-transform--text-04-none |
| 96 | white-space | text | `normal` | 0.9129 | fail |  | white-space--text-03-normal |
| 97 | word-spacing | text | `normal` | 0.9129 | fail |  | word-spacing--text-04-normal |
| 98 | letter-spacing | text | `(host) letter-spacing:0.08em` | 0.9130 | fail |  | letter-spacing--text-07-host-letter-spacing-0-08em |
| 99 | line-height | text | `1.1` | 0.9132 | fail |  | line-height--text-01-1-1 |
| 100 | text-transform | text | `lowercase` | 0.9143 | fail |  | text-transform--text-02-lowercase |
| 101 | color | text | `hsl(150 60% 30%)` | 0.9146 | fail |  | color--text-05-hsl-150-60-30 |
| 102 | line-height | text | `1` | 0.9147 | fail |  | line-height--text-03-1 |
| 103 | white-space | text | `pre` | 0.9153 | fail |  | white-space--text-02-pre |
| 104 | font-weight | text | `700` | 0.9159 | fail |  | font-weight--text-03-700 |
| 105 | font-weight | text | `bold` | 0.9159 | fail |  | font-weight--text-06-bold |
| 106 | mask-image | maskbox | `linear-gradient(90deg, #000 45%, transparent 55%)` | 0.9162 | fail |  | mask-image--maskbox-02-linear-gradient-90deg-000-45-transpa |
| 107 | mask-size | maskbox | `100% 300%` | 0.9162 | fail |  | mask-size--maskbox-01-100-300 |
| 108 | mask-size | maskbox | `cover` | 0.9162 | fail |  | mask-size--maskbox-04-cover |
| 109 | letter-spacing | text | `-0.02em` | 0.9163 | fail |  | letter-spacing--text-01-0-02em |
| 110 | color | text | `rgba(0, 0, 0, 0.5)` | 0.9163 | fail |  | color--text-04-rgba-0-0-0-0-5 |
| 111 | color | text | `rgb(43 108 176)` | 0.9174 | fail |  | color--text-02-rgb-43-108-176 |
| 112 | color | text | `(host) color:#2b6cb0` | 0.9174 | fail |  | color--text-06-host-color-2b6cb0 |
| 113 | font | text | `700 20px/1 'Archivo', sans-serif` | 0.9182 | fail |  | font--text-01-700-20px-1-archivo-sans-serif |
| 114 | padding-top | box | `calc(var(--vh) * 0.06)` | 0.9184 | fail |  | padding-top--box-01-calc-var-vh-0-06 |
| 115 | grid-area | griditem | `1 / 1` | 0.9205 | fail |  | grid-area--griditem-01-1-1 |
| 116 | white-space | text | `nowrap` | 0.9235 | fail |  | white-space--text-01-nowrap |
| 117 | white-space | text | `(host) white-space:nowrap` | 0.9235 | fail |  | white-space--text-05-host-white-space-nowrap |
| 118 | font-family | text | `monospace` | 0.9242 | fail |  | font-family--text-03-monospace |
| 119 | font-family | text | `(host) font-family:monospace` | 0.9242 | fail |  | font-family--text-06-host-font-family-monospace |
| 120 | left | abs | `calc(var(--vw) * 0.08)` | 0.9268 | fail |  | left--abs-05-calc-var-vw-0-08 |
| 121 | opacity | svg | `0` | 0.9273 | fail |  | opacity--svg-02-0 |
| 122 | transform | svgorigin | `rotate(-90deg)` | 0.9273 | fail |  | transform--svgorigin-01-rotate-90deg |
| 123 | transform | svgorigin | `scaleX(0)` | 0.9273 | fail |  | transform--svgorigin-04-scalex-0 |
| 124 | text-align | text | `justify` | 0.9320 | fail |  | text-align--text-04-justify |
| 125 | border | padbox | `6px dashed #2b6cb0` | 0.9321 | fail |  | border--padbox-03-6px-dashed-2b6cb0 |
| 126 | inset | abs | `calc(50% - 30px) auto auto calc(50% - 40px)` | 0.9361 | fail |  | inset--abs-06-calc-50-30px-auto-auto-calc-50-40px |
| 127 | column-gap | flex | `calc(var(--vh) * 4)` | 0.9363 | fail |  | column-gap--flex-02-calc-var-vh-4 |
| 128 | border-color | padbox | `#2b6cb0` | 0.9368 | fail |  | border-color--padbox-01-2b6cb0 |
| 129 | gap | flex | `calc(var(--vw) * 5)` | 0.9373 | fail |  | gap--flex-03-calc-var-vw-5 |
| 130 | max-height | box | `calc(100% - 100px)` | 0.9374 | fail |  | max-height--box-03-calc-100-100px |
| 131 | color | text | `#d6336c` | 0.9382 | fail |  | color--text-01-d6336c |
| 132 | color | text | `var(--c)` | 0.9382 | fail |  | color--text-03-var-c |
| 133 | flex-basis | flexitem | `calc(100% - 140px)` | 0.9386 | fail |  | flex-basis--flexitem-03-calc-100-140px |
| 134 | line-height | text | `calc(var(--u) * 14)` | 0.9396 | fail |  | line-height--text-06-calc-var-u-14 |
| 135 | border-bottom | padbox | `8px solid #2b6cb0` | 0.9415 | fail |  | border-bottom--padbox-02-8px-solid-2b6cb0 |
| 136 | line-height | text | `0.85` | 0.9417 | fail |  | line-height--text-02-0-85 |
| 137 | vertical-align | inline | `10px` | 0.9422 | fail |  | vertical-align--inline-06-10px |
| 138 | border-top | padbox | `8px solid #2b6cb0` | 0.9433 | fail |  | border-top--padbox-02-8px-solid-2b6cb0 |
| 139 | height | box | `calc(100% - 40px)` | 0.9446 | fail |  | height--box-03-calc-100-40px |
| 140 | border-right | padbox | `8px solid #2b6cb0` | 0.9462 | fail |  | border-right--padbox-03-8px-solid-2b6cb0 |
| 141 | bottom | abs | `calc(100% - 100px)` | 0.9465 | fail |  | bottom--abs-02-calc-100-100px |
| 142 | border-top-width | padbox | `12px` | 0.9467 | fail |  | border-top-width--padbox-02-12px |
| 143 | position | abs | `fixed` | 0.9468 | fail |  | position--abs-04-fixed |
| 144 | top | abs | `calc(100% - 40px)` | 0.9475 | fail |  | top--abs-02-calc-100-40px |
| 145 | border-color | padbox | `#2b6cb0 #d6336c #2f9e44 #f59f00` | 0.9477 | fail |  | border-color--padbox-05-2b6cb0-d6336c-2f9e44-f59f00 |
| 146 | border-top-width | padbox | `1em` | 0.9478 | fail |  | border-top-width--padbox-03-1em |
| 147 | gap | grid | `calc(var(--vw) * 3)` | 0.9506 | fail |  | gap--grid-03-calc-var-vw-3 |
| 148 | border-top-width | padbox | `calc(var(--u) * 2)` | 0.9517 | fail |  | border-top-width--padbox-04-calc-var-u-2 |
| 149 | background-image | box | `$CHECK` | 0.9517 | fail |  | background-image--box-04-check |
| 150 | box-sizing | padbox | `content-box` | 0.9519 | fail |  | box-sizing--padbox-02-content-box |
| 151 | right | abs | `calc(100% - 140px)` | 0.9521 | fail |  | right--abs-02-calc-100-140px |
| 152 | background-repeat | bgimg | `repeat-y` | 0.9544 | fail |  | background-repeat--bgimg-03-repeat-y |
| 153 | border-right | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9545 | fail |  | border-right--padbox-01-calc-var-u-0-12-solid-444 |
| 154 | border-top | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9548 | fail |  | border-top--padbox-01-calc-var-u-0-12-solid-444 |
| 155 | border-bottom | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9549 | fail |  | border-bottom--padbox-03-calc-var-u-0-12-solid-444 |
| 156 | vertical-align | inline | `middle` | 0.9552 | fail |  | vertical-align--inline-05-middle |
| 157 | stroke-dasharray | svg | `0.1` | 0.9557 | fail |  | stroke-dasharray--svg-03-0-1 |
| 158 | border-radius | box | `50%` | 0.9575 | fail |  | border-radius--box-01-50 |
| 159 | border-right | padbox | `1px solid #444` | 0.9577 | fail |  | border-right--padbox-02-1px-solid-444 |
| 160 | border-color | padbox | `rgba(0,0,0,0.3)` | 0.9585 | fail |  | border-color--padbox-04-rgba-0-0-0-0-3 |
| 161 | vertical-align | inline | `-0.17em` | 0.9589 | fail |  | vertical-align--inline-02-0-17em |
| 162 | vertical-align | inline | `top` | 0.9589 | fail |  | vertical-align--inline-03-top |
| 163 | font | text | `400 calc(var(--u) * 6) 'Archivo', sans-serif` | 0.9595 | fail |  | font--text-02-400-calc-var-u-6-archivo-sans-serif |
| 164 | border-radius | box | `(host) border-radius:40px inherit` | 0.9595 | fail |  | border-radius--box-07-host-border-radius-40px-inherit |
| 165 | border-color | padbox | `#2b6cb0 #d6336c` | 0.9596 | fail |  | border-color--padbox-02-2b6cb0-d6336c |
| 166 | font-family | text | `serif` | 0.9597 | fail |  | font-family--text-04-serif |
| 167 | list-style | list | `decimal` | 0.9599 | fail |  | list-style--list-04-decimal |
| 168 | row-gap | flex | `calc(var(--vh) * 4)` | 0.9602 | fail |  | row-gap--flex-02-calc-var-vh-4 |
| 169 | height | box | `calc(50% + 1em)` | 0.9603 | fail |  | height--box-04-calc-50-1em |
| 170 | stroke-dashoffset | svg | `-0.3` | 0.9606 | fail |  | stroke-dashoffset--svg-04-0-3 |
| 171 | stroke-dashoffset | svg | `0` | 0.9618 | fail |  | stroke-dashoffset--svg-01-0 |
| 172 | stroke-dashoffset | svg | `1` | 0.9618 | fail |  | stroke-dashoffset--svg-03-1 |
| 173 | border-right | padbox | `none` | 0.9619 | fail |  | border-right--padbox-04-none |
| 174 | gap | flex | `calc(50% - 30px)` | 0.9625 | fail |  | gap--flex-06-calc-50-30px |
| 175 | bottom | abs | `calc(var(--vh) * 8)` | 0.9627 | fail |  | bottom--abs-05-calc-var-vh-8 |
| 176 | top | abs | `calc(var(--vh) * 10)` | 0.9636 | fail |  | top--abs-05-calc-var-vh-10 |
| 177 | stroke-dashoffset | svg | `0.25` | 0.9637 | fail |  | stroke-dashoffset--svg-02-0-25 |
| 178 | font-size | text | `12px` | 0.9637 | fail |  | font-size--text-01-12px |
| 179 | box-sizing | padbox | `border-box` | 0.9643 | fail |  | box-sizing--padbox-01-border-box |
| 180 | border | padbox | `2px solid #b8c2c4` | 0.9644 | fail |  | border--padbox-02-2px-solid-b8c2c4 |
| 181 | border | padbox | `3px dotted #222` | 0.9651 | fail |  | border--padbox-07-3px-dotted-222 |
| 182 | border-bottom | padbox | `1px solid rgba(20, 25, 27, 0.07)` | 0.9659 | fail |  | border-bottom--padbox-01-1px-solid-rgba-20-25-27-0-07 |
| 183 | border-top | padbox | `none` | 0.9662 | fail |  | border-top--padbox-03-none |
| 184 | border-top-width | padbox | `0` | 0.9662 | fail |  | border-top-width--padbox-01-0 |
| 185 | border-bottom | padbox | `none` | 0.9672 | fail |  | border-bottom--padbox-04-none |
| 186 | left | abs | `calc(100% - 40px)` | 0.9682 | fail |  | left--abs-02-calc-100-40px |
| 187 | filter | box | `grayscale(1)` | 0.9690 | fail |  | filter--box-06-grayscale-1 |
| 188 | vertical-align | inline | `calc(var(--u) * -0.9)` | 0.9696 | fail |  | vertical-align--inline-01-calc-var-u-0-9 |
| 189 | list-style | list | `square` | 0.9698 | fail |  | list-style--list-03-square |
| 190 | list-style | list | `disc` | 0.9700 | fail |  | list-style--list-02-disc |
| 191 | top | abs | `calc(50% + 1em)` | 0.9706 | fail |  | top--abs-04-calc-50-1em |
| 192 | bottom | abs | `calc(50% + 1em)` | 0.9707 | fail |  | bottom--abs-04-calc-50-1em |
| 193 | border | padbox | `calc(var(--u) * 0.35) solid #444` | 0.9720 | fail |  | border--padbox-01-calc-var-u-0-35-solid-444 |
| 194 | width | box | `calc(100% - 40px)` | 0.9731 | fail |  | width--box-03-calc-100-40px |
| 195 | z-index | stack | `-1` | 0.9734 | fail |  | z-index--stack-01-1 |
| 196 | overflow | overflow | `visible` | 0.9742 | fail |  | overflow--overflow-02-visible |
| 197 | object-fit | img | `contain` | 0.9772 | fail |  | object-fit--img-01-contain |
| 198 | object-fit | img | `cover` | 0.9772 | fail |  | object-fit--img-02-cover |
| 199 | object-fit | img | `fill` | 0.9772 | fail |  | object-fit--img-03-fill |
| 200 | object-fit | img | `none` | 0.9772 | fail |  | object-fit--img-04-none |
| 201 | object-fit | img | `scale-down` | 0.9772 | fail |  | object-fit--img-05-scale-down |
| 202 | list-style | list | `none` | 0.9776 | fail |  | list-style--list-01-none |
| 203 | content | pseudo | `'Ag'` | 0.9779 | fail |  | content--pseudo-02-ag |
| 204 | filter | box | `brightness(1.4)` | 0.9785 | fail |  | filter--box-05-brightness-1-4 |
| 205 | content | pseudo | `attr(data-x)` | 0.9797 | fail |  | content--pseudo-04-attr-data-x |
| 206 | stroke-dasharray | svg | `0.5 0.25` | 0.9800 | fail |  | stroke-dasharray--svg-02-0-5-0-25 |
| 207 | background-position | bgimg | `0 0` | 0.9800 | pass |  | background-position--bgimg-01-0-0 |
| 208 | opacity | svg | `0.5` | 0.9801 | pass |  | opacity--svg-01-0-5 |
| 209 | left | abs | `calc(50% + 1em)` | 0.9806 | pass |  | left--abs-04-calc-50-1em |
| 210 | background-position | bgimg | `100% 100%` | 0.9807 | pass |  | background-position--bgimg-03-100-100 |
| 211 | right | abs | `calc(50% + 1em)` | 0.9808 | pass |  | right--abs-04-calc-50-1em |
| 212 | content | pseudo | `'\2192'` | 0.9814 | pass |  | content--pseudo-03-2192 |
| 213 | background-position | bgimg | `center` | 0.9816 | pass |  | background-position--bgimg-02-center |
| 214 | background-position | bgimg | `calc(100% - 10px) 50%` | 0.9816 | pass |  | background-position--bgimg-05-calc-100-10px-50 |
| 215 | background-position | bgimg | `10px 20px` | 0.9816 | pass |  | background-position--bgimg-04-10px-20px |
| 216 | max-width | box | `calc(100% - 180px)` | 0.9822 | pass |  | max-width--box-03-calc-100-180px |
| 217 | align-content | flex | `space-around` | 0.9837 | pass |  | align-content--flex-05-space-around |
| 218 | content | pseudo | `''` | 0.9840 | pass |  | content--pseudo-01-v |
| 219 | background-repeat | bgimg | `no-repeat` | 0.9860 | pass |  | background-repeat--bgimg-01-no-repeat |
| 220 | width | box | `calc(50% + 1em)` | 0.9869 | pass |  | width--box-04-calc-50-1em |
| 221 | margin-right | inlinebox | `5%` | 0.9869 | pass |  | margin-right--inlinebox-04-5 |
| 222 | border-radius | box | `30px 0 30px 0` | 0.9891 | pass |  | border-radius--box-04-30px-0-30px-0 |
| 223 | box-shadow | box | `0 0 0 calc(var(--u) * 2) #2b6cb0, 0 0 20px #d6336c` | 0.9897 | pass |  | box-shadow--box-05-0-0-0-calc-var-u-2-2b6cb0-0-0-20px-d |
| 224 | border-top-left-radius | box | `50%` | 0.9900 | pass |  | border-top-left-radius--box-02-50 |
| 225 | border-radius | box | `10px / 30px` | 0.9901 | pass |  | border-radius--box-05-10px-30px |
| 226 | border-top-left-radius | box | `40px` | 0.9919 | pass |  | border-top-left-radius--box-01-40px |
| 227 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4))` | 0.9929 | pass |  | filter--box-02-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 228 | vertical-align | inline | `baseline` | 0.9932 | pass |  | vertical-align--inline-04-baseline |
| 229 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4)) blur(1px)` | 0.9941 | pass |  | filter--box-04-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 230 | min-width | boxsmall | `calc(100% + 40px)` | 0.9942 | pass |  | min-width--boxsmall-03-calc-100-40px |
| 231 | display | box | `inline-block` | 0.9944 | pass |  | display--box-02-inline-block |
| 232 | display | box | `inline-grid` | 0.9944 | pass |  | display--box-06-inline-grid |
| 233 | border-radius | box | `12px` | 0.9946 | pass |  | border-radius--box-02-12px |
| 234 | margin | box | `calc(var(--u) * 3.2) 0 0 0` | 0.9952 | pass |  | margin--box-03-calc-var-u-3-2-0-0-0 |
| 235 | align-content | grid | `space-evenly` | 0.9956 | pass |  | align-content--grid-04-space-evenly |
| 236 | inset | abs | `calc(var(--u) * -0.35)` | 0.9958 | pass |  | inset--abs-04-calc-var-u-0-35 |
| 237 | border-top-left-radius | box | `calc(var(--u) * 14)` | 0.9958 | pass |  | border-top-left-radius--box-03-calc-var-u-14 |
| 238 | padding | box | `calc(var(--u) * 3)` | 0.9962 | pass |  | padding--box-03-calc-var-u-3 |
| 239 | mix-blend-mode | blend | `overlay` | 0.9963 | pass |  | mix-blend-mode--blend-01-overlay |
| 240 | border | padbox | `1px solid rgba(20, 25, 27, 0.08)` | 0.9967 | pass |  | border--padbox-04-1px-solid-rgba-20-25-27-0-08 |
| 241 | padding-bottom | box | `0.08em` | 0.9970 | pass |  | padding-bottom--box-02-0-08em |
| 242 | mix-blend-mode | blend | `difference` | 0.9972 | pass |  | mix-blend-mode--blend-04-difference |
| 243 | box-shadow | box | `0 10px 20px rgba(0,0,0,0.35)` | 0.9973 | pass |  | box-shadow--box-02-0-10px-20px-rgba-0-0-0-0-35 |
| 244 | isolation | isolation | `auto` | 0.9974 | pass |  | isolation--isolation-02-auto |
| 245 | bottom | abs | `13%` | 0.9974 | pass |  | bottom--abs-01-13 |
| 246 | mix-blend-mode | blend | `screen` | 0.9975 | pass |  | mix-blend-mode--blend-03-screen |
| 247 | grid-template-columns | grid | `auto auto auto` | 0.9975 | pass |  | grid-template-columns--grid-06-auto-auto-auto |
| 248 | mix-blend-mode | blend | `multiply` | 0.9975 | pass |  | mix-blend-mode--blend-02-multiply |
| 249 | border-top-left-radius | box | `30px 10px` | 0.9976 | pass |  | border-top-left-radius--box-04-30px-10px |
| 250 | box-shadow | box | `var(--shadow)` | 0.9977 | pass |  | box-shadow--box-06-var-shadow |
| 251 | justify-content | flex | `space-evenly` | 0.9977 | pass |  | justify-content--flex-05-space-evenly |
| 252 | justify-content | grid | `space-evenly` | 0.9977 | pass |  | justify-content--grid-04-space-evenly |
| 253 | isolation | isolation | `isolate` | 0.9979 | pass |  | isolation--isolation-01-isolate |
| 254 | padding-bottom | box | `calc(var(--u) * 1.2)` | 0.9981 | pass |  | padding-bottom--box-01-calc-var-u-1-2 |
| 255 | gap | flex | `0.22em` | 0.9983 | pass |  | gap--flex-04-0-22em |
| 256 | margin-left | box | `0.07em` | 0.9983 | pass |  | margin-left--box-02-0-07em |
| 257 | margin-bottom | box | `calc(var(--u) * 1)` | 0.9983 | pass |  | margin-bottom--box-01-calc-var-u-1 |
| 258 | mix-blend-mode | blend | `normal` | 0.9984 | pass |  | mix-blend-mode--blend-05-normal |
| 259 | justify-content | flex | `space-around` | 0.9984 | pass |  | justify-content--flex-04-space-around |
| 260 | inset | abs | `-6% -10%` | 0.9986 | pass |  | inset--abs-02-6-10 |
| 261 | grid-template-columns | grid | `calc(var(--u) * 34) 1fr` | 0.9989 | pass |  | grid-template-columns--grid-04-calc-var-u-34-1fr |
| 262 | filter | box | `blur(4px)` | 0.9991 | pass |  | filter--box-01-blur-4px |
| 263 | left | abs | `38%` | 0.9991 | pass |  | left--abs-01-38 |
| 264 | box-shadow | box | `inset 0 8px 16px rgba(0,0,0,0.3)` | 0.9991 | pass |  | box-shadow--box-04-inset-0-8px-16px-rgba-0-0-0-0-3 |
| 265 | background-image | box | `linear-gradient(0deg, rgba(0,0,0,0.5), transparent), linear-gradient(90deg, #f59f00, #d6336c)` | 0.9992 | pass |  | background-image--box-05-linear-gradient-0deg-rgba-0-0-0-0-5 |
| 266 | border-radius | box | `calc(var(--u) * 2.2)` | 0.9994 | pass |  | border-radius--box-03-calc-var-u-2-2 |
| 267 | background | box | `radial-gradient(90% 80% at 50% 45%, #2a2729 0%, #0b0d10 100%)` | 0.9994 | pass |  | background--box-04-radial-gradient-90-80-at-50-45-2a272 |
| 268 | background | box | `linear-gradient(135deg, #f59f00, #1971c2)` | 0.9994 | pass |  | background--box-02-linear-gradient-135deg-f59f00-1971c2 |
| 269 | background-image | box | `linear-gradient(90deg, #f59f00 0%, #1971c2 100%)` | 0.9995 | pass |  | background-image--box-01-linear-gradient-90deg-f59f00-0-1971c |
| 270 | filter | box | `blur(calc(var(--u) * 2))` | 0.9995 | pass |  | filter--box-03-blur-calc-var-u-2 |
| 271 | left | abs | `-12%` | 0.9995 | pass |  | left--abs-03-12 |
| 272 | background-image | box | `radial-gradient(circle at 30% 40%, #fff, #2b6cb0)` | 0.9995 | pass |  | background-image--box-03-radial-gradient-circle-at-30-40-fff |
| 273 | margin-right | inlinebox | `calc(var(--u) * -1)` | 0.9996 | pass |  | margin-right--inlinebox-01-calc-var-u-1 |
| 274 | transform-origin | origin | `50% 50%` | 0.9998 | pass |  | transform-origin--origin-02-50-50 |
| 275 | stroke-linecap | svg | `square` | 0.9998 | pass |  | stroke-linecap--svg-03-square |
| 276 | background | box | `radial-gradient(120% 90% at 50% 0%, #ffffff 0%, #d6336c 60%)` | 0.9998 | pass |  | background--box-03-radial-gradient-120-90-at-50-0-fffff |
| 277 | clip-path | box | `circle(30px at 50% 50%)` | 0.9998 | pass |  | clip-path--box-02-circle-30px-at-50-50 |
| 278 | transform-origin | origin | `50% 70%` | 0.9999 | pass |  | transform-origin--origin-05-50-70 |
| 279 | box-shadow | box | `0 0 0 1px rgba(18,35,43,0.08), 0 3px 3px -1.5px rgba(0,0,0,0.2)` | 0.9999 | pass |  | box-shadow--box-01-0-0-0-1px-rgba-18-35-43-0-08-0-3px-3 |
| 280 | rotate | box | `var(--r, 20deg)` | 0.9999 | pass |  | rotate--box-03-var-r-20deg |
| 281 | stroke-linecap | svg | `round` | 0.9999 | pass |  | stroke-linecap--svg-01-round |
| 282 | stroke-linecap | svg | `(host) stroke-linecap:round` | 0.9999 | pass |  | stroke-linecap--svg-04-host-stroke-linecap-round |
| 283 | stroke-width | svg | `3.2` | 0.9999 | pass |  | stroke-width--svg-02-3-2 |
| 284 | stroke | svg | `(host) stroke:#2f9e44` | 0.9999 | pass |  | stroke--svg-06-host-stroke-2f9e44 |
| 285 | transform | box | `rotate(15deg)` | 0.9999 | pass |  | transform--box-02-rotate-15deg |
| 286 | stroke | svg | `#2b6cb0` | 0.9999 | pass |  | stroke--svg-01-2b6cb0 |
| 287 | stroke | svg | `currentColor` | 0.9999 | pass |  | stroke--svg-02-currentcolor |
| 288 | stroke-width | svg | `2.2` | 0.9999 | pass |  | stroke-width--svg-01-2-2 |
| 289 | clip-path | box | `inset(0 round 12px)` | 0.9999 | pass |  | clip-path--box-06-inset-0-round-12px |
| 290 | fill | svg | `none` | 0.9999 | pass |  | fill--svg-01-none |
| 291 | opacity | svg | `1` | 0.9999 | pass |  | opacity--svg-03-1 |
| 292 | stroke | svg | `var(--c)` | 0.9999 | pass |  | stroke--svg-04-var-c |
| 293 | stroke-dasharray | svg | `1` | 0.9999 | pass |  | stroke-dasharray--svg-01-1 |
| 294 | stroke-dasharray | svg | `none` | 0.9999 | pass |  | stroke-dasharray--svg-04-none |
| 295 | stroke-linecap | svg | `butt` | 0.9999 | pass |  | stroke-linecap--svg-02-butt |
| 296 | stroke-linejoin | svg | `miter` | 0.9999 | pass |  | stroke-linejoin--svg-02-miter |
| 297 | fill | svg | `#2b6cb0` | 0.9999 | pass |  | fill--svg-02-2b6cb0 |
| 298 | fill | svg | `currentColor` | 0.9999 | pass |  | fill--svg-04-currentcolor |
| 299 | fill | svg | `(host) fill:#f59f00` | 0.9999 | pass |  | fill--svg-05-host-fill-f59f00 |
| 300 | stroke-width | svg | `(host) stroke-width:22px` | 0.9999 | pass |  | stroke-width--svg-06-host-stroke-width-22px |
| 301 | fill | svg | `var(--c)` | 0.9999 | pass |  | fill--svg-03-var-c |
| 302 | padding | box | `0 calc(var(--u) * 3.4) 0 calc(var(--u) * 4.4)` | 0.9999 | pass |  | padding--box-04-0-calc-var-u-3-4-0-calc-var-u-4-4 |
| 303 | rotate | box | `30deg` | 0.9999 | pass |  | rotate--box-02-30deg |
| 304 | stroke-width | svg | `0.5em` | 0.9999 | pass |  | stroke-width--svg-05-0-5em |
| 305 | opacity | box | `(host) opacity:0.5` | 0.9999 | pass |  | opacity--box-06-host-opacity-0-5 |
| 306 | rotate | box | `0.1turn` | 0.9999 | pass |  | rotate--box-04-0-1turn |
| 307 | stroke-width | svg | `2px` | 0.9999 | pass |  | stroke-width--svg-04-2px |
| 308 | clip-path | box | `inset(-0.1em -0.5em 66% -0.5em)` | 1.0000 | pass |  | clip-path--box-03-inset-0-1em-0-5em-66-0-5em |
| 309 | stroke-width | svg | `24` | 1.0000 | pass |  | stroke-width--svg-03-24 |
| 310 | transform-origin | origin | `left` | 1.0000 | pass |  | transform-origin--origin-03-left |
| 311 | transform-origin | origin | `left center` | 1.0000 | pass |  | transform-origin--origin-04-left-center |
| 312 | stroke | svg | `#ffffff` | 1.0000 | pass |  | stroke--svg-03-ffffff |
| 313 | transform | box | `translate(-50%, -50%) rotate(10deg)` | 1.0000 | pass |  | transform--box-06-translate-50-50-rotate-10deg |
| 314 | transform-origin | origin | `100% 0` | 1.0000 | pass |  | transform-origin--origin-06-100-0 |
| 315 | stroke-linejoin | svg | `round` | 1.0000 | pass |  | stroke-linejoin--svg-01-round |
| 316 | transform-origin | origin | `50px 50px` | 1.0000 | pass |  | transform-origin--origin-01-50px-50px |
| 317 | stroke-linejoin | svg | `bevel` | 1.0000 | pass |  | stroke-linejoin--svg-03-bevel |
| 318 | stroke-linejoin | svg | `(host) stroke-linejoin:bevel` | 1.0000 | pass |  | stroke-linejoin--svg-04-host-stroke-linejoin-bevel |
| 319 | background-image | box | `linear-gradient(to top, #000 50%, transparent 72%)` | 1.0000 | pass |  | background-image--box-02-linear-gradient-to-top-000-50-transp |
| 320 | opacity | box | `0.08` | 1.0000 | pass |  | opacity--box-01-0-08 |
| 321 | background | box | `rgba(214, 51, 108, 0.5)` | 1.0000 | pass |  | background--box-06-rgba-214-51-108-0-5 |
| 322 | background-color | box | `rgb(43 108 176 / 50%)` | 1.0000 | pass |  | background-color--box-02-rgb-43-108-176-50 |
| 323 | opacity | box | `0.8` | 1.0000 | pass |  | opacity--box-03-0-8 |
| 324 | clip-path | box | `polygon(50% 0, 100% 100%, 0 100%)` | 1.0000 | pass |  | clip-path--box-05-polygon-50-0-100-100-0-100 |
| 325 | transform | box | `matrix(1, 0.2, -0.2, 1, 10, 5)` | 1.0000 | pass |  | transform--box-07-matrix-1-0-2-0-2-1-10-5 |
| 326 | transform | box | `skewX(-12deg)` | 1.0000 | pass |  | transform--box-05-skewx-12deg |
| 327 | transform | box | `scale(1.3)` | 1.0000 | pass |  | transform--box-03-scale-1-3 |
| 328 | scale | box | `0.5 1.5` | 1.0000 | pass |  | scale--box-03-0-5-1-5 |
| 329 | align-content | flex | `space-between` | 1.0000 | pass |  | align-content--flex-01-space-between |
| 330 | align-content | flex | `end` | 1.0000 | pass |  | align-content--flex-02-end |
| 331 | align-content | flex | `center` | 1.0000 | pass |  | align-content--flex-03-center |
| 332 | align-content | flex | `stretch` | 1.0000 | pass |  | align-content--flex-04-stretch |
| 333 | align-content | grid | `center` | 1.0000 | pass |  | align-content--grid-01-center |
| 334 | align-content | grid | `end` | 1.0000 | pass |  | align-content--grid-02-end |
| 335 | align-content | grid | `space-between` | 1.0000 | pass |  | align-content--grid-03-space-between |
| 336 | align-items | flex | `center` | 1.0000 | pass |  | align-items--flex-01-center |
| 337 | align-items | flex | `baseline` | 1.0000 | pass |  | align-items--flex-02-baseline |
| 338 | align-items | flex | `flex-start` | 1.0000 | pass |  | align-items--flex-03-flex-start |
| 339 | align-items | flex | `flex-end` | 1.0000 | pass |  | align-items--flex-04-flex-end |
| 340 | align-items | flex | `stretch` | 1.0000 | pass |  | align-items--flex-05-stretch |
| 341 | align-items | grid | `center` | 1.0000 | pass |  | align-items--grid-01-center |
| 342 | align-items | grid | `start` | 1.0000 | pass |  | align-items--grid-02-start |
| 343 | align-items | grid | `end` | 1.0000 | pass |  | align-items--grid-03-end |
| 344 | align-items | grid | `stretch` | 1.0000 | pass |  | align-items--grid-04-stretch |
| 345 | align-self | flexitem | `center` | 1.0000 | pass |  | align-self--flexitem-01-center |
| 346 | align-self | flexitem | `flex-end` | 1.0000 | pass |  | align-self--flexitem-02-flex-end |
| 347 | align-self | flexitem | `stretch` | 1.0000 | pass |  | align-self--flexitem-03-stretch |
| 348 | align-self | flexitem | `baseline` | 1.0000 | pass |  | align-self--flexitem-04-baseline |
| 349 | background | box | `#0b0d10` | 1.0000 | pass |  | background--box-01-0b0d10 |
| 350 | background | box | `var(--c)` | 1.0000 | pass |  | background--box-05-var-c |
| 351 | background-color | box | `#2b6cb0` | 1.0000 | pass |  | background-color--box-01-2b6cb0 |
| 352 | background-color | box | `var(--c)` | 1.0000 | pass |  | background-color--box-03-var-c |
| 353 | background-color | box | `hsl(150 60% 40%)` | 1.0000 | pass |  | background-color--box-04-hsl-150-60-40 |
| 354 | background-color | box | `transparent` | 1.0000 | pass |  | background-color--box-05-transparent |
| 355 | border | padbox | `none` | 1.0000 | pass |  | border--padbox-05-none |
| 356 | border | padbox | `4px double #d6336c` | 1.0000 | pass |  | border--padbox-06-4px-double-d6336c |
| 357 | border-color | padbox | `var(--c)` | 1.0000 | pass |  | border-color--padbox-03-var-c |
| 358 | border-radius | box | `0` | 1.0000 | pass |  | border-radius--box-06-0 |
| 359 | bottom | abs | `-40%` | 1.0000 | pass |  | bottom--abs-03-40 |
| 360 | bottom | abs | `0` | 1.0000 | pass |  | bottom--abs-06-0 |
| 361 | box-shadow | box | `inset 0 0 0 6px #2b6cb0` | 1.0000 | pass |  | box-shadow--box-03-inset-0-0-0-6px-2b6cb0 |
| 362 | box-shadow | box | `none` | 1.0000 | pass |  | box-shadow--box-07-none |
| 363 | clip-path | box | `inset(10% 20% 30% 5%)` | 1.0000 | pass |  | clip-path--box-01-inset-10-20-30-5 |
| 364 | clip-path | box | `circle(0 at 50% 50%)` | 1.0000 | pass |  | clip-path--box-04-circle-0-at-50-50 |
| 365 | clip-path | box | `inset(100% 0 0 0)` | 1.0000 | pass |  | clip-path--box-07-inset-100-0-0-0 |
| 366 | column-gap | flex | `10px` | 1.0000 | pass |  | column-gap--flex-01-10px |
| 367 | column-gap | flex | `1em` | 1.0000 | pass |  | column-gap--flex-03-1em |
| 368 | column-gap | flex | `5%` | 1.0000 | pass |  | column-gap--flex-04-5 |
| 369 | display | box | `block` | 1.0000 | pass |  | display--box-01-block |
| 370 | display | box | `flex` | 1.0000 | pass |  | display--box-03-flex |
| 371 | display | box | `grid` | 1.0000 | pass |  | display--box-04-grid |
| 372 | display | box | `none` | 1.0000 | pass |  | display--box-05-none |
| 373 | display | box | `inline` | 1.0000 | pass |  | display--box-07-inline |
| 374 | filter | box | `none` | 1.0000 | pass |  | filter--box-07-none |
| 375 | flex | flexitem | `none` | 1.0000 | pass |  | flex--flexitem-01-none |
| 376 | flex | flexitem | `1` | 1.0000 | pass |  | flex--flexitem-02-1 |
| 377 | flex | flexitem | `0 0 80px` | 1.0000 | pass |  | flex--flexitem-03-0-0-80px |
| 378 | flex | flexitem | `2 1 auto` | 1.0000 | pass |  | flex--flexitem-04-2-1-auto |
| 379 | flex | flexitem | `1 1 0` | 1.0000 | pass |  | flex--flexitem-05-1-1-0 |
| 380 | flex | flexitem | `1 0 calc(50% - 20px)` | 1.0000 | pass |  | flex--flexitem-06-1-0-calc-50-20px |
| 381 | flex-basis | flexitem | `100px` | 1.0000 | pass |  | flex-basis--flexitem-01-100px |
| 382 | flex-basis | flexitem | `50%` | 1.0000 | pass |  | flex-basis--flexitem-02-50 |
| 383 | flex-basis | flexitem | `auto` | 1.0000 | pass |  | flex-basis--flexitem-04-auto |
| 384 | flex-direction | flex | `column` | 1.0000 | pass |  | flex-direction--flex-01-column |
| 385 | flex-direction | flex | `row-reverse` | 1.0000 | pass |  | flex-direction--flex-02-row-reverse |
| 386 | flex-direction | flex | `column-reverse` | 1.0000 | pass |  | flex-direction--flex-03-column-reverse |
| 387 | flex-direction | flex | `row` | 1.0000 | pass |  | flex-direction--flex-04-row |
| 388 | flex-grow | flexitem | `1` | 1.0000 | pass |  | flex-grow--flexitem-01-1 |
| 389 | flex-grow | flexitem | `3` | 1.0000 | pass |  | flex-grow--flexitem-02-3 |
| 390 | flex-grow | flexitem | `0` | 1.0000 | pass |  | flex-grow--flexitem-03-0 |
| 391 | flex-wrap | flex | `wrap` | 1.0000 | pass |  | flex-wrap--flex-01-wrap |
| 392 | flex-wrap | flex | `nowrap` | 1.0000 | pass |  | flex-wrap--flex-02-nowrap |
| 393 | flex-wrap | flex | `wrap-reverse` | 1.0000 | pass |  | flex-wrap--flex-03-wrap-reverse |
| 394 | gap | flex | `0` | 1.0000 | pass |  | gap--flex-01-0 |
| 395 | gap | flex | `10px` | 1.0000 | pass |  | gap--flex-02-10px |
| 396 | gap | flex | `5px 20px` | 1.0000 | pass |  | gap--flex-05-5px-20px |
| 397 | gap | grid | `0` | 1.0000 | pass |  | gap--grid-01-0 |
| 398 | gap | grid | `10px` | 1.0000 | pass |  | gap--grid-02-10px |
| 399 | gap | grid | `0.5em` | 1.0000 | pass |  | gap--grid-04-0-5em |
| 400 | gap | grid | `4px 16px` | 1.0000 | pass |  | gap--grid-05-4px-16px |
| 401 | grid-area | griditem | `1 / 2 / 2 / 3` | 1.0000 | pass |  | grid-area--griditem-03-1-2-2-3 |
| 402 | grid-template-columns | grid | `60px 1fr` | 1.0000 | pass |  | grid-template-columns--grid-01-60px-1fr |
| 403 | grid-template-columns | grid | `1fr 2fr` | 1.0000 | pass |  | grid-template-columns--grid-02-1fr-2fr |
| 404 | grid-template-columns | grid | `repeat(2, 1fr)` | 1.0000 | pass |  | grid-template-columns--grid-03-repeat-2-1fr |
| 405 | grid-template-columns | grid | `50% 50%` | 1.0000 | pass |  | grid-template-columns--grid-05-50-50 |
| 406 | height | box | `100%` | 1.0000 | pass |  | height--box-01-100 |
| 407 | height | box | `6em` | 1.0000 | pass |  | height--box-05-6em |
| 408 | height | box | `30px` | 1.0000 | pass |  | height--box-06-30px |
| 409 | inset | abs | `0` | 1.0000 | pass |  | inset--abs-01-0 |
| 410 | inset | abs | `10px 20px` | 1.0000 | pass |  | inset--abs-03-10px-20px |
| 411 | inset | abs | `5% 10% 15% 20%` | 1.0000 | pass |  | inset--abs-05-5-10-15-20 |
| 412 | justify-content | flex | `space-between` | 1.0000 | pass |  | justify-content--flex-01-space-between |
| 413 | justify-content | flex | `center` | 1.0000 | pass |  | justify-content--flex-02-center |
| 414 | justify-content | flex | `flex-end` | 1.0000 | pass |  | justify-content--flex-03-flex-end |
| 415 | justify-content | flex | `flex-start` | 1.0000 | pass |  | justify-content--flex-06-flex-start |
| 416 | justify-content | grid | `center` | 1.0000 | pass |  | justify-content--grid-01-center |
| 417 | justify-content | grid | `end` | 1.0000 | pass |  | justify-content--grid-02-end |
| 418 | justify-content | grid | `space-between` | 1.0000 | pass |  | justify-content--grid-03-space-between |
| 419 | justify-items | grid | `center` | 1.0000 | pass |  | justify-items--grid-01-center |
| 420 | justify-items | grid | `start` | 1.0000 | pass |  | justify-items--grid-02-start |
| 421 | justify-items | grid | `end` | 1.0000 | pass |  | justify-items--grid-03-end |
| 422 | justify-items | grid | `stretch` | 1.0000 | pass |  | justify-items--grid-04-stretch |
| 423 | left | abs | `0` | 1.0000 | pass |  | left--abs-06-0 |
| 424 | margin | box | `0` | 1.0000 | pass |  | margin--box-01-0 |
| 425 | margin | box | `10px 20px` | 1.0000 | pass |  | margin--box-02-10px-20px |
| 426 | margin | box | `-10px 0 0 30px` | 1.0000 | pass |  | margin--box-04-10px-0-0-30px |
| 427 | margin | box | `1em` | 1.0000 | pass |  | margin--box-05-1em |
| 428 | margin | box | `5% 0 0 10%` | 1.0000 | pass |  | margin--box-06-5-0-0-10 |
| 429 | margin | box | `0 auto` | 1.0000 | pass |  | margin--box-07-0-auto |
| 430 | margin | flexitem | `0 auto` | 1.0000 | pass |  | margin--flexitem-01-0-auto |
| 431 | margin | flexitem | `auto 0 0 auto` | 1.0000 | pass |  | margin--flexitem-02-auto-0-0-auto |
| 432 | margin | flexitem | `10px 0 0 20px` | 1.0000 | pass |  | margin--flexitem-03-10px-0-0-20px |
| 433 | margin-bottom | box | `0.4em` | 1.0000 | pass |  | margin-bottom--box-02-0-4em |
| 434 | margin-bottom | box | `20px` | 1.0000 | pass |  | margin-bottom--box-03-20px |
| 435 | margin-bottom | box | `-10px` | 1.0000 | pass |  | margin-bottom--box-04-10px |
| 436 | margin-left | box | `30px` | 1.0000 | pass |  | margin-left--box-03-30px |
| 437 | margin-left | box | `10%` | 1.0000 | pass |  | margin-left--box-04-10 |
| 438 | margin-left | box | `-12px` | 1.0000 | pass |  | margin-left--box-05-12px |
| 439 | margin-right | inlinebox | `20px` | 1.0000 | pass |  | margin-right--inlinebox-02-20px |
| 440 | margin-right | inlinebox | `1em` | 1.0000 | pass |  | margin-right--inlinebox-03-1em |
| 441 | margin-top | box | `0` | 1.0000 | pass |  | margin-top--box-01-0 |
| 442 | margin-top | box | `calc(var(--u) * 5)` | 1.0000 | pass |  | margin-top--box-02-calc-var-u-5 |
| 443 | margin-top | box | `1em` | 1.0000 | pass |  | margin-top--box-03-1em |
| 444 | margin-top | box | `10%` | 1.0000 | pass |  | margin-top--box-04-10 |
| 445 | margin-top | box | `-8px` | 1.0000 | pass |  | margin-top--box-05-8px |
| 446 | mask-image | maskbox | `none` | 1.0000 | pass |  | mask-image--maskbox-04-none |
| 447 | mask-size | maskbox | `250% 100%` | 1.0000 | pass |  | mask-size--maskbox-02-250-100 |
| 448 | max-height | box | `40px` | 1.0000 | pass |  | max-height--box-01-40px |
| 449 | max-height | box | `20%` | 1.0000 | pass |  | max-height--box-02-20 |
| 450 | max-height | box | `3em` | 1.0000 | pass |  | max-height--box-04-3em |
| 451 | max-height | box | `none` | 1.0000 | pass |  | max-height--box-05-none |
| 452 | max-width | box | `80px` | 1.0000 | pass |  | max-width--box-01-80px |
| 453 | max-width | box | `50%` | 1.0000 | pass |  | max-width--box-02-50 |
| 454 | max-width | box | `4em` | 1.0000 | pass |  | max-width--box-04-4em |
| 455 | max-width | box | `none` | 1.0000 | pass |  | max-width--box-05-none |
| 456 | min-height | boxsmall | `40px` | 1.0000 | pass |  | min-height--boxsmall-01-40px |
| 457 | min-height | boxsmall | `1.5em` | 1.0000 | pass |  | min-height--boxsmall-02-1-5em |
| 458 | min-height | boxsmall | `1.2em` | 1.0000 | pass |  | min-height--boxsmall-03-1-2em |
| 459 | min-height | boxsmall | `calc(var(--u) * 6.2)` | 1.0000 | pass |  | min-height--boxsmall-04-calc-var-u-6-2 |
| 460 | min-height | boxsmall | `50%` | 1.0000 | pass |  | min-height--boxsmall-05-50 |
| 461 | min-width | boxsmall | `120px` | 1.0000 | pass |  | min-width--boxsmall-01-120px |
| 462 | min-width | boxsmall | `10em` | 1.0000 | pass |  | min-width--boxsmall-02-10em |
| 463 | min-width | boxsmall | `50%` | 1.0000 | pass |  | min-width--boxsmall-04-50 |
| 464 | opacity | box | `0.5` | 1.0000 | pass |  | opacity--box-02-0-5 |
| 465 | opacity | box | `0` | 1.0000 | pass |  | opacity--box-04-0 |
| 466 | opacity | box | `1` | 1.0000 | pass |  | opacity--box-05-1 |
| 467 | padding | box | `0` | 1.0000 | pass |  | padding--box-01-0 |
| 468 | padding | box | `10px 20px` | 1.0000 | pass |  | padding--box-02-10px-20px |
| 469 | padding | box | `1em` | 1.0000 | pass |  | padding--box-05-1em |
| 470 | padding | box | `5%` | 1.0000 | pass |  | padding--box-06-5 |
| 471 | padding-bottom | box | `20px` | 1.0000 | pass |  | padding-bottom--box-03-20px |
| 472 | padding-bottom | box | `10%` | 1.0000 | pass |  | padding-bottom--box-04-10 |
| 473 | padding-left | box | `20px` | 1.0000 | pass |  | padding-left--box-01-20px |
| 474 | padding-left | box | `2em` | 1.0000 | pass |  | padding-left--box-02-2em |
| 475 | padding-left | box | `10%` | 1.0000 | pass |  | padding-left--box-03-10 |
| 476 | padding-left | box | `calc(100% / 4)` | 1.0000 | pass |  | padding-left--box-04-calc-100-4 |
| 477 | padding-top | box | `20px` | 1.0000 | pass |  | padding-top--box-02-20px |
| 478 | padding-top | box | `1em` | 1.0000 | pass |  | padding-top--box-03-1em |
| 479 | padding-top | box | `10%` | 1.0000 | pass |  | padding-top--box-04-10 |
| 480 | place-content | grid | `center` | 1.0000 | pass |  | place-content--grid-01-center |
| 481 | place-content | grid | `end` | 1.0000 | pass |  | place-content--grid-02-end |
| 482 | place-content | grid | `space-between` | 1.0000 | pass |  | place-content--grid-03-space-between |
| 483 | place-content | grid | `start center` | 1.0000 | pass |  | place-content--grid-04-start-center |
| 484 | place-content | grid | `space-around` | 1.0000 | pass |  | place-content--grid-05-space-around |
| 485 | place-items | grid | `center` | 1.0000 | pass |  | place-items--grid-01-center |
| 486 | place-items | grid | `end start` | 1.0000 | pass |  | place-items--grid-02-end-start |
| 487 | place-items | grid | `start` | 1.0000 | pass |  | place-items--grid-03-start |
| 488 | place-items | grid | `stretch center` | 1.0000 | pass |  | place-items--grid-04-stretch-center |
| 489 | pointer-events | box | `none` | 1.0000 | pass |  | pointer-events--box-01-none |
| 490 | pointer-events | box | `auto` | 1.0000 | pass |  | pointer-events--box-02-auto |
| 491 | pointer-events | box | `(host) pointer-events:none` | 1.0000 | pass |  | pointer-events--box-03-host-pointer-events-none |
| 492 | position | abs | `absolute` | 1.0000 | pass |  | position--abs-01-absolute |
| 493 | position | abs | `relative` | 1.0000 | pass |  | position--abs-02-relative |
| 494 | position | abs | `static` | 1.0000 | pass |  | position--abs-03-static |
| 495 | right | abs | `15%` | 1.0000 | pass |  | right--abs-01-15 |
| 496 | right | abs | `-10%` | 1.0000 | pass |  | right--abs-03-10 |
| 497 | right | abs | `0` | 1.0000 | pass |  | right--abs-05-0 |
| 498 | rotate | box | `-90deg` | 1.0000 | pass |  | rotate--box-01-90deg |
| 499 | row-gap | flex | `10px` | 1.0000 | pass |  | row-gap--flex-01-10px |
| 500 | row-gap | flex | `1em` | 1.0000 | pass |  | row-gap--flex-03-1em |
| 501 | scale | box | `0 1` | 1.0000 | pass |  | scale--box-01-0-1 |
| 502 | scale | box | `1.4` | 1.0000 | pass |  | scale--box-02-1-4 |
| 503 | scale | box | `1` | 1.0000 | pass |  | scale--box-04-1 |
| 504 | stroke | svg | `none` | 1.0000 | pass |  | stroke--svg-05-none |
| 505 | top | abs | `20%` | 1.0000 | pass |  | top--abs-01-20 |
| 506 | top | abs | `-30%` | 1.0000 | pass |  | top--abs-03-30 |
| 507 | top | abs | `0` | 1.0000 | pass |  | top--abs-06-0 |
| 508 | transform | box | `translate(20px, 10px)` | 1.0000 | pass |  | transform--box-01-translate-20px-10px |
| 509 | transform | box | `scaleX(0)` | 1.0000 | pass |  | transform--box-04-scalex-0 |
| 510 | translate | box | `-50% 0` | 1.0000 | pass |  | translate--box-01-50-0 |
| 511 | translate | box | `-50% -50%` | 1.0000 | pass |  | translate--box-02-50-50 |
| 512 | translate | box | `20px` | 1.0000 | pass |  | translate--box-03-20px |
| 513 | translate | box | `20px 10px` | 1.0000 | pass |  | translate--box-04-20px-10px |
| 514 | visibility | box | `hidden` | 1.0000 | pass |  | visibility--box-01-hidden |
| 515 | visibility | box | `visible` | 1.0000 | pass |  | visibility--box-02-visible |
| 516 | visibility | box | `collapse` | 1.0000 | pass |  | visibility--box-03-collapse |
| 517 | visibility | box | `(host) visibility:hidden` | 1.0000 | pass |  | visibility--box-04-host-visibility-hidden |
| 518 | width | box | `100%` | 1.0000 | pass |  | width--box-01-100 |
| 519 | width | box | `12em` | 1.0000 | pass |  | width--box-05-12em |
| 520 | width | box | `auto` | 1.0000 | pass |  | width--box-06-auto |
| 521 | z-index | stack | `0` | 1.0000 | pass |  | z-index--stack-02-0 |
| 522 | z-index | stack | `2` | 1.0000 | pass |  | z-index--stack-03-2 |
| 523 | z-index | stack | `4` | 1.0000 | pass |  | z-index--stack-04-4 |
| 524 | z-index | stack | `auto` | 1.0000 | pass |  | z-index--stack-05-auto |
