# CSS diff report: vawe-engine against the reference pictures

Pages 524, pass 512, fail 2, error 10, no ref 0. SSIM threshold 0.98 (mean of R, G, B, 7x7 windows), the 320x180 corner of a 1920x1080 render at t=0.
Engine binary `engine-session`, repo at 8414bf51c. Regenerate: `node engine/scripts/gen-css-pages.mjs && node engine/scripts/css-diff.mjs`.
Side-by-side (reference, engine, difference x4) for each failure: `tests/css/diffs/<page>.png` (not committed).

## By property (worst first)

| property | pages | not passing | worst SSIM |
|---|---|---|---|
| background-repeat | 5 | 1 | 0.0000 |
| font-optical-sizing | 2 | 1 | 0.0000 |
| object-fit | 5 | 5 | 0.0000 |
| transform-box | 4 | 3 | 0.0000 |
| font-family | 6 | 1 | 0.9170 |
| z-index | 5 | 1 | 0.9734 |
| border | 7 | 0 | 0.9833 |
| align-content | 9 | 0 | 0.9837 |
| border-top | 3 | 0 | 0.9848 |
| border-top-width | 4 | 0 | 0.9877 |
| border-bottom | 4 | 0 | 0.9900 |
| box-shadow | 7 | 0 | 0.9925 |
| border-right | 4 | 0 | 0.9945 |
| margin | 10 | 0 | 0.9950 |
| inset | 6 | 0 | 0.9957 |
| font-size | 7 | 0 | 0.9958 |
| border-top-left-radius | 4 | 0 | 0.9962 |
| padding | 6 | 0 | 0.9964 |
| stroke-dasharray | 4 | 0 | 0.9964 |
| mix-blend-mode | 5 | 0 | 0.9969 |
| padding-bottom | 4 | 0 | 0.9971 |
| padding-top | 4 | 0 | 0.9975 |
| bottom | 6 | 0 | 0.9975 |
| grid-template-columns | 6 | 0 | 0.9977 |
| justify-content | 10 | 0 | 0.9977 |
| stroke-dashoffset | 4 | 0 | 0.9977 |
| isolation | 2 | 0 | 0.9978 |
| content | 4 | 0 | 0.9978 |
| margin-left | 5 | 0 | 0.9978 |
| gap | 11 | 0 | 0.9979 |
| margin-bottom | 4 | 0 | 0.9984 |
| left | 6 | 0 | 0.9984 |
| text-decoration | 3 | 0 | 0.9987 |
| font | 5 | 0 | 0.9987 |
| letter-spacing | 7 | 0 | 0.9987 |
| filter | 7 | 0 | 0.9992 |
| font-weight | 7 | 0 | 0.9992 |
| vertical-align | 6 | 0 | 0.9992 |
| background-image | 5 | 0 | 0.9993 |
| white-space | 5 | 0 | 0.9993 |
| overflow | 5 | 0 | 0.9993 |
| text-transform | 5 | 0 | 0.9993 |
| word-spacing | 5 | 0 | 0.9994 |
| text-align | 5 | 0 | 0.9994 |
| background | 6 | 0 | 0.9994 |
| border-radius | 7 | 0 | 0.9995 |
| font-style | 4 | 0 | 0.9995 |
| line-height | 7 | 0 | 0.9996 |
| font-feature-settings | 4 | 0 | 0.9996 |
| font-stretch | 3 | 0 | 0.9996 |
| font-variant-numeric | 4 | 0 | 0.9996 |
| color | 6 | 0 | 0.9996 |
| stroke-linecap | 4 | 0 | 0.9996 |
| margin-right | 4 | 0 | 0.9996 |
| list-style | 4 | 0 | 0.9996 |
| transform-origin | 6 | 0 | 0.9997 |
| transform | 12 | 0 | 0.9997 |
| stroke | 6 | 0 | 0.9997 |
| stroke-width | 6 | 0 | 0.9998 |
| clip-path | 7 | 0 | 0.9998 |
| rotate | 4 | 0 | 0.9998 |
| fill | 5 | 0 | 0.9998 |
| opacity | 9 | 0 | 0.9998 |
| stroke-linejoin | 4 | 0 | 0.9998 |
| mask-image | 4 | 0 | 0.9998 |
| mask-repeat | 3 | 0 | 0.9999 |
| mask-size | 4 | 0 | 0.9999 |
| mask-position | 4 | 0 | 0.9999 |
| border-color | 5 | 0 | 1.0000 |
| scale | 4 | 0 | 1.0000 |
| align-items | 9 | 0 | 1.0000 |
| align-self | 4 | 0 | 1.0000 |
| background-color | 5 | 0 | 1.0000 |
| background-position | 5 | 0 | 1.0000 |
| background-size | 6 | 0 | 1.0000 |
| box-sizing | 2 | 0 | 1.0000 |
| column-gap | 4 | 0 | 1.0000 |
| display | 7 | 0 | 1.0000 |
| flex | 6 | 0 | 1.0000 |
| flex-basis | 4 | 0 | 1.0000 |
| flex-direction | 4 | 0 | 1.0000 |
| flex-grow | 3 | 0 | 1.0000 |
| flex-wrap | 3 | 0 | 1.0000 |
| grid-area | 5 | 0 | 1.0000 |
| height | 6 | 0 | 1.0000 |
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
| position | 4 | 0 | 1.0000 |
| right | 5 | 0 | 1.0000 |
| row-gap | 3 | 0 | 1.0000 |
| top | 6 | 0 | 1.0000 |
| translate | 5 | 0 | 1.0000 |
| visibility | 4 | 0 | 1.0000 |
| width | 6 | 0 | 1.0000 |

## Every page (worst first)

| # | property | kind | value | SSIM | status | note | page |
|---|---|---|---|---|---|---|---|
| 1 | background-repeat | bgimg | `space` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | background-repeat--bgimg-04-space |
| 2 | font-optical-sizing | text | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-optical-sizing--text-02-none |
| 3 | object-fit | img | `contain` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | object-fit--img-01-contain |
| 4 | object-fit | img | `cover` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | object-fit--img-02-cover |
| 5 | object-fit | img | `fill` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | object-fit--img-03-fill |
| 6 | object-fit | img | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | object-fit--img-04-none |
| 7 | object-fit | img | `scale-down` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | object-fit--img-05-scale-down |
| 8 | transform-box | svgorigin | `fill-box` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-02-fill-box |
| 9 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:50% 50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-03-transform-box-fill-box-transform-ori |
| 10 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:left` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-04-transform-box-fill-box-transform-ori |
| 11 | font-family | text | `'Missing Font', 'Archivo'` | 0.9170 | fail |  | font-family--text-02-missing-font-archivo |
| 12 | z-index | stack | `-1` | 0.9734 | fail |  | z-index--stack-01-1 |
| 13 | transform-box | svgorigin | `view-box` | 0.9816 | pass |  | transform-box--svgorigin-01-view-box |
| 14 | border | padbox | `calc(var(--u) * 0.35) solid #444` | 0.9833 | pass |  | border--padbox-01-calc-var-u-0-35-solid-444 |
| 15 | align-content | flex | `space-around` | 0.9837 | pass |  | align-content--flex-05-space-around |
| 16 | border-top | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9848 | pass |  | border-top--padbox-01-calc-var-u-0-12-solid-444 |
| 17 | border-top-width | padbox | `calc(var(--u) * 2)` | 0.9877 | pass |  | border-top-width--padbox-04-calc-var-u-2 |
| 18 | font-family | text | `serif` | 0.9889 | pass |  | font-family--text-04-serif |
| 19 | border-bottom | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9900 | pass |  | border-bottom--padbox-03-calc-var-u-0-12-solid-444 |
| 20 | box-shadow | box | `0 0 0 calc(var(--u) * 2) #2b6cb0, 0 0 20px #d6336c` | 0.9925 | pass |  | box-shadow--box-05-0-0-0-calc-var-u-2-2b6cb0-0-0-20px-d |
| 21 | background-repeat | bgimg | `round` | 0.9938 | pass |  | background-repeat--bgimg-05-round |
| 22 | border-right | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9945 | pass |  | border-right--padbox-01-calc-var-u-0-12-solid-444 |
| 23 | margin | box | `calc(var(--u) * 3.2) 0 0 0` | 0.9950 | pass |  | margin--box-03-calc-var-u-3-2-0-0-0 |
| 24 | inset | abs | `calc(var(--u) * -0.35)` | 0.9957 | pass |  | inset--abs-04-calc-var-u-0-35 |
| 25 | font-size | text | `12px` | 0.9958 | pass |  | font-size--text-01-12px |
| 26 | align-content | grid | `space-evenly` | 0.9959 | pass |  | align-content--grid-04-space-evenly |
| 27 | border-top-left-radius | box | `40px` | 0.9962 | pass |  | border-top-left-radius--box-01-40px |
| 28 | padding | box | `calc(var(--u) * 3)` | 0.9964 | pass |  | padding--box-03-calc-var-u-3 |
| 29 | stroke-dasharray | svg | `0.1` | 0.9964 | pass |  | stroke-dasharray--svg-03-0-1 |
| 30 | mix-blend-mode | blend | `overlay` | 0.9969 | pass |  | mix-blend-mode--blend-01-overlay |
| 31 | font-family | text | `monospace` | 0.9970 | pass |  | font-family--text-03-monospace |
| 32 | font-family | text | `(host) font-family:monospace` | 0.9970 | pass |  | font-family--text-06-host-font-family-monospace |
| 33 | padding-bottom | box | `0.08em` | 0.9971 | pass |  | padding-bottom--box-02-0-08em |
| 34 | mix-blend-mode | blend | `difference` | 0.9974 | pass |  | mix-blend-mode--blend-04-difference |
| 35 | padding-top | box | `calc(var(--vh) * 0.06)` | 0.9975 | pass |  | padding-top--box-01-calc-var-vh-0-06 |
| 36 | bottom | abs | `13%` | 0.9975 | pass |  | bottom--abs-01-13 |
| 37 | grid-template-columns | grid | `auto auto auto` | 0.9977 | pass |  | grid-template-columns--grid-06-auto-auto-auto |
| 38 | justify-content | flex | `space-evenly` | 0.9977 | pass |  | justify-content--flex-05-space-evenly |
| 39 | justify-content | grid | `space-evenly` | 0.9977 | pass |  | justify-content--grid-04-space-evenly |
| 40 | stroke-dashoffset | svg | `0` | 0.9977 | pass |  | stroke-dashoffset--svg-01-0 |
| 41 | isolation | isolation | `auto` | 0.9978 | pass |  | isolation--isolation-02-auto |
| 42 | content | pseudo | `'\2192'` | 0.9978 | pass |  | content--pseudo-03-2192 |
| 43 | margin-left | box | `calc(var(--vw) * 0.08)` | 0.9978 | pass |  | margin-left--box-01-calc-var-vw-0-08 |
| 44 | gap | flex | `calc(50% - 30px)` | 0.9979 | pass |  | gap--flex-06-calc-50-30px |
| 45 | mix-blend-mode | blend | `screen` | 0.9980 | pass |  | mix-blend-mode--blend-03-screen |
| 46 | mix-blend-mode | blend | `multiply` | 0.9980 | pass |  | mix-blend-mode--blend-02-multiply |
| 47 | isolation | isolation | `isolate` | 0.9981 | pass |  | isolation--isolation-01-isolate |
| 48 | padding-bottom | box | `calc(var(--u) * 1.2)` | 0.9982 | pass |  | padding-bottom--box-01-calc-var-u-1-2 |
| 49 | margin-left | box | `0.07em` | 0.9983 | pass |  | margin-left--box-02-0-07em |
| 50 | gap | flex | `0.22em` | 0.9984 | pass |  | gap--flex-04-0-22em |
| 51 | margin-bottom | box | `calc(var(--u) * 1)` | 0.9984 | pass |  | margin-bottom--box-01-calc-var-u-1 |
| 52 | left | abs | `calc(var(--vw) * 0.08)` | 0.9984 | pass |  | left--abs-05-calc-var-vw-0-08 |
| 53 | justify-content | flex | `space-around` | 0.9985 | pass |  | justify-content--flex-04-space-around |
| 54 | mix-blend-mode | blend | `normal` | 0.9985 | pass |  | mix-blend-mode--blend-05-normal |
| 55 | inset | abs | `-6% -10%` | 0.9986 | pass |  | inset--abs-02-6-10 |
| 56 | text-decoration | text | `underline` | 0.9987 | pass |  | text-decoration--text-01-underline |
| 57 | font | text | `500 24px/34px 'Archivo'` | 0.9987 | pass |  | font--text-03-500-24px-34px-archivo |
| 58 | letter-spacing | text | `(host) letter-spacing:0.08em` | 0.9987 | pass |  | letter-spacing--text-07-host-letter-spacing-0-08em |
| 59 | font-size | text | `2rem` | 0.9987 | pass |  | font-size--text-05-2rem |
| 60 | text-decoration | text | `line-through` | 0.9988 | pass |  | text-decoration--text-02-line-through |
| 61 | font-size | text | `(host) font-size:28px` | 0.9988 | pass |  | font-size--text-07-host-font-size-28px |
| 62 | font-size | text | `1.5em` | 0.9989 | pass |  | font-size--text-02-1-5em |
| 63 | font-size | text | `150%` | 0.9989 | pass |  | font-size--text-04-150 |
| 64 | font-size | text | `calc(50% + 1em)` | 0.9989 | pass |  | font-size--text-06-calc-50-1em |
| 65 | text-decoration | text | `underline #d6336c` | 0.9990 | pass |  | text-decoration--text-03-underline-d6336c |
| 66 | grid-template-columns | grid | `calc(var(--u) * 34) 1fr` | 0.9990 | pass |  | grid-template-columns--grid-04-calc-var-u-34-1fr |
| 67 | font | text | `400 1.2em 'Archivo'` | 0.9990 | pass |  | font--text-05-400-1-2em-archivo |
| 68 | letter-spacing | text | `calc(var(--u) * -0.5)` | 0.9991 | pass |  | letter-spacing--text-06-calc-var-u-0-5 |
| 69 | letter-spacing | text | `-0.02em` | 0.9991 | pass |  | letter-spacing--text-01-0-02em |
| 70 | left | abs | `38%` | 0.9991 | pass |  | left--abs-01-38 |
| 71 | filter | box | `blur(4px)` | 0.9992 | pass |  | filter--box-01-blur-4px |
| 72 | font-weight | text | `800` | 0.9992 | pass |  | font-weight--text-04-800 |
| 73 | font-weight | text | `(host) font-weight:800` | 0.9992 | pass |  | font-weight--text-07-host-font-weight-800 |
| 74 | stroke-dashoffset | svg | `1` | 0.9992 | pass |  | stroke-dashoffset--svg-03-1 |
| 75 | vertical-align | inline | `10px` | 0.9992 | pass |  | vertical-align--inline-06-10px |
| 76 | background-image | box | `linear-gradient(0deg, rgba(0,0,0,0.5), transparent), linear-gradient(90deg, #f59f00, #d6336c)` | 0.9993 | pass |  | background-image--box-05-linear-gradient-0deg-rgba-0-0-0-0-5 |
| 77 | white-space | text | `nowrap` | 0.9993 | pass |  | white-space--text-01-nowrap |
| 78 | white-space | text | `(host) white-space:nowrap` | 0.9993 | pass |  | white-space--text-05-host-white-space-nowrap |
| 79 | overflow | overflow | `overflow:hidden;border-radius:30px` | 0.9993 | pass |  | overflow--overflow-05-overflow-hidden-border-radius-30px |
| 80 | text-transform | text | `lowercase` | 0.9993 | pass |  | text-transform--text-02-lowercase |
| 81 | letter-spacing | text | `-0.06em` | 0.9993 | pass |  | letter-spacing--text-02-0-06em |
| 82 | box-shadow | box | `0 10px 20px rgba(0,0,0,0.35)` | 0.9993 | pass |  | box-shadow--box-02-0-10px-20px-rgba-0-0-0-0-35 |
| 83 | vertical-align | inline | `baseline` | 0.9994 | pass |  | vertical-align--inline-04-baseline |
| 84 | vertical-align | inline | `middle` | 0.9994 | pass |  | vertical-align--inline-05-middle |
| 85 | vertical-align | inline | `calc(var(--u) * -0.9)` | 0.9994 | pass |  | vertical-align--inline-01-calc-var-u-0-9 |
| 86 | vertical-align | inline | `-0.17em` | 0.9994 | pass |  | vertical-align--inline-02-0-17em |
| 87 | vertical-align | inline | `top` | 0.9994 | pass |  | vertical-align--inline-03-top |
| 88 | word-spacing | text | `0.14em` | 0.9994 | pass |  | word-spacing--text-01-0-14em |
| 89 | text-align | text | `right` | 0.9994 | pass |  | text-align--text-02-right |
| 90 | text-align | text | `center` | 0.9994 | pass |  | text-align--text-01-center |
| 91 | text-align | text | `(host) text-align:center` | 0.9994 | pass |  | text-align--text-05-host-text-align-center |
| 92 | text-align | text | `justify` | 0.9994 | pass |  | text-align--text-04-justify |
| 93 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4)) blur(1px)` | 0.9994 | pass |  | filter--box-04-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 94 | background | box | `radial-gradient(90% 80% at 50% 45%, #2a2729 0%, #0b0d10 100%)` | 0.9994 | pass |  | background--box-04-radial-gradient-90-80-at-50-45-2a272 |
| 95 | border-radius | box | `50%` | 0.9995 | pass |  | border-radius--box-01-50 |
| 96 | font-weight | text | `100` | 0.9995 | pass |  | font-weight--text-01-100 |
| 97 | font-style | text | `italic` | 0.9995 | pass |  | font-style--text-02-italic |
| 98 | font-style | text | `oblique` | 0.9995 | pass |  | font-style--text-03-oblique |
| 99 | font-style | text | `(host) font-style:italic` | 0.9995 | pass |  | font-style--text-04-host-font-style-italic |
| 100 | text-transform | text | `capitalize` | 0.9995 | pass |  | text-transform--text-03-capitalize |
| 101 | filter | box | `blur(calc(var(--u) * 2))` | 0.9995 | pass |  | filter--box-03-blur-calc-var-u-2 |
| 102 | letter-spacing | text | `3px` | 0.9995 | pass |  | letter-spacing--text-04-3px |
| 103 | text-transform | text | `uppercase` | 0.9995 | pass |  | text-transform--text-01-uppercase |
| 104 | text-transform | text | `(host) text-transform:uppercase` | 0.9995 | pass |  | text-transform--text-05-host-text-transform-uppercase |
| 105 | background-image | box | `linear-gradient(90deg, #f59f00 0%, #1971c2 100%)` | 0.9995 | pass |  | background-image--box-01-linear-gradient-90deg-f59f00-0-1971c |
| 106 | letter-spacing | text | `0.1em` | 0.9995 | pass |  | letter-spacing--text-03-0-1em |
| 107 | background | box | `linear-gradient(135deg, #f59f00, #1971c2)` | 0.9995 | pass |  | background--box-02-linear-gradient-135deg-f59f00-1971c2 |
| 108 | white-space | text | `pre-wrap` | 0.9995 | pass |  | white-space--text-04-pre-wrap |
| 109 | box-shadow | box | `var(--shadow)` | 0.9995 | pass |  | box-shadow--box-06-var-shadow |
| 110 | left | abs | `-12%` | 0.9995 | pass |  | left--abs-03-12 |
| 111 | word-spacing | text | `10px` | 0.9995 | pass |  | word-spacing--text-02-10px |
| 112 | word-spacing | text | `(host) word-spacing:12px` | 0.9995 | pass |  | word-spacing--text-05-host-word-spacing-12px |
| 113 | line-height | text | `30px` | 0.9996 | pass |  | line-height--text-04-30px |
| 114 | line-height | text | `150%` | 0.9996 | pass |  | line-height--text-05-150 |
| 115 | line-height | text | `(host) line-height:1.8` | 0.9996 | pass |  | line-height--text-07-host-line-height-1-8 |
| 116 | line-height | text | `calc(var(--u) * 14)` | 0.9996 | pass |  | line-height--text-06-calc-var-u-14 |
| 117 | font-family | text | `'Archivo', sans-serif` | 0.9996 | pass |  | font-family--text-01-archivo-sans-serif |
| 118 | font-family | text | `'Archivo'` | 0.9996 | pass |  | font-family--text-05-archivo |
| 119 | font-feature-settings | text | `'liga' 0` | 0.9996 | pass |  | font-feature-settings--text-02-liga-0 |
| 120 | font-feature-settings | text | `'smcp' 1` | 0.9996 | pass |  | font-feature-settings--text-03-smcp-1 |
| 121 | font-feature-settings | text | `normal` | 0.9996 | pass |  | font-feature-settings--text-04-normal |
| 122 | font-optical-sizing | text | `auto` | 0.9996 | pass |  | font-optical-sizing--text-01-auto |
| 123 | font-stretch | text | `75%` | 0.9996 | pass |  | font-stretch--text-01-75 |
| 124 | font-stretch | text | `125%` | 0.9996 | pass |  | font-stretch--text-02-125 |
| 125 | font-stretch | text | `condensed` | 0.9996 | pass |  | font-stretch--text-03-condensed |
| 126 | font-style | text | `normal` | 0.9996 | pass |  | font-style--text-01-normal |
| 127 | font-variant-numeric | text | `normal` | 0.9996 | pass |  | font-variant-numeric--text-02-normal |
| 128 | font-variant-numeric | text | `oldstyle-nums` | 0.9996 | pass |  | font-variant-numeric--text-03-oldstyle-nums |
| 129 | font-weight | text | `400` | 0.9996 | pass |  | font-weight--text-02-400 |
| 130 | letter-spacing | text | `normal` | 0.9996 | pass |  | letter-spacing--text-05-normal |
| 131 | text-align | text | `left` | 0.9996 | pass |  | text-align--text-03-left |
| 132 | text-transform | text | `none` | 0.9996 | pass |  | text-transform--text-04-none |
| 133 | white-space | text | `normal` | 0.9996 | pass |  | white-space--text-03-normal |
| 134 | word-spacing | text | `normal` | 0.9996 | pass |  | word-spacing--text-04-normal |
| 135 | background-image | box | `radial-gradient(circle at 30% 40%, #fff, #2b6cb0)` | 0.9996 | pass |  | background-image--box-03-radial-gradient-circle-at-30-40-fff |
| 136 | line-height | text | `1.1` | 0.9996 | pass |  | line-height--text-01-1-1 |
| 137 | font-feature-settings | text | `'tnum' 1` | 0.9996 | pass |  | font-feature-settings--text-01-tnum-1 |
| 138 | font-variant-numeric | text | `tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-01-tabular-nums |
| 139 | font-variant-numeric | text | `(host) font-variant-numeric:tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-04-host-font-variant-numeric-tabular-nu |
| 140 | line-height | text | `1` | 0.9996 | pass |  | line-height--text-03-1 |
| 141 | word-spacing | text | `-3px` | 0.9996 | pass |  | word-spacing--text-03-3px |
| 142 | color | text | `hsl(150 60% 30%)` | 0.9996 | pass |  | color--text-05-hsl-150-60-30 |
| 143 | line-height | text | `0.85` | 0.9996 | pass |  | line-height--text-02-0-85 |
| 144 | color | text | `rgba(0, 0, 0, 0.5)` | 0.9996 | pass |  | color--text-04-rgba-0-0-0-0-5 |
| 145 | font-weight | text | `900` | 0.9996 | pass |  | font-weight--text-05-900 |
| 146 | color | text | `rgb(43 108 176)` | 0.9996 | pass |  | color--text-02-rgb-43-108-176 |
| 147 | color | text | `(host) color:#2b6cb0` | 0.9996 | pass |  | color--text-06-host-color-2b6cb0 |
| 148 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4))` | 0.9996 | pass |  | filter--box-02-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 149 | border-radius | box | `(host) border-radius:40px inherit` | 0.9996 | pass |  | border-radius--box-07-host-border-radius-40px-inherit |
| 150 | stroke-linecap | svg | `square` | 0.9996 | pass |  | stroke-linecap--svg-03-square |
| 151 | margin-right | inlinebox | `calc(var(--u) * -1)` | 0.9996 | pass |  | margin-right--inlinebox-01-calc-var-u-1 |
| 152 | list-style | list | `disc` | 0.9996 | pass |  | list-style--list-02-disc |
| 153 | font | text | `italic 800 18px 'Archivo'` | 0.9997 | pass |  | font--text-04-italic-800-18px-archivo |
| 154 | color | text | `#d6336c` | 0.9997 | pass |  | color--text-01-d6336c |
| 155 | color | text | `var(--c)` | 0.9997 | pass |  | color--text-03-var-c |
| 156 | content | pseudo | `'Ag'` | 0.9997 | pass |  | content--pseudo-02-ag |
| 157 | transform-origin | origin | `50% 50%` | 0.9997 | pass |  | transform-origin--origin-02-50-50 |
| 158 | font | text | `400 calc(var(--u) * 6) 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-02-400-calc-var-u-6-archivo-sans-serif |
| 159 | stroke-linecap | svg | `round` | 0.9997 | pass |  | stroke-linecap--svg-01-round |
| 160 | stroke-linecap | svg | `(host) stroke-linecap:round` | 0.9997 | pass |  | stroke-linecap--svg-04-host-stroke-linecap-round |
| 161 | white-space | text | `pre` | 0.9997 | pass |  | white-space--text-02-pre |
| 162 | font-weight | text | `700` | 0.9997 | pass |  | font-weight--text-03-700 |
| 163 | font-weight | text | `bold` | 0.9997 | pass |  | font-weight--text-06-bold |
| 164 | font | text | `700 20px/1 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-01-700-20px-1-archivo-sans-serif |
| 165 | transform | svgorigin | `translate(20px, 10px)` | 0.9997 | pass |  | transform--svgorigin-03-translate-20px-10px |
| 166 | stroke | svg | `(host) stroke:#2f9e44` | 0.9997 | pass |  | stroke--svg-06-host-stroke-2f9e44 |
| 167 | transform | svgorigin | `scale(0.6)` | 0.9998 | pass |  | transform--svgorigin-02-scale-0-6 |
| 168 | transform-origin | origin | `50% 70%` | 0.9998 | pass |  | transform-origin--origin-05-50-70 |
| 169 | box-shadow | box | `inset 0 8px 16px rgba(0,0,0,0.3)` | 0.9998 | pass |  | box-shadow--box-04-inset-0-8px-16px-rgba-0-0-0-0-3 |
| 170 | stroke | svg | `#2b6cb0` | 0.9998 | pass |  | stroke--svg-01-2b6cb0 |
| 171 | stroke | svg | `currentColor` | 0.9998 | pass |  | stroke--svg-02-currentcolor |
| 172 | stroke-width | svg | `(host) stroke-width:22px` | 0.9998 | pass |  | stroke-width--svg-06-host-stroke-width-22px |
| 173 | clip-path | box | `circle(30px at 50% 50%)` | 0.9998 | pass |  | clip-path--box-02-circle-30px-at-50-50 |
| 174 | list-style | list | `decimal` | 0.9998 | pass |  | list-style--list-04-decimal |
| 175 | rotate | box | `var(--r, 20deg)` | 0.9998 | pass |  | rotate--box-03-var-r-20deg |
| 176 | fill | svg | `none` | 0.9998 | pass |  | fill--svg-01-none |
| 177 | opacity | svg | `1` | 0.9998 | pass |  | opacity--svg-03-1 |
| 178 | stroke | svg | `var(--c)` | 0.9998 | pass |  | stroke--svg-04-var-c |
| 179 | stroke-dasharray | svg | `1` | 0.9998 | pass |  | stroke-dasharray--svg-01-1 |
| 180 | stroke-dasharray | svg | `none` | 0.9998 | pass |  | stroke-dasharray--svg-04-none |
| 181 | stroke-linecap | svg | `butt` | 0.9998 | pass |  | stroke-linecap--svg-02-butt |
| 182 | stroke-linejoin | svg | `miter` | 0.9998 | pass |  | stroke-linejoin--svg-02-miter |
| 183 | border-radius | box | `12px` | 0.9998 | pass |  | border-radius--box-02-12px |
| 184 | clip-path | box | `inset(0 round 12px)` | 0.9998 | pass |  | clip-path--box-06-inset-0-round-12px |
| 185 | mask-image | maskbox | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.9998 | pass |  | mask-image--maskbox-01-linear-gradient-to-top-000-50-transp |
| 186 | transform | box | `rotate(15deg)` | 0.9998 | pass |  | transform--box-02-rotate-15deg |
| 187 | fill | svg | `#2b6cb0` | 0.9998 | pass |  | fill--svg-02-2b6cb0 |
| 188 | fill | svg | `currentColor` | 0.9998 | pass |  | fill--svg-04-currentcolor |
| 189 | stroke-width | svg | `3.2` | 0.9998 | pass |  | stroke-width--svg-02-3-2 |
| 190 | fill | svg | `(host) fill:#f59f00` | 0.9998 | pass |  | fill--svg-05-host-fill-f59f00 |
| 191 | stroke-width | svg | `24` | 0.9998 | pass |  | stroke-width--svg-03-24 |
| 192 | background | box | `radial-gradient(120% 90% at 50% 0%, #ffffff 0%, #d6336c 60%)` | 0.9998 | pass |  | background--box-03-radial-gradient-120-90-at-50-0-fffff |
| 193 | border-radius | box | `10px / 30px` | 0.9998 | pass |  | border-radius--box-05-10px-30px |
| 194 | rotate | box | `30deg` | 0.9998 | pass |  | rotate--box-02-30deg |
| 195 | stroke-width | svg | `0.5em` | 0.9998 | pass |  | stroke-width--svg-05-0-5em |
| 196 | stroke-linejoin | svg | `bevel` | 0.9998 | pass |  | stroke-linejoin--svg-03-bevel |
| 197 | stroke-linejoin | svg | `(host) stroke-linejoin:bevel` | 0.9998 | pass |  | stroke-linejoin--svg-04-host-stroke-linejoin-bevel |
| 198 | fill | svg | `var(--c)` | 0.9998 | pass |  | fill--svg-03-var-c |
| 199 | mask-image | maskbox | `radial-gradient(circle, #000 40%, transparent 41%)` | 0.9998 | pass |  | mask-image--maskbox-03-radial-gradient-circle-000-40-transp |
| 200 | stroke-linejoin | svg | `round` | 0.9998 | pass |  | stroke-linejoin--svg-01-round |
| 201 | transform-origin | origin | `left` | 0.9998 | pass |  | transform-origin--origin-03-left |
| 202 | transform-origin | origin | `left center` | 0.9998 | pass |  | transform-origin--origin-04-left-center |
| 203 | stroke-width | svg | `2.2` | 0.9998 | pass |  | stroke-width--svg-01-2-2 |
| 204 | stroke-width | svg | `2px` | 0.9999 | pass |  | stroke-width--svg-04-2px |
| 205 | opacity | svg | `0.5` | 0.9999 | pass |  | opacity--svg-01-0-5 |
| 206 | padding | box | `0 calc(var(--u) * 3.4) 0 calc(var(--u) * 4.4)` | 0.9999 | pass |  | padding--box-04-0-calc-var-u-3-4-0-calc-var-u-4-4 |
| 207 | transform-origin | origin | `50px 50px` | 0.9999 | pass |  | transform-origin--origin-01-50px-50px |
| 208 | transform-origin | origin | `100% 0` | 0.9999 | pass |  | transform-origin--origin-06-100-0 |
| 209 | stroke-dasharray | svg | `0.5 0.25` | 0.9999 | pass |  | stroke-dasharray--svg-02-0-5-0-25 |
| 210 | border-top-left-radius | box | `50%` | 0.9999 | pass |  | border-top-left-radius--box-02-50 |
| 211 | mask-repeat | maskbox | `repeat` | 0.9999 | pass |  | mask-repeat--maskbox-02-repeat |
| 212 | mask-repeat | maskbox | `repeat-x` | 0.9999 | pass |  | mask-repeat--maskbox-03-repeat-x |
| 213 | list-style | list | `none` | 0.9999 | pass |  | list-style--list-01-none |
| 214 | list-style | list | `square` | 0.9999 | pass |  | list-style--list-03-square |
| 215 | rotate | box | `0.1turn` | 0.9999 | pass |  | rotate--box-04-0-1turn |
| 216 | border-radius | box | `30px 0 30px 0` | 0.9999 | pass |  | border-radius--box-04-30px-0-30px-0 |
| 217 | stroke-dashoffset | svg | `-0.3` | 0.9999 | pass |  | stroke-dashoffset--svg-04-0-3 |
| 218 | stroke | svg | `#ffffff` | 0.9999 | pass |  | stroke--svg-03-ffffff |
| 219 | mask-image | maskbox | `linear-gradient(90deg, #000 45%, transparent 55%)` | 0.9999 | pass |  | mask-image--maskbox-02-linear-gradient-90deg-000-45-transpa |
| 220 | mask-size | maskbox | `100% 300%` | 0.9999 | pass |  | mask-size--maskbox-01-100-300 |
| 221 | mask-size | maskbox | `cover` | 0.9999 | pass |  | mask-size--maskbox-04-cover |
| 222 | border-radius | box | `calc(var(--u) * 2.2)` | 0.9999 | pass |  | border-radius--box-03-calc-var-u-2-2 |
| 223 | stroke-dashoffset | svg | `0.25` | 0.9999 | pass |  | stroke-dashoffset--svg-02-0-25 |
| 224 | content | pseudo | `attr(data-x)` | 0.9999 | pass |  | content--pseudo-04-attr-data-x |
| 225 | clip-path | box | `inset(-0.1em -0.5em 66% -0.5em)` | 0.9999 | pass |  | clip-path--box-03-inset-0-1em-0-5em-66-0-5em |
| 226 | transform | box | `translate(-50%, -50%) rotate(10deg)` | 0.9999 | pass |  | transform--box-06-translate-50-50-rotate-10deg |
| 227 | transform | box | `matrix(1, 0.2, -0.2, 1, 10, 5)` | 0.9999 | pass |  | transform--box-07-matrix-1-0-2-0-2-1-10-5 |
| 228 | opacity | box | `(host) opacity:0.5` | 0.9999 | pass |  | opacity--box-06-host-opacity-0-5 |
| 229 | clip-path | box | `polygon(50% 0, 100% 100%, 0 100%)` | 0.9999 | pass |  | clip-path--box-05-polygon-50-0-100-100-0-100 |
| 230 | mask-position | maskbox | `0 0%` | 0.9999 | pass |  | mask-position--maskbox-01-0-0 |
| 231 | mask-position | maskbox | `20px 0` | 0.9999 | pass |  | mask-position--maskbox-04-20px-0 |
| 232 | mask-size | maskbox | `50% 100%` | 0.9999 | pass |  | mask-size--maskbox-03-50-100 |
| 233 | mask-position | maskbox | `100% 0` | 0.9999 | pass |  | mask-position--maskbox-02-100-0 |
| 234 | mask-position | maskbox | `50% 0` | 0.9999 | pass |  | mask-position--maskbox-03-50-0 |
| 235 | border-top-left-radius | box | `calc(var(--u) * 14)` | 1.0000 | pass |  | border-top-left-radius--box-03-calc-var-u-14 |
| 236 | background-image | box | `linear-gradient(to top, #000 50%, transparent 72%)` | 1.0000 | pass |  | background-image--box-02-linear-gradient-to-top-000-50-transp |
| 237 | box-shadow | box | `0 0 0 1px rgba(18,35,43,0.08), 0 3px 3px -1.5px rgba(0,0,0,0.2)` | 1.0000 | pass |  | box-shadow--box-01-0-0-0-1px-rgba-18-35-43-0-08-0-3px-3 |
| 238 | transform | box | `skewX(-12deg)` | 1.0000 | pass |  | transform--box-05-skewx-12deg |
| 239 | opacity | box | `0.08` | 1.0000 | pass |  | opacity--box-01-0-08 |
| 240 | mask-repeat | maskbox | `no-repeat` | 1.0000 | pass |  | mask-repeat--maskbox-01-no-repeat |
| 241 | border-top-left-radius | box | `30px 10px` | 1.0000 | pass |  | border-top-left-radius--box-04-30px-10px |
| 242 | border-color | padbox | `rgba(0,0,0,0.3)` | 1.0000 | pass |  | border-color--padbox-04-rgba-0-0-0-0-3 |
| 243 | border | padbox | `1px solid rgba(20, 25, 27, 0.08)` | 1.0000 | pass |  | border--padbox-04-1px-solid-rgba-20-25-27-0-08 |
| 244 | border-bottom | padbox | `1px solid rgba(20, 25, 27, 0.07)` | 1.0000 | pass |  | border-bottom--padbox-01-1px-solid-rgba-20-25-27-0-07 |
| 245 | border-color | padbox | `#2b6cb0 #d6336c #2f9e44 #f59f00` | 1.0000 | pass |  | border-color--padbox-05-2b6cb0-d6336c-2f9e44-f59f00 |
| 246 | opacity | box | `0.5` | 1.0000 | pass |  | opacity--box-02-0-5 |
| 247 | border-color | padbox | `#2b6cb0 #d6336c` | 1.0000 | pass |  | border-color--padbox-02-2b6cb0-d6336c |
| 248 | border-bottom | padbox | `8px solid #2b6cb0` | 1.0000 | pass |  | border-bottom--padbox-02-8px-solid-2b6cb0 |
| 249 | border-right | padbox | `8px solid #2b6cb0` | 1.0000 | pass |  | border-right--padbox-03-8px-solid-2b6cb0 |
| 250 | border-top | padbox | `8px solid #2b6cb0` | 1.0000 | pass |  | border-top--padbox-02-8px-solid-2b6cb0 |
| 251 | transform | box | `scale(1.3)` | 1.0000 | pass |  | transform--box-03-scale-1-3 |
| 252 | border | padbox | `6px dashed #2b6cb0` | 1.0000 | pass |  | border--padbox-03-6px-dashed-2b6cb0 |
| 253 | scale | box | `0.5 1.5` | 1.0000 | pass |  | scale--box-03-0-5-1-5 |
| 254 | align-content | flex | `space-between` | 1.0000 | pass |  | align-content--flex-01-space-between |
| 255 | align-content | flex | `end` | 1.0000 | pass |  | align-content--flex-02-end |
| 256 | align-content | flex | `center` | 1.0000 | pass |  | align-content--flex-03-center |
| 257 | align-content | flex | `stretch` | 1.0000 | pass |  | align-content--flex-04-stretch |
| 258 | align-content | grid | `center` | 1.0000 | pass |  | align-content--grid-01-center |
| 259 | align-content | grid | `end` | 1.0000 | pass |  | align-content--grid-02-end |
| 260 | align-content | grid | `space-between` | 1.0000 | pass |  | align-content--grid-03-space-between |
| 261 | align-items | flex | `center` | 1.0000 | pass |  | align-items--flex-01-center |
| 262 | align-items | flex | `baseline` | 1.0000 | pass |  | align-items--flex-02-baseline |
| 263 | align-items | flex | `flex-start` | 1.0000 | pass |  | align-items--flex-03-flex-start |
| 264 | align-items | flex | `flex-end` | 1.0000 | pass |  | align-items--flex-04-flex-end |
| 265 | align-items | flex | `stretch` | 1.0000 | pass |  | align-items--flex-05-stretch |
| 266 | align-items | grid | `center` | 1.0000 | pass |  | align-items--grid-01-center |
| 267 | align-items | grid | `start` | 1.0000 | pass |  | align-items--grid-02-start |
| 268 | align-items | grid | `end` | 1.0000 | pass |  | align-items--grid-03-end |
| 269 | align-items | grid | `stretch` | 1.0000 | pass |  | align-items--grid-04-stretch |
| 270 | align-self | flexitem | `center` | 1.0000 | pass |  | align-self--flexitem-01-center |
| 271 | align-self | flexitem | `flex-end` | 1.0000 | pass |  | align-self--flexitem-02-flex-end |
| 272 | align-self | flexitem | `stretch` | 1.0000 | pass |  | align-self--flexitem-03-stretch |
| 273 | align-self | flexitem | `baseline` | 1.0000 | pass |  | align-self--flexitem-04-baseline |
| 274 | background | box | `#0b0d10` | 1.0000 | pass |  | background--box-01-0b0d10 |
| 275 | background | box | `var(--c)` | 1.0000 | pass |  | background--box-05-var-c |
| 276 | background | box | `rgba(214, 51, 108, 0.5)` | 1.0000 | pass |  | background--box-06-rgba-214-51-108-0-5 |
| 277 | background-color | box | `#2b6cb0` | 1.0000 | pass |  | background-color--box-01-2b6cb0 |
| 278 | background-color | box | `rgb(43 108 176 / 50%)` | 1.0000 | pass |  | background-color--box-02-rgb-43-108-176-50 |
| 279 | background-color | box | `var(--c)` | 1.0000 | pass |  | background-color--box-03-var-c |
| 280 | background-color | box | `hsl(150 60% 40%)` | 1.0000 | pass |  | background-color--box-04-hsl-150-60-40 |
| 281 | background-color | box | `transparent` | 1.0000 | pass |  | background-color--box-05-transparent |
| 282 | background-image | box | `$CHECK` | 1.0000 | pass |  | background-image--box-04-check |
| 283 | background-position | bgimg | `0 0` | 1.0000 | pass |  | background-position--bgimg-01-0-0 |
| 284 | background-position | bgimg | `center` | 1.0000 | pass |  | background-position--bgimg-02-center |
| 285 | background-position | bgimg | `100% 100%` | 1.0000 | pass |  | background-position--bgimg-03-100-100 |
| 286 | background-position | bgimg | `10px 20px` | 1.0000 | pass |  | background-position--bgimg-04-10px-20px |
| 287 | background-position | bgimg | `calc(100% - 10px) 50%` | 1.0000 | pass |  | background-position--bgimg-05-calc-100-10px-50 |
| 288 | background-repeat | bgimg | `no-repeat` | 1.0000 | pass |  | background-repeat--bgimg-01-no-repeat |
| 289 | background-repeat | bgimg | `repeat-x` | 1.0000 | pass |  | background-repeat--bgimg-02-repeat-x |
| 290 | background-repeat | bgimg | `repeat-y` | 1.0000 | pass |  | background-repeat--bgimg-03-repeat-y |
| 291 | background-size | bgimg | `20px 20px` | 1.0000 | pass |  | background-size--bgimg-01-20px-20px |
| 292 | background-size | bgimg | `256px 256px` | 1.0000 | pass |  | background-size--bgimg-02-256px-256px |
| 293 | background-size | bgimg | `50%` | 1.0000 | pass |  | background-size--bgimg-03-50 |
| 294 | background-size | bgimg | `cover` | 1.0000 | pass |  | background-size--bgimg-04-cover |
| 295 | background-size | bgimg | `contain` | 1.0000 | pass |  | background-size--bgimg-05-contain |
| 296 | background-size | bgimg | `100% 50%` | 1.0000 | pass |  | background-size--bgimg-06-100-50 |
| 297 | border | padbox | `2px solid #b8c2c4` | 1.0000 | pass |  | border--padbox-02-2px-solid-b8c2c4 |
| 298 | border | padbox | `none` | 1.0000 | pass |  | border--padbox-05-none |
| 299 | border | padbox | `4px double #d6336c` | 1.0000 | pass |  | border--padbox-06-4px-double-d6336c |
| 300 | border | padbox | `3px dotted #222` | 1.0000 | pass |  | border--padbox-07-3px-dotted-222 |
| 301 | border-bottom | padbox | `none` | 1.0000 | pass |  | border-bottom--padbox-04-none |
| 302 | border-color | padbox | `#2b6cb0` | 1.0000 | pass |  | border-color--padbox-01-2b6cb0 |
| 303 | border-color | padbox | `var(--c)` | 1.0000 | pass |  | border-color--padbox-03-var-c |
| 304 | border-radius | box | `0` | 1.0000 | pass |  | border-radius--box-06-0 |
| 305 | border-right | padbox | `1px solid #444` | 1.0000 | pass |  | border-right--padbox-02-1px-solid-444 |
| 306 | border-right | padbox | `none` | 1.0000 | pass |  | border-right--padbox-04-none |
| 307 | border-top | padbox | `none` | 1.0000 | pass |  | border-top--padbox-03-none |
| 308 | border-top-width | padbox | `0` | 1.0000 | pass |  | border-top-width--padbox-01-0 |
| 309 | border-top-width | padbox | `12px` | 1.0000 | pass |  | border-top-width--padbox-02-12px |
| 310 | border-top-width | padbox | `1em` | 1.0000 | pass |  | border-top-width--padbox-03-1em |
| 311 | bottom | abs | `calc(100% - 100px)` | 1.0000 | pass |  | bottom--abs-02-calc-100-100px |
| 312 | bottom | abs | `-40%` | 1.0000 | pass |  | bottom--abs-03-40 |
| 313 | bottom | abs | `calc(50% + 1em)` | 1.0000 | pass |  | bottom--abs-04-calc-50-1em |
| 314 | bottom | abs | `calc(var(--vh) * 8)` | 1.0000 | pass |  | bottom--abs-05-calc-var-vh-8 |
| 315 | bottom | abs | `0` | 1.0000 | pass |  | bottom--abs-06-0 |
| 316 | box-shadow | box | `inset 0 0 0 6px #2b6cb0` | 1.0000 | pass |  | box-shadow--box-03-inset-0-0-0-6px-2b6cb0 |
| 317 | box-shadow | box | `none` | 1.0000 | pass |  | box-shadow--box-07-none |
| 318 | box-sizing | padbox | `border-box` | 1.0000 | pass |  | box-sizing--padbox-01-border-box |
| 319 | box-sizing | padbox | `content-box` | 1.0000 | pass |  | box-sizing--padbox-02-content-box |
| 320 | clip-path | box | `inset(10% 20% 30% 5%)` | 1.0000 | pass |  | clip-path--box-01-inset-10-20-30-5 |
| 321 | clip-path | box | `circle(0 at 50% 50%)` | 1.0000 | pass |  | clip-path--box-04-circle-0-at-50-50 |
| 322 | clip-path | box | `inset(100% 0 0 0)` | 1.0000 | pass |  | clip-path--box-07-inset-100-0-0-0 |
| 323 | column-gap | flex | `10px` | 1.0000 | pass |  | column-gap--flex-01-10px |
| 324 | column-gap | flex | `calc(var(--vh) * 4)` | 1.0000 | pass |  | column-gap--flex-02-calc-var-vh-4 |
| 325 | column-gap | flex | `1em` | 1.0000 | pass |  | column-gap--flex-03-1em |
| 326 | column-gap | flex | `5%` | 1.0000 | pass |  | column-gap--flex-04-5 |
| 327 | content | pseudo | `''` | 1.0000 | pass |  | content--pseudo-01-v |
| 328 | display | box | `block` | 1.0000 | pass |  | display--box-01-block |
| 329 | display | box | `inline-block` | 1.0000 | pass |  | display--box-02-inline-block |
| 330 | display | box | `flex` | 1.0000 | pass |  | display--box-03-flex |
| 331 | display | box | `grid` | 1.0000 | pass |  | display--box-04-grid |
| 332 | display | box | `none` | 1.0000 | pass |  | display--box-05-none |
| 333 | display | box | `inline-grid` | 1.0000 | pass |  | display--box-06-inline-grid |
| 334 | display | box | `inline` | 1.0000 | pass |  | display--box-07-inline |
| 335 | filter | box | `brightness(1.4)` | 1.0000 | pass |  | filter--box-05-brightness-1-4 |
| 336 | filter | box | `grayscale(1)` | 1.0000 | pass |  | filter--box-06-grayscale-1 |
| 337 | filter | box | `none` | 1.0000 | pass |  | filter--box-07-none |
| 338 | flex | flexitem | `none` | 1.0000 | pass |  | flex--flexitem-01-none |
| 339 | flex | flexitem | `1` | 1.0000 | pass |  | flex--flexitem-02-1 |
| 340 | flex | flexitem | `0 0 80px` | 1.0000 | pass |  | flex--flexitem-03-0-0-80px |
| 341 | flex | flexitem | `2 1 auto` | 1.0000 | pass |  | flex--flexitem-04-2-1-auto |
| 342 | flex | flexitem | `1 1 0` | 1.0000 | pass |  | flex--flexitem-05-1-1-0 |
| 343 | flex | flexitem | `1 0 calc(50% - 20px)` | 1.0000 | pass |  | flex--flexitem-06-1-0-calc-50-20px |
| 344 | flex-basis | flexitem | `100px` | 1.0000 | pass |  | flex-basis--flexitem-01-100px |
| 345 | flex-basis | flexitem | `50%` | 1.0000 | pass |  | flex-basis--flexitem-02-50 |
| 346 | flex-basis | flexitem | `calc(100% - 140px)` | 1.0000 | pass |  | flex-basis--flexitem-03-calc-100-140px |
| 347 | flex-basis | flexitem | `auto` | 1.0000 | pass |  | flex-basis--flexitem-04-auto |
| 348 | flex-direction | flex | `column` | 1.0000 | pass |  | flex-direction--flex-01-column |
| 349 | flex-direction | flex | `row-reverse` | 1.0000 | pass |  | flex-direction--flex-02-row-reverse |
| 350 | flex-direction | flex | `column-reverse` | 1.0000 | pass |  | flex-direction--flex-03-column-reverse |
| 351 | flex-direction | flex | `row` | 1.0000 | pass |  | flex-direction--flex-04-row |
| 352 | flex-grow | flexitem | `1` | 1.0000 | pass |  | flex-grow--flexitem-01-1 |
| 353 | flex-grow | flexitem | `3` | 1.0000 | pass |  | flex-grow--flexitem-02-3 |
| 354 | flex-grow | flexitem | `0` | 1.0000 | pass |  | flex-grow--flexitem-03-0 |
| 355 | flex-wrap | flex | `wrap` | 1.0000 | pass |  | flex-wrap--flex-01-wrap |
| 356 | flex-wrap | flex | `nowrap` | 1.0000 | pass |  | flex-wrap--flex-02-nowrap |
| 357 | flex-wrap | flex | `wrap-reverse` | 1.0000 | pass |  | flex-wrap--flex-03-wrap-reverse |
| 358 | font-size | text | `calc(var(--vh) * 10)` | 1.0000 | pass |  | font-size--text-03-calc-var-vh-10 |
| 359 | gap | flex | `0` | 1.0000 | pass |  | gap--flex-01-0 |
| 360 | gap | flex | `10px` | 1.0000 | pass |  | gap--flex-02-10px |
| 361 | gap | flex | `calc(var(--vw) * 5)` | 1.0000 | pass |  | gap--flex-03-calc-var-vw-5 |
| 362 | gap | flex | `5px 20px` | 1.0000 | pass |  | gap--flex-05-5px-20px |
| 363 | gap | grid | `0` | 1.0000 | pass |  | gap--grid-01-0 |
| 364 | gap | grid | `10px` | 1.0000 | pass |  | gap--grid-02-10px |
| 365 | gap | grid | `calc(var(--vw) * 3)` | 1.0000 | pass |  | gap--grid-03-calc-var-vw-3 |
| 366 | gap | grid | `0.5em` | 1.0000 | pass |  | gap--grid-04-0-5em |
| 367 | gap | grid | `4px 16px` | 1.0000 | pass |  | gap--grid-05-4px-16px |
| 368 | grid-area | griditem | `1 / 1` | 1.0000 | pass |  | grid-area--griditem-01-1-1 |
| 369 | grid-area | griditem | `2 / 2` | 1.0000 | pass |  | grid-area--griditem-02-2-2 |
| 370 | grid-area | griditem | `1 / 2 / 2 / 3` | 1.0000 | pass |  | grid-area--griditem-03-1-2-2-3 |
| 371 | grid-area | griditem | `1 / 1 / 3 / 2` | 1.0000 | pass |  | grid-area--griditem-04-1-1-3-2 |
| 372 | grid-area | griditem | `2 / 1 / span 1 / span 2` | 1.0000 | pass |  | grid-area--griditem-05-2-1-span-1-span-2 |
| 373 | grid-template-columns | grid | `60px 1fr` | 1.0000 | pass |  | grid-template-columns--grid-01-60px-1fr |
| 374 | grid-template-columns | grid | `1fr 2fr` | 1.0000 | pass |  | grid-template-columns--grid-02-1fr-2fr |
| 375 | grid-template-columns | grid | `repeat(2, 1fr)` | 1.0000 | pass |  | grid-template-columns--grid-03-repeat-2-1fr |
| 376 | grid-template-columns | grid | `50% 50%` | 1.0000 | pass |  | grid-template-columns--grid-05-50-50 |
| 377 | height | box | `100%` | 1.0000 | pass |  | height--box-01-100 |
| 378 | height | box | `calc(var(--vh) * 20)` | 1.0000 | pass |  | height--box-02-calc-var-vh-20 |
| 379 | height | box | `calc(100% - 40px)` | 1.0000 | pass |  | height--box-03-calc-100-40px |
| 380 | height | box | `calc(50% + 1em)` | 1.0000 | pass |  | height--box-04-calc-50-1em |
| 381 | height | box | `6em` | 1.0000 | pass |  | height--box-05-6em |
| 382 | height | box | `30px` | 1.0000 | pass |  | height--box-06-30px |
| 383 | inset | abs | `0` | 1.0000 | pass |  | inset--abs-01-0 |
| 384 | inset | abs | `10px 20px` | 1.0000 | pass |  | inset--abs-03-10px-20px |
| 385 | inset | abs | `5% 10% 15% 20%` | 1.0000 | pass |  | inset--abs-05-5-10-15-20 |
| 386 | inset | abs | `calc(50% - 30px) auto auto calc(50% - 40px)` | 1.0000 | pass |  | inset--abs-06-calc-50-30px-auto-auto-calc-50-40px |
| 387 | justify-content | flex | `space-between` | 1.0000 | pass |  | justify-content--flex-01-space-between |
| 388 | justify-content | flex | `center` | 1.0000 | pass |  | justify-content--flex-02-center |
| 389 | justify-content | flex | `flex-end` | 1.0000 | pass |  | justify-content--flex-03-flex-end |
| 390 | justify-content | flex | `flex-start` | 1.0000 | pass |  | justify-content--flex-06-flex-start |
| 391 | justify-content | grid | `center` | 1.0000 | pass |  | justify-content--grid-01-center |
| 392 | justify-content | grid | `end` | 1.0000 | pass |  | justify-content--grid-02-end |
| 393 | justify-content | grid | `space-between` | 1.0000 | pass |  | justify-content--grid-03-space-between |
| 394 | justify-items | grid | `center` | 1.0000 | pass |  | justify-items--grid-01-center |
| 395 | justify-items | grid | `start` | 1.0000 | pass |  | justify-items--grid-02-start |
| 396 | justify-items | grid | `end` | 1.0000 | pass |  | justify-items--grid-03-end |
| 397 | justify-items | grid | `stretch` | 1.0000 | pass |  | justify-items--grid-04-stretch |
| 398 | left | abs | `calc(100% - 40px)` | 1.0000 | pass |  | left--abs-02-calc-100-40px |
| 399 | left | abs | `calc(50% + 1em)` | 1.0000 | pass |  | left--abs-04-calc-50-1em |
| 400 | left | abs | `0` | 1.0000 | pass |  | left--abs-06-0 |
| 401 | margin | box | `0` | 1.0000 | pass |  | margin--box-01-0 |
| 402 | margin | box | `10px 20px` | 1.0000 | pass |  | margin--box-02-10px-20px |
| 403 | margin | box | `-10px 0 0 30px` | 1.0000 | pass |  | margin--box-04-10px-0-0-30px |
| 404 | margin | box | `1em` | 1.0000 | pass |  | margin--box-05-1em |
| 405 | margin | box | `5% 0 0 10%` | 1.0000 | pass |  | margin--box-06-5-0-0-10 |
| 406 | margin | box | `0 auto` | 1.0000 | pass |  | margin--box-07-0-auto |
| 407 | margin | flexitem | `0 auto` | 1.0000 | pass |  | margin--flexitem-01-0-auto |
| 408 | margin | flexitem | `auto 0 0 auto` | 1.0000 | pass |  | margin--flexitem-02-auto-0-0-auto |
| 409 | margin | flexitem | `10px 0 0 20px` | 1.0000 | pass |  | margin--flexitem-03-10px-0-0-20px |
| 410 | margin-bottom | box | `0.4em` | 1.0000 | pass |  | margin-bottom--box-02-0-4em |
| 411 | margin-bottom | box | `20px` | 1.0000 | pass |  | margin-bottom--box-03-20px |
| 412 | margin-bottom | box | `-10px` | 1.0000 | pass |  | margin-bottom--box-04-10px |
| 413 | margin-left | box | `30px` | 1.0000 | pass |  | margin-left--box-03-30px |
| 414 | margin-left | box | `10%` | 1.0000 | pass |  | margin-left--box-04-10 |
| 415 | margin-left | box | `-12px` | 1.0000 | pass |  | margin-left--box-05-12px |
| 416 | margin-right | inlinebox | `20px` | 1.0000 | pass |  | margin-right--inlinebox-02-20px |
| 417 | margin-right | inlinebox | `1em` | 1.0000 | pass |  | margin-right--inlinebox-03-1em |
| 418 | margin-right | inlinebox | `5%` | 1.0000 | pass |  | margin-right--inlinebox-04-5 |
| 419 | margin-top | box | `0` | 1.0000 | pass |  | margin-top--box-01-0 |
| 420 | margin-top | box | `calc(var(--u) * 5)` | 1.0000 | pass |  | margin-top--box-02-calc-var-u-5 |
| 421 | margin-top | box | `1em` | 1.0000 | pass |  | margin-top--box-03-1em |
| 422 | margin-top | box | `10%` | 1.0000 | pass |  | margin-top--box-04-10 |
| 423 | margin-top | box | `-8px` | 1.0000 | pass |  | margin-top--box-05-8px |
| 424 | mask-image | maskbox | `none` | 1.0000 | pass |  | mask-image--maskbox-04-none |
| 425 | mask-size | maskbox | `250% 100%` | 1.0000 | pass |  | mask-size--maskbox-02-250-100 |
| 426 | max-height | box | `40px` | 1.0000 | pass |  | max-height--box-01-40px |
| 427 | max-height | box | `20%` | 1.0000 | pass |  | max-height--box-02-20 |
| 428 | max-height | box | `calc(100% - 100px)` | 1.0000 | pass |  | max-height--box-03-calc-100-100px |
| 429 | max-height | box | `3em` | 1.0000 | pass |  | max-height--box-04-3em |
| 430 | max-height | box | `none` | 1.0000 | pass |  | max-height--box-05-none |
| 431 | max-width | box | `80px` | 1.0000 | pass |  | max-width--box-01-80px |
| 432 | max-width | box | `50%` | 1.0000 | pass |  | max-width--box-02-50 |
| 433 | max-width | box | `calc(100% - 180px)` | 1.0000 | pass |  | max-width--box-03-calc-100-180px |
| 434 | max-width | box | `4em` | 1.0000 | pass |  | max-width--box-04-4em |
| 435 | max-width | box | `none` | 1.0000 | pass |  | max-width--box-05-none |
| 436 | min-height | boxsmall | `40px` | 1.0000 | pass |  | min-height--boxsmall-01-40px |
| 437 | min-height | boxsmall | `1.5em` | 1.0000 | pass |  | min-height--boxsmall-02-1-5em |
| 438 | min-height | boxsmall | `1.2em` | 1.0000 | pass |  | min-height--boxsmall-03-1-2em |
| 439 | min-height | boxsmall | `calc(var(--u) * 6.2)` | 1.0000 | pass |  | min-height--boxsmall-04-calc-var-u-6-2 |
| 440 | min-height | boxsmall | `50%` | 1.0000 | pass |  | min-height--boxsmall-05-50 |
| 441 | min-width | boxsmall | `120px` | 1.0000 | pass |  | min-width--boxsmall-01-120px |
| 442 | min-width | boxsmall | `10em` | 1.0000 | pass |  | min-width--boxsmall-02-10em |
| 443 | min-width | boxsmall | `calc(100% + 40px)` | 1.0000 | pass |  | min-width--boxsmall-03-calc-100-40px |
| 444 | min-width | boxsmall | `50%` | 1.0000 | pass |  | min-width--boxsmall-04-50 |
| 445 | opacity | box | `0.8` | 1.0000 | pass |  | opacity--box-03-0-8 |
| 446 | opacity | box | `0` | 1.0000 | pass |  | opacity--box-04-0 |
| 447 | opacity | box | `1` | 1.0000 | pass |  | opacity--box-05-1 |
| 448 | opacity | svg | `0` | 1.0000 | pass |  | opacity--svg-02-0 |
| 449 | overflow | overflow | `hidden` | 1.0000 | pass |  | overflow--overflow-01-hidden |
| 450 | overflow | overflow | `visible` | 1.0000 | pass |  | overflow--overflow-02-visible |
| 451 | overflow | overflow | `clip` | 1.0000 | pass |  | overflow--overflow-03-clip |
| 452 | overflow | overflow | `auto` | 1.0000 | pass |  | overflow--overflow-04-auto |
| 453 | padding | box | `0` | 1.0000 | pass |  | padding--box-01-0 |
| 454 | padding | box | `10px 20px` | 1.0000 | pass |  | padding--box-02-10px-20px |
| 455 | padding | box | `1em` | 1.0000 | pass |  | padding--box-05-1em |
| 456 | padding | box | `5%` | 1.0000 | pass |  | padding--box-06-5 |
| 457 | padding-bottom | box | `20px` | 1.0000 | pass |  | padding-bottom--box-03-20px |
| 458 | padding-bottom | box | `10%` | 1.0000 | pass |  | padding-bottom--box-04-10 |
| 459 | padding-left | box | `20px` | 1.0000 | pass |  | padding-left--box-01-20px |
| 460 | padding-left | box | `2em` | 1.0000 | pass |  | padding-left--box-02-2em |
| 461 | padding-left | box | `10%` | 1.0000 | pass |  | padding-left--box-03-10 |
| 462 | padding-left | box | `calc(100% / 4)` | 1.0000 | pass |  | padding-left--box-04-calc-100-4 |
| 463 | padding-top | box | `20px` | 1.0000 | pass |  | padding-top--box-02-20px |
| 464 | padding-top | box | `1em` | 1.0000 | pass |  | padding-top--box-03-1em |
| 465 | padding-top | box | `10%` | 1.0000 | pass |  | padding-top--box-04-10 |
| 466 | place-content | grid | `center` | 1.0000 | pass |  | place-content--grid-01-center |
| 467 | place-content | grid | `end` | 1.0000 | pass |  | place-content--grid-02-end |
| 468 | place-content | grid | `space-between` | 1.0000 | pass |  | place-content--grid-03-space-between |
| 469 | place-content | grid | `start center` | 1.0000 | pass |  | place-content--grid-04-start-center |
| 470 | place-content | grid | `space-around` | 1.0000 | pass |  | place-content--grid-05-space-around |
| 471 | place-items | grid | `center` | 1.0000 | pass |  | place-items--grid-01-center |
| 472 | place-items | grid | `end start` | 1.0000 | pass |  | place-items--grid-02-end-start |
| 473 | place-items | grid | `start` | 1.0000 | pass |  | place-items--grid-03-start |
| 474 | place-items | grid | `stretch center` | 1.0000 | pass |  | place-items--grid-04-stretch-center |
| 475 | pointer-events | box | `none` | 1.0000 | pass |  | pointer-events--box-01-none |
| 476 | pointer-events | box | `auto` | 1.0000 | pass |  | pointer-events--box-02-auto |
| 477 | pointer-events | box | `(host) pointer-events:none` | 1.0000 | pass |  | pointer-events--box-03-host-pointer-events-none |
| 478 | position | abs | `absolute` | 1.0000 | pass |  | position--abs-01-absolute |
| 479 | position | abs | `relative` | 1.0000 | pass |  | position--abs-02-relative |
| 480 | position | abs | `static` | 1.0000 | pass |  | position--abs-03-static |
| 481 | position | abs | `fixed` | 1.0000 | pass |  | position--abs-04-fixed |
| 482 | right | abs | `15%` | 1.0000 | pass |  | right--abs-01-15 |
| 483 | right | abs | `calc(100% - 140px)` | 1.0000 | pass |  | right--abs-02-calc-100-140px |
| 484 | right | abs | `-10%` | 1.0000 | pass |  | right--abs-03-10 |
| 485 | right | abs | `calc(50% + 1em)` | 1.0000 | pass |  | right--abs-04-calc-50-1em |
| 486 | right | abs | `0` | 1.0000 | pass |  | right--abs-05-0 |
| 487 | rotate | box | `-90deg` | 1.0000 | pass |  | rotate--box-01-90deg |
| 488 | row-gap | flex | `10px` | 1.0000 | pass |  | row-gap--flex-01-10px |
| 489 | row-gap | flex | `calc(var(--vh) * 4)` | 1.0000 | pass |  | row-gap--flex-02-calc-var-vh-4 |
| 490 | row-gap | flex | `1em` | 1.0000 | pass |  | row-gap--flex-03-1em |
| 491 | scale | box | `0 1` | 1.0000 | pass |  | scale--box-01-0-1 |
| 492 | scale | box | `1.4` | 1.0000 | pass |  | scale--box-02-1-4 |
| 493 | scale | box | `1` | 1.0000 | pass |  | scale--box-04-1 |
| 494 | stroke | svg | `none` | 1.0000 | pass |  | stroke--svg-05-none |
| 495 | top | abs | `20%` | 1.0000 | pass |  | top--abs-01-20 |
| 496 | top | abs | `calc(100% - 40px)` | 1.0000 | pass |  | top--abs-02-calc-100-40px |
| 497 | top | abs | `-30%` | 1.0000 | pass |  | top--abs-03-30 |
| 498 | top | abs | `calc(50% + 1em)` | 1.0000 | pass |  | top--abs-04-calc-50-1em |
| 499 | top | abs | `calc(var(--vh) * 10)` | 1.0000 | pass |  | top--abs-05-calc-var-vh-10 |
| 500 | top | abs | `0` | 1.0000 | pass |  | top--abs-06-0 |
| 501 | transform | box | `translate(20px, 10px)` | 1.0000 | pass |  | transform--box-01-translate-20px-10px |
| 502 | transform | box | `scaleX(0)` | 1.0000 | pass |  | transform--box-04-scalex-0 |
| 503 | transform | box | `translateX(calc(100% - 40px))` | 1.0000 | pass |  | transform--box-08-translatex-calc-100-40px |
| 504 | transform | svgorigin | `rotate(-90deg)` | 1.0000 | pass |  | transform--svgorigin-01-rotate-90deg |
| 505 | transform | svgorigin | `scaleX(0)` | 1.0000 | pass |  | transform--svgorigin-04-scalex-0 |
| 506 | translate | box | `-50% 0` | 1.0000 | pass |  | translate--box-01-50-0 |
| 507 | translate | box | `-50% -50%` | 1.0000 | pass |  | translate--box-02-50-50 |
| 508 | translate | box | `20px` | 1.0000 | pass |  | translate--box-03-20px |
| 509 | translate | box | `20px 10px` | 1.0000 | pass |  | translate--box-04-20px-10px |
| 510 | translate | box | `calc(100% - 40px) 0` | 1.0000 | pass |  | translate--box-05-calc-100-40px-0 |
| 511 | visibility | box | `hidden` | 1.0000 | pass |  | visibility--box-01-hidden |
| 512 | visibility | box | `visible` | 1.0000 | pass |  | visibility--box-02-visible |
| 513 | visibility | box | `collapse` | 1.0000 | pass |  | visibility--box-03-collapse |
| 514 | visibility | box | `(host) visibility:hidden` | 1.0000 | pass |  | visibility--box-04-host-visibility-hidden |
| 515 | width | box | `100%` | 1.0000 | pass |  | width--box-01-100 |
| 516 | width | box | `calc(var(--vw) * 30)` | 1.0000 | pass |  | width--box-02-calc-var-vw-30 |
| 517 | width | box | `calc(100% - 40px)` | 1.0000 | pass |  | width--box-03-calc-100-40px |
| 518 | width | box | `calc(50% + 1em)` | 1.0000 | pass |  | width--box-04-calc-50-1em |
| 519 | width | box | `12em` | 1.0000 | pass |  | width--box-05-12em |
| 520 | width | box | `auto` | 1.0000 | pass |  | width--box-06-auto |
| 521 | z-index | stack | `0` | 1.0000 | pass |  | z-index--stack-02-0 |
| 522 | z-index | stack | `2` | 1.0000 | pass |  | z-index--stack-03-2 |
| 523 | z-index | stack | `4` | 1.0000 | pass |  | z-index--stack-04-4 |
| 524 | z-index | stack | `auto` | 1.0000 | pass |  | z-index--stack-05-auto |
