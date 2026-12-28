# CSS diff report: vawe-engine against Chrome

Pages 524, pass 506, fail 7, error 11, no ref 0. SSIM threshold 0.98 (mean of R, G, B, 7x7 windows), the 320x180 corner of a 1920x1080 render at t=0.
Engine binary `../../../../../private/tmp/claude-501/s/347155091399/scratchpad/engine-cp2`, repo at 7d33ba1. Regenerate: `node engine/scripts/gen-css-pages.mjs && node engine/scripts/css-diff.mjs`.
Side-by-side (Chrome, engine, difference x4) for each failure: `tests/css/diffs/<page>.png` (not committed).

## By property (worst first)

| property | pages | not passing | worst SSIM |
|---|---|---|---|
| background-repeat | 5 | 1 | 0.0000 |
| border | 7 | 3 | 0.0000 |
| font-optical-sizing | 2 | 1 | 0.0000 |
| list-style | 4 | 3 | 0.0000 |
| transform-box | 4 | 3 | 0.0000 |
| font-family | 6 | 1 | 0.9170 |
| z-index | 5 | 1 | 0.9734 |
| object-fit | 5 | 5 | 0.9772 |
| align-content | 9 | 0 | 0.9837 |
| border-top | 3 | 0 | 0.9848 |
| border-top-width | 4 | 0 | 0.9876 |
| border-bottom | 4 | 0 | 0.9900 |
| box-shadow | 7 | 0 | 0.9919 |
| filter | 7 | 0 | 0.9928 |
| overflow | 5 | 0 | 0.9938 |
| mask-repeat | 3 | 0 | 0.9944 |
| border-right | 4 | 0 | 0.9945 |
| mask-image | 4 | 0 | 0.9949 |
| margin | 10 | 0 | 0.9950 |
| inset | 6 | 0 | 0.9957 |
| font-size | 7 | 0 | 0.9958 |
| border-top-left-radius | 4 | 0 | 0.9962 |
| padding | 6 | 0 | 0.9964 |
| stroke-dasharray | 4 | 0 | 0.9964 |
| mix-blend-mode | 5 | 0 | 0.9967 |
| padding-bottom | 4 | 0 | 0.9971 |
| padding-top | 4 | 0 | 0.9975 |
| bottom | 6 | 0 | 0.9975 |
| grid-template-columns | 6 | 0 | 0.9977 |
| justify-content | 10 | 0 | 0.9977 |
| isolation | 2 | 0 | 0.9977 |
| stroke-dashoffset | 4 | 0 | 0.9977 |
| content | 4 | 0 | 0.9978 |
| margin-left | 5 | 0 | 0.9978 |
| gap | 11 | 0 | 0.9979 |
| border-color | 5 | 0 | 0.9984 |
| margin-bottom | 4 | 0 | 0.9984 |
| left | 6 | 0 | 0.9984 |
| text-decoration | 3 | 0 | 0.9987 |
| font | 5 | 0 | 0.9987 |
| letter-spacing | 7 | 0 | 0.9987 |
| background-image | 5 | 0 | 0.9992 |
| font-weight | 7 | 0 | 0.9992 |
| vertical-align | 6 | 0 | 0.9992 |
| white-space | 5 | 0 | 0.9993 |
| text-transform | 5 | 0 | 0.9993 |
| word-spacing | 5 | 0 | 0.9994 |
| text-align | 5 | 0 | 0.9994 |
| mask-position | 4 | 0 | 0.9994 |
| mask-size | 4 | 0 | 0.9994 |
| background | 6 | 0 | 0.9995 |
| border-radius | 7 | 0 | 0.9995 |
| font-style | 4 | 0 | 0.9995 |
| line-height | 7 | 0 | 0.9996 |
| font-feature-settings | 4 | 0 | 0.9996 |
| font-stretch | 3 | 0 | 0.9996 |
| font-variant-numeric | 4 | 0 | 0.9996 |
| color | 6 | 0 | 0.9996 |
| stroke-linecap | 4 | 0 | 0.9996 |
| margin-right | 4 | 0 | 0.9996 |
| transform-origin | 6 | 0 | 0.9997 |
| transform | 12 | 0 | 0.9997 |
| stroke | 6 | 0 | 0.9997 |
| stroke-width | 6 | 0 | 0.9998 |
| clip-path | 7 | 0 | 0.9998 |
| rotate | 4 | 0 | 0.9998 |
| fill | 5 | 0 | 0.9998 |
| opacity | 9 | 0 | 0.9998 |
| stroke-linejoin | 4 | 0 | 0.9998 |
| box-sizing | 2 | 0 | 0.9999 |
| scale | 4 | 0 | 1.0000 |
| align-items | 9 | 0 | 1.0000 |
| align-self | 4 | 0 | 1.0000 |
| background-color | 5 | 0 | 1.0000 |
| background-position | 5 | 0 | 1.0000 |
| background-size | 6 | 0 | 1.0000 |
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
| 2 | border | padbox | `6px dashed #2b6cb0` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | border--padbox-03-6px-dashed-2b6cb0 |
| 3 | border | padbox | `4px double #d6336c` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | border--padbox-06-4px-double-d6336c |
| 4 | border | padbox | `3px dotted #222` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | border--padbox-07-3px-dotted-222 |
| 5 | font-optical-sizing | text | `none` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | font-optical-sizing--text-02-none |
| 6 | list-style | list | `disc` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-02-disc |
| 7 | list-style | list | `square` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-03-square |
| 8 | list-style | list | `decimal` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | list-style--list-04-decimal |
| 9 | transform-box | svgorigin | `fill-box` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-02-fill-box |
| 10 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:50% 50%` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-03-transform-box-fill-box-transform-ori |
| 11 | transform-box | svgorigin | `transform-box:fill-box;transform-origin:left` | 0.0000 | error | engine exit 3: error: the page cannot be drawn faithfully: | transform-box--svgorigin-04-transform-box-fill-box-transform-ori |
| 12 | font-family | text | `'Missing Font', 'Archivo'` | 0.9170 | fail |  | font-family--text-02-missing-font-archivo |
| 13 | z-index | stack | `-1` | 0.9734 | fail |  | z-index--stack-01-1 |
| 14 | object-fit | img | `contain` | 0.9772 | fail |  | object-fit--img-01-contain |
| 15 | object-fit | img | `cover` | 0.9772 | fail |  | object-fit--img-02-cover |
| 16 | object-fit | img | `fill` | 0.9772 | fail |  | object-fit--img-03-fill |
| 17 | object-fit | img | `none` | 0.9772 | fail |  | object-fit--img-04-none |
| 18 | object-fit | img | `scale-down` | 0.9772 | fail |  | object-fit--img-05-scale-down |
| 19 | transform-box | svgorigin | `view-box` | 0.9816 | pass |  | transform-box--svgorigin-01-view-box |
| 20 | border | padbox | `calc(var(--u) * 0.35) solid #444` | 0.9833 | pass |  | border--padbox-01-calc-var-u-0-35-solid-444 |
| 21 | align-content | flex | `space-around` | 0.9837 | pass |  | align-content--flex-05-space-around |
| 22 | border-top | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9848 | pass |  | border-top--padbox-01-calc-var-u-0-12-solid-444 |
| 23 | border-top-width | padbox | `calc(var(--u) * 2)` | 0.9876 | pass |  | border-top-width--padbox-04-calc-var-u-2 |
| 24 | font-family | text | `serif` | 0.9889 | pass |  | font-family--text-04-serif |
| 25 | background-repeat | bgimg | `round` | 0.9892 | pass |  | background-repeat--bgimg-05-round |
| 26 | border-bottom | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9900 | pass |  | border-bottom--padbox-03-calc-var-u-0-12-solid-444 |
| 27 | box-shadow | box | `0 0 0 calc(var(--u) * 2) #2b6cb0, 0 0 20px #d6336c` | 0.9919 | pass |  | box-shadow--box-05-0-0-0-calc-var-u-2-2b6cb0-0-0-20px-d |
| 28 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4))` | 0.9928 | pass |  | filter--box-02-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 29 | filter | box | `drop-shadow(0 6px 6px rgba(0,0,0,0.4)) blur(1px)` | 0.9936 | pass |  | filter--box-04-drop-shadow-0-6px-6px-rgba-0-0-0-0-4 |
| 30 | overflow | overflow | `overflow:hidden;border-radius:30px` | 0.9938 | pass |  | overflow--overflow-05-overflow-hidden-border-radius-30px |
| 31 | overflow | overflow | `hidden` | 0.9939 | pass |  | overflow--overflow-01-hidden |
| 32 | overflow | overflow | `clip` | 0.9939 | pass |  | overflow--overflow-03-clip |
| 33 | overflow | overflow | `auto` | 0.9939 | pass |  | overflow--overflow-04-auto |
| 34 | mask-repeat | maskbox | `repeat` | 0.9944 | pass |  | mask-repeat--maskbox-02-repeat |
| 35 | mask-repeat | maskbox | `repeat-x` | 0.9944 | pass |  | mask-repeat--maskbox-03-repeat-x |
| 36 | border-right | padbox | `calc(var(--u) * 0.12) solid #444` | 0.9945 | pass |  | border-right--padbox-01-calc-var-u-0-12-solid-444 |
| 37 | mask-image | maskbox | `radial-gradient(circle, #000 40%, transparent 41%)` | 0.9949 | pass |  | mask-image--maskbox-03-radial-gradient-circle-000-40-transp |
| 38 | margin | box | `calc(var(--u) * 3.2) 0 0 0` | 0.9950 | pass |  | margin--box-03-calc-var-u-3-2-0-0-0 |
| 39 | inset | abs | `calc(var(--u) * -0.35)` | 0.9957 | pass |  | inset--abs-04-calc-var-u-0-35 |
| 40 | font-size | text | `12px` | 0.9958 | pass |  | font-size--text-01-12px |
| 41 | align-content | grid | `space-evenly` | 0.9959 | pass |  | align-content--grid-04-space-evenly |
| 42 | border-top-left-radius | box | `40px` | 0.9962 | pass |  | border-top-left-radius--box-01-40px |
| 43 | padding | box | `calc(var(--u) * 3)` | 0.9964 | pass |  | padding--box-03-calc-var-u-3 |
| 44 | stroke-dasharray | svg | `0.1` | 0.9964 | pass |  | stroke-dasharray--svg-03-0-1 |
| 45 | mix-blend-mode | blend | `overlay` | 0.9967 | pass |  | mix-blend-mode--blend-01-overlay |
| 46 | font-family | text | `monospace` | 0.9970 | pass |  | font-family--text-03-monospace |
| 47 | font-family | text | `(host) font-family:monospace` | 0.9970 | pass |  | font-family--text-06-host-font-family-monospace |
| 48 | padding-bottom | box | `0.08em` | 0.9971 | pass |  | padding-bottom--box-02-0-08em |
| 49 | mix-blend-mode | blend | `difference` | 0.9974 | pass |  | mix-blend-mode--blend-04-difference |
| 50 | padding-top | box | `calc(var(--vh) * 0.06)` | 0.9975 | pass |  | padding-top--box-01-calc-var-vh-0-06 |
| 51 | bottom | abs | `13%` | 0.9975 | pass |  | bottom--abs-01-13 |
| 52 | grid-template-columns | grid | `auto auto auto` | 0.9977 | pass |  | grid-template-columns--grid-06-auto-auto-auto |
| 53 | justify-content | flex | `space-evenly` | 0.9977 | pass |  | justify-content--flex-05-space-evenly |
| 54 | justify-content | grid | `space-evenly` | 0.9977 | pass |  | justify-content--grid-04-space-evenly |
| 55 | isolation | isolation | `auto` | 0.9977 | pass |  | isolation--isolation-02-auto |
| 56 | stroke-dashoffset | svg | `0` | 0.9977 | pass |  | stroke-dashoffset--svg-01-0 |
| 57 | content | pseudo | `'\2192'` | 0.9978 | pass |  | content--pseudo-03-2192 |
| 58 | margin-left | box | `calc(var(--vw) * 0.08)` | 0.9978 | pass |  | margin-left--box-01-calc-var-vw-0-08 |
| 59 | gap | flex | `calc(50% - 30px)` | 0.9979 | pass |  | gap--flex-06-calc-50-30px |
| 60 | mix-blend-mode | blend | `screen` | 0.9979 | pass |  | mix-blend-mode--blend-03-screen |
| 61 | mix-blend-mode | blend | `multiply` | 0.9979 | pass |  | mix-blend-mode--blend-02-multiply |
| 62 | isolation | isolation | `isolate` | 0.9981 | pass |  | isolation--isolation-01-isolate |
| 63 | padding-bottom | box | `calc(var(--u) * 1.2)` | 0.9982 | pass |  | padding-bottom--box-01-calc-var-u-1-2 |
| 64 | margin-left | box | `0.07em` | 0.9983 | pass |  | margin-left--box-02-0-07em |
| 65 | border-color | padbox | `#2b6cb0 #d6336c #2f9e44 #f59f00` | 0.9984 | pass |  | border-color--padbox-05-2b6cb0-d6336c-2f9e44-f59f00 |
| 66 | border-color | padbox | `#2b6cb0 #d6336c` | 0.9984 | pass |  | border-color--padbox-02-2b6cb0-d6336c |
| 67 | gap | flex | `0.22em` | 0.9984 | pass |  | gap--flex-04-0-22em |
| 68 | margin-bottom | box | `calc(var(--u) * 1)` | 0.9984 | pass |  | margin-bottom--box-01-calc-var-u-1 |
| 69 | left | abs | `calc(var(--vw) * 0.08)` | 0.9984 | pass |  | left--abs-05-calc-var-vw-0-08 |
| 70 | mix-blend-mode | blend | `normal` | 0.9985 | pass |  | mix-blend-mode--blend-05-normal |
| 71 | justify-content | flex | `space-around` | 0.9985 | pass |  | justify-content--flex-04-space-around |
| 72 | inset | abs | `-6% -10%` | 0.9986 | pass |  | inset--abs-02-6-10 |
| 73 | text-decoration | text | `underline` | 0.9987 | pass |  | text-decoration--text-01-underline |
| 74 | font | text | `500 24px/34px 'Archivo'` | 0.9987 | pass |  | font--text-03-500-24px-34px-archivo |
| 75 | letter-spacing | text | `(host) letter-spacing:0.08em` | 0.9987 | pass |  | letter-spacing--text-07-host-letter-spacing-0-08em |
| 76 | font-size | text | `2rem` | 0.9987 | pass |  | font-size--text-05-2rem |
| 77 | text-decoration | text | `line-through` | 0.9988 | pass |  | text-decoration--text-02-line-through |
| 78 | font-size | text | `(host) font-size:28px` | 0.9988 | pass |  | font-size--text-07-host-font-size-28px |
| 79 | mask-repeat | maskbox | `no-repeat` | 0.9989 | pass |  | mask-repeat--maskbox-01-no-repeat |
| 80 | font-size | text | `1.5em` | 0.9989 | pass |  | font-size--text-02-1-5em |
| 81 | font-size | text | `150%` | 0.9989 | pass |  | font-size--text-04-150 |
| 82 | font-size | text | `calc(50% + 1em)` | 0.9989 | pass |  | font-size--text-06-calc-50-1em |
| 83 | text-decoration | text | `underline #d6336c` | 0.9990 | pass |  | text-decoration--text-03-underline-d6336c |
| 84 | grid-template-columns | grid | `calc(var(--u) * 34) 1fr` | 0.9990 | pass |  | grid-template-columns--grid-04-calc-var-u-34-1fr |
| 85 | font | text | `400 1.2em 'Archivo'` | 0.9990 | pass |  | font--text-05-400-1-2em-archivo |
| 86 | letter-spacing | text | `calc(var(--u) * -0.5)` | 0.9991 | pass |  | letter-spacing--text-06-calc-var-u-0-5 |
| 87 | letter-spacing | text | `-0.02em` | 0.9991 | pass |  | letter-spacing--text-01-0-02em |
| 88 | left | abs | `38%` | 0.9991 | pass |  | left--abs-01-38 |
| 89 | filter | box | `blur(4px)` | 0.9992 | pass |  | filter--box-01-blur-4px |
| 90 | border-bottom | padbox | `8px solid #2b6cb0` | 0.9992 | pass |  | border-bottom--padbox-02-8px-solid-2b6cb0 |
| 91 | background-image | box | `linear-gradient(0deg, rgba(0,0,0,0.5), transparent), linear-gradient(90deg, #f59f00, #d6336c)` | 0.9992 | pass |  | background-image--box-05-linear-gradient-0deg-rgba-0-0-0-0-5 |
| 92 | font-weight | text | `800` | 0.9992 | pass |  | font-weight--text-04-800 |
| 93 | font-weight | text | `(host) font-weight:800` | 0.9992 | pass |  | font-weight--text-07-host-font-weight-800 |
| 94 | stroke-dashoffset | svg | `1` | 0.9992 | pass |  | stroke-dashoffset--svg-03-1 |
| 95 | vertical-align | inline | `10px` | 0.9992 | pass |  | vertical-align--inline-06-10px |
| 96 | background-image | box | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.9993 | pass |  | background-image--box-02-linear-gradient-to-top-000-50-transp |
| 97 | border-top | padbox | `8px solid #2b6cb0` | 0.9993 | pass |  | border-top--padbox-02-8px-solid-2b6cb0 |
| 98 | white-space | text | `nowrap` | 0.9993 | pass |  | white-space--text-01-nowrap |
| 99 | white-space | text | `(host) white-space:nowrap` | 0.9993 | pass |  | white-space--text-05-host-white-space-nowrap |
| 100 | mask-image | maskbox | `linear-gradient(to top, #000 50%, transparent 72%)` | 0.9993 | pass |  | mask-image--maskbox-01-linear-gradient-to-top-000-50-transp |
| 101 | text-transform | text | `lowercase` | 0.9993 | pass |  | text-transform--text-02-lowercase |
| 102 | letter-spacing | text | `-0.06em` | 0.9993 | pass |  | letter-spacing--text-02-0-06em |
| 103 | box-shadow | box | `0 10px 20px rgba(0,0,0,0.35)` | 0.9993 | pass |  | box-shadow--box-02-0-10px-20px-rgba-0-0-0-0-35 |
| 104 | vertical-align | inline | `baseline` | 0.9994 | pass |  | vertical-align--inline-04-baseline |
| 105 | vertical-align | inline | `middle` | 0.9994 | pass |  | vertical-align--inline-05-middle |
| 106 | vertical-align | inline | `calc(var(--u) * -0.9)` | 0.9994 | pass |  | vertical-align--inline-01-calc-var-u-0-9 |
| 107 | vertical-align | inline | `-0.17em` | 0.9994 | pass |  | vertical-align--inline-02-0-17em |
| 108 | vertical-align | inline | `top` | 0.9994 | pass |  | vertical-align--inline-03-top |
| 109 | word-spacing | text | `0.14em` | 0.9994 | pass |  | word-spacing--text-01-0-14em |
| 110 | text-align | text | `right` | 0.9994 | pass |  | text-align--text-02-right |
| 111 | text-align | text | `center` | 0.9994 | pass |  | text-align--text-01-center |
| 112 | text-align | text | `(host) text-align:center` | 0.9994 | pass |  | text-align--text-05-host-text-align-center |
| 113 | border-right | padbox | `8px solid #2b6cb0` | 0.9994 | pass |  | border-right--padbox-03-8px-solid-2b6cb0 |
| 114 | text-align | text | `justify` | 0.9994 | pass |  | text-align--text-04-justify |
| 115 | mask-position | maskbox | `0 0%` | 0.9994 | pass |  | mask-position--maskbox-01-0-0 |
| 116 | mask-position | maskbox | `100% 0` | 0.9994 | pass |  | mask-position--maskbox-02-100-0 |
| 117 | mask-position | maskbox | `50% 0` | 0.9994 | pass |  | mask-position--maskbox-03-50-0 |
| 118 | mask-position | maskbox | `20px 0` | 0.9994 | pass |  | mask-position--maskbox-04-20px-0 |
| 119 | mask-size | maskbox | `50% 100%` | 0.9994 | pass |  | mask-size--maskbox-03-50-100 |
| 120 | background | box | `radial-gradient(90% 80% at 50% 45%, #2a2729 0%, #0b0d10 100%)` | 0.9995 | pass |  | background--box-04-radial-gradient-90-80-at-50-45-2a272 |
| 121 | border-radius | box | `50%` | 0.9995 | pass |  | border-radius--box-01-50 |
| 122 | font-weight | text | `100` | 0.9995 | pass |  | font-weight--text-01-100 |
| 123 | font-style | text | `italic` | 0.9995 | pass |  | font-style--text-02-italic |
| 124 | font-style | text | `oblique` | 0.9995 | pass |  | font-style--text-03-oblique |
| 125 | font-style | text | `(host) font-style:italic` | 0.9995 | pass |  | font-style--text-04-host-font-style-italic |
| 126 | text-transform | text | `capitalize` | 0.9995 | pass |  | text-transform--text-03-capitalize |
| 127 | filter | box | `blur(calc(var(--u) * 2))` | 0.9995 | pass |  | filter--box-03-blur-calc-var-u-2 |
| 128 | letter-spacing | text | `3px` | 0.9995 | pass |  | letter-spacing--text-04-3px |
| 129 | background-image | box | `linear-gradient(90deg, #f59f00 0%, #1971c2 100%)` | 0.9995 | pass |  | background-image--box-01-linear-gradient-90deg-f59f00-0-1971c |
| 130 | text-transform | text | `uppercase` | 0.9995 | pass |  | text-transform--text-01-uppercase |
| 131 | text-transform | text | `(host) text-transform:uppercase` | 0.9995 | pass |  | text-transform--text-05-host-text-transform-uppercase |
| 132 | background | box | `linear-gradient(135deg, #f59f00, #1971c2)` | 0.9995 | pass |  | background--box-02-linear-gradient-135deg-f59f00-1971c2 |
| 133 | letter-spacing | text | `0.1em` | 0.9995 | pass |  | letter-spacing--text-03-0-1em |
| 134 | white-space | text | `pre-wrap` | 0.9995 | pass |  | white-space--text-04-pre-wrap |
| 135 | box-shadow | box | `var(--shadow)` | 0.9995 | pass |  | box-shadow--box-06-var-shadow |
| 136 | background-image | box | `radial-gradient(circle at 30% 40%, #fff, #2b6cb0)` | 0.9995 | pass |  | background-image--box-03-radial-gradient-circle-at-30-40-fff |
| 137 | left | abs | `-12%` | 0.9995 | pass |  | left--abs-03-12 |
| 138 | word-spacing | text | `10px` | 0.9995 | pass |  | word-spacing--text-02-10px |
| 139 | word-spacing | text | `(host) word-spacing:12px` | 0.9995 | pass |  | word-spacing--text-05-host-word-spacing-12px |
| 140 | line-height | text | `30px` | 0.9996 | pass |  | line-height--text-04-30px |
| 141 | line-height | text | `150%` | 0.9996 | pass |  | line-height--text-05-150 |
| 142 | line-height | text | `(host) line-height:1.8` | 0.9996 | pass |  | line-height--text-07-host-line-height-1-8 |
| 143 | line-height | text | `calc(var(--u) * 14)` | 0.9996 | pass |  | line-height--text-06-calc-var-u-14 |
| 144 | font-family | text | `'Archivo', sans-serif` | 0.9996 | pass |  | font-family--text-01-archivo-sans-serif |
| 145 | font-family | text | `'Archivo'` | 0.9996 | pass |  | font-family--text-05-archivo |
| 146 | font-feature-settings | text | `'liga' 0` | 0.9996 | pass |  | font-feature-settings--text-02-liga-0 |
| 147 | font-feature-settings | text | `'smcp' 1` | 0.9996 | pass |  | font-feature-settings--text-03-smcp-1 |
| 148 | font-feature-settings | text | `normal` | 0.9996 | pass |  | font-feature-settings--text-04-normal |
| 149 | font-optical-sizing | text | `auto` | 0.9996 | pass |  | font-optical-sizing--text-01-auto |
| 150 | font-stretch | text | `75%` | 0.9996 | pass |  | font-stretch--text-01-75 |
| 151 | font-stretch | text | `125%` | 0.9996 | pass |  | font-stretch--text-02-125 |
| 152 | font-stretch | text | `condensed` | 0.9996 | pass |  | font-stretch--text-03-condensed |
| 153 | font-style | text | `normal` | 0.9996 | pass |  | font-style--text-01-normal |
| 154 | font-variant-numeric | text | `normal` | 0.9996 | pass |  | font-variant-numeric--text-02-normal |
| 155 | font-variant-numeric | text | `oldstyle-nums` | 0.9996 | pass |  | font-variant-numeric--text-03-oldstyle-nums |
| 156 | font-weight | text | `400` | 0.9996 | pass |  | font-weight--text-02-400 |
| 157 | letter-spacing | text | `normal` | 0.9996 | pass |  | letter-spacing--text-05-normal |
| 158 | text-align | text | `left` | 0.9996 | pass |  | text-align--text-03-left |
| 159 | text-transform | text | `none` | 0.9996 | pass |  | text-transform--text-04-none |
| 160 | white-space | text | `normal` | 0.9996 | pass |  | white-space--text-03-normal |
| 161 | word-spacing | text | `normal` | 0.9996 | pass |  | word-spacing--text-04-normal |
| 162 | line-height | text | `1.1` | 0.9996 | pass |  | line-height--text-01-1-1 |
| 163 | font-feature-settings | text | `'tnum' 1` | 0.9996 | pass |  | font-feature-settings--text-01-tnum-1 |
| 164 | font-variant-numeric | text | `tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-01-tabular-nums |
| 165 | font-variant-numeric | text | `(host) font-variant-numeric:tabular-nums` | 0.9996 | pass |  | font-variant-numeric--text-04-host-font-variant-numeric-tabular-nu |
| 166 | line-height | text | `1` | 0.9996 | pass |  | line-height--text-03-1 |
| 167 | word-spacing | text | `-3px` | 0.9996 | pass |  | word-spacing--text-03-3px |
| 168 | color | text | `hsl(150 60% 30%)` | 0.9996 | pass |  | color--text-05-hsl-150-60-30 |
| 169 | line-height | text | `0.85` | 0.9996 | pass |  | line-height--text-02-0-85 |
| 170 | mask-image | maskbox | `linear-gradient(90deg, #000 45%, transparent 55%)` | 0.9996 | pass |  | mask-image--maskbox-02-linear-gradient-90deg-000-45-transpa |
| 171 | mask-size | maskbox | `cover` | 0.9996 | pass |  | mask-size--maskbox-04-cover |
| 172 | mask-size | maskbox | `100% 300%` | 0.9996 | pass |  | mask-size--maskbox-01-100-300 |
| 173 | color | text | `rgba(0, 0, 0, 0.5)` | 0.9996 | pass |  | color--text-04-rgba-0-0-0-0-5 |
| 174 | font-weight | text | `900` | 0.9996 | pass |  | font-weight--text-05-900 |
| 175 | color | text | `rgb(43 108 176)` | 0.9996 | pass |  | color--text-02-rgb-43-108-176 |
| 176 | color | text | `(host) color:#2b6cb0` | 0.9996 | pass |  | color--text-06-host-color-2b6cb0 |
| 177 | border-radius | box | `(host) border-radius:40px inherit` | 0.9996 | pass |  | border-radius--box-07-host-border-radius-40px-inherit |
| 178 | stroke-linecap | svg | `square` | 0.9996 | pass |  | stroke-linecap--svg-03-square |
| 179 | margin-right | inlinebox | `calc(var(--u) * -1)` | 0.9996 | pass |  | margin-right--inlinebox-01-calc-var-u-1 |
| 180 | font | text | `italic 800 18px 'Archivo'` | 0.9997 | pass |  | font--text-04-italic-800-18px-archivo |
| 181 | color | text | `#d6336c` | 0.9997 | pass |  | color--text-01-d6336c |
| 182 | color | text | `var(--c)` | 0.9997 | pass |  | color--text-03-var-c |
| 183 | content | pseudo | `'Ag'` | 0.9997 | pass |  | content--pseudo-02-ag |
| 184 | transform-origin | origin | `50% 50%` | 0.9997 | pass |  | transform-origin--origin-02-50-50 |
| 185 | border-color | padbox | `#2b6cb0` | 0.9997 | pass |  | border-color--padbox-01-2b6cb0 |
| 186 | font | text | `400 calc(var(--u) * 6) 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-02-400-calc-var-u-6-archivo-sans-serif |
| 187 | stroke-linecap | svg | `round` | 0.9997 | pass |  | stroke-linecap--svg-01-round |
| 188 | stroke-linecap | svg | `(host) stroke-linecap:round` | 0.9997 | pass |  | stroke-linecap--svg-04-host-stroke-linecap-round |
| 189 | white-space | text | `pre` | 0.9997 | pass |  | white-space--text-02-pre |
| 190 | background | box | `radial-gradient(120% 90% at 50% 0%, #ffffff 0%, #d6336c 60%)` | 0.9997 | pass |  | background--box-03-radial-gradient-120-90-at-50-0-fffff |
| 191 | font-weight | text | `700` | 0.9997 | pass |  | font-weight--text-03-700 |
| 192 | font-weight | text | `bold` | 0.9997 | pass |  | font-weight--text-06-bold |
| 193 | transform | svgorigin | `translate(20px, 10px)` | 0.9997 | pass |  | transform--svgorigin-03-translate-20px-10px |
| 194 | font | text | `700 20px/1 'Archivo', sans-serif` | 0.9997 | pass |  | font--text-01-700-20px-1-archivo-sans-serif |
| 195 | stroke | svg | `(host) stroke:#2f9e44` | 0.9997 | pass |  | stroke--svg-06-host-stroke-2f9e44 |
| 196 | transform | svgorigin | `scale(0.6)` | 0.9998 | pass |  | transform--svgorigin-02-scale-0-6 |
| 197 | transform-origin | origin | `50% 70%` | 0.9998 | pass |  | transform-origin--origin-05-50-70 |
| 198 | box-shadow | box | `inset 0 8px 16px rgba(0,0,0,0.3)` | 0.9998 | pass |  | box-shadow--box-04-inset-0-8px-16px-rgba-0-0-0-0-3 |
| 199 | stroke | svg | `#2b6cb0` | 0.9998 | pass |  | stroke--svg-01-2b6cb0 |
| 200 | stroke | svg | `currentColor` | 0.9998 | pass |  | stroke--svg-02-currentcolor |
| 201 | stroke-width | svg | `(host) stroke-width:22px` | 0.9998 | pass |  | stroke-width--svg-06-host-stroke-width-22px |
| 202 | clip-path | box | `circle(30px at 50% 50%)` | 0.9998 | pass |  | clip-path--box-02-circle-30px-at-50-50 |
| 203 | rotate | box | `var(--r, 20deg)` | 0.9998 | pass |  | rotate--box-03-var-r-20deg |
| 204 | fill | svg | `none` | 0.9998 | pass |  | fill--svg-01-none |
| 205 | opacity | svg | `1` | 0.9998 | pass |  | opacity--svg-03-1 |
| 206 | stroke | svg | `var(--c)` | 0.9998 | pass |  | stroke--svg-04-var-c |
| 207 | stroke-dasharray | svg | `1` | 0.9998 | pass |  | stroke-dasharray--svg-01-1 |
| 208 | stroke-dasharray | svg | `none` | 0.9998 | pass |  | stroke-dasharray--svg-04-none |
| 209 | stroke-linecap | svg | `butt` | 0.9998 | pass |  | stroke-linecap--svg-02-butt |
| 210 | stroke-linejoin | svg | `miter` | 0.9998 | pass |  | stroke-linejoin--svg-02-miter |
| 211 | border-radius | box | `12px` | 0.9998 | pass |  | border-radius--box-02-12px |
| 212 | clip-path | box | `inset(0 round 12px)` | 0.9998 | pass |  | clip-path--box-06-inset-0-round-12px |
| 213 | transform | box | `rotate(15deg)` | 0.9998 | pass |  | transform--box-02-rotate-15deg |
| 214 | fill | svg | `#2b6cb0` | 0.9998 | pass |  | fill--svg-02-2b6cb0 |
| 215 | fill | svg | `currentColor` | 0.9998 | pass |  | fill--svg-04-currentcolor |
| 216 | stroke-width | svg | `3.2` | 0.9998 | pass |  | stroke-width--svg-02-3-2 |
| 217 | fill | svg | `(host) fill:#f59f00` | 0.9998 | pass |  | fill--svg-05-host-fill-f59f00 |
| 218 | stroke-width | svg | `24` | 0.9998 | pass |  | stroke-width--svg-03-24 |
| 219 | border-radius | box | `10px / 30px` | 0.9998 | pass |  | border-radius--box-05-10px-30px |
| 220 | rotate | box | `30deg` | 0.9998 | pass |  | rotate--box-02-30deg |
| 221 | stroke-width | svg | `0.5em` | 0.9998 | pass |  | stroke-width--svg-05-0-5em |
| 222 | stroke-linejoin | svg | `bevel` | 0.9998 | pass |  | stroke-linejoin--svg-03-bevel |
| 223 | stroke-linejoin | svg | `(host) stroke-linejoin:bevel` | 0.9998 | pass |  | stroke-linejoin--svg-04-host-stroke-linejoin-bevel |
| 224 | fill | svg | `var(--c)` | 0.9998 | pass |  | fill--svg-03-var-c |
| 225 | stroke-linejoin | svg | `round` | 0.9998 | pass |  | stroke-linejoin--svg-01-round |
| 226 | transform-origin | origin | `left` | 0.9998 | pass |  | transform-origin--origin-03-left |
| 227 | transform-origin | origin | `left center` | 0.9998 | pass |  | transform-origin--origin-04-left-center |
| 228 | stroke-width | svg | `2.2` | 0.9998 | pass |  | stroke-width--svg-01-2-2 |
| 229 | opacity | svg | `0.5` | 0.9998 | pass |  | opacity--svg-01-0-5 |
| 230 | stroke-width | svg | `2px` | 0.9999 | pass |  | stroke-width--svg-04-2px |
| 231 | padding | box | `0 calc(var(--u) * 3.4) 0 calc(var(--u) * 4.4)` | 0.9999 | pass |  | padding--box-04-0-calc-var-u-3-4-0-calc-var-u-4-4 |
| 232 | transform-origin | origin | `50px 50px` | 0.9999 | pass |  | transform-origin--origin-01-50px-50px |
| 233 | transform-origin | origin | `100% 0` | 0.9999 | pass |  | transform-origin--origin-06-100-0 |
| 234 | stroke-dasharray | svg | `0.5 0.25` | 0.9999 | pass |  | stroke-dasharray--svg-02-0-5-0-25 |
| 235 | box-sizing | padbox | `border-box` | 0.9999 | pass |  | box-sizing--padbox-01-border-box |
| 236 | box-sizing | padbox | `content-box` | 0.9999 | pass |  | box-sizing--padbox-02-content-box |
| 237 | border-top-left-radius | box | `50%` | 0.9999 | pass |  | border-top-left-radius--box-02-50 |
| 238 | list-style | list | `none` | 0.9999 | pass |  | list-style--list-01-none |
| 239 | rotate | box | `0.1turn` | 0.9999 | pass |  | rotate--box-04-0-1turn |
| 240 | border-radius | box | `30px 0 30px 0` | 0.9999 | pass |  | border-radius--box-04-30px-0-30px-0 |
| 241 | border | padbox | `2px solid #b8c2c4` | 0.9999 | pass |  | border--padbox-02-2px-solid-b8c2c4 |
| 242 | stroke-dashoffset | svg | `-0.3` | 0.9999 | pass |  | stroke-dashoffset--svg-04-0-3 |
| 243 | stroke | svg | `#ffffff` | 0.9999 | pass |  | stroke--svg-03-ffffff |
| 244 | border-color | padbox | `rgba(0,0,0,0.3)` | 0.9999 | pass |  | border-color--padbox-04-rgba-0-0-0-0-3 |
| 245 | border-radius | box | `calc(var(--u) * 2.2)` | 0.9999 | pass |  | border-radius--box-03-calc-var-u-2-2 |
| 246 | stroke-dashoffset | svg | `0.25` | 0.9999 | pass |  | stroke-dashoffset--svg-02-0-25 |
| 247 | content | pseudo | `attr(data-x)` | 0.9999 | pass |  | content--pseudo-04-attr-data-x |
| 248 | border-bottom | padbox | `1px solid rgba(20, 25, 27, 0.07)` | 0.9999 | pass |  | border-bottom--padbox-01-1px-solid-rgba-20-25-27-0-07 |
| 249 | clip-path | box | `inset(-0.1em -0.5em 66% -0.5em)` | 0.9999 | pass |  | clip-path--box-03-inset-0-1em-0-5em-66-0-5em |
| 250 | transform | box | `translate(-50%, -50%) rotate(10deg)` | 0.9999 | pass |  | transform--box-06-translate-50-50-rotate-10deg |
| 251 | transform | box | `matrix(1, 0.2, -0.2, 1, 10, 5)` | 0.9999 | pass |  | transform--box-07-matrix-1-0-2-0-2-1-10-5 |
| 252 | opacity | box | `(host) opacity:0.5` | 0.9999 | pass |  | opacity--box-06-host-opacity-0-5 |
| 253 | clip-path | box | `polygon(50% 0, 100% 100%, 0 100%)` | 0.9999 | pass |  | clip-path--box-05-polygon-50-0-100-100-0-100 |
| 254 | box-shadow | box | `0 0 0 1px rgba(18,35,43,0.08), 0 3px 3px -1.5px rgba(0,0,0,0.2)` | 1.0000 | pass |  | box-shadow--box-01-0-0-0-1px-rgba-18-35-43-0-08-0-3px-3 |
| 255 | border-top-left-radius | box | `calc(var(--u) * 14)` | 1.0000 | pass |  | border-top-left-radius--box-03-calc-var-u-14 |
| 256 | transform | box | `skewX(-12deg)` | 1.0000 | pass |  | transform--box-05-skewx-12deg |
| 257 | overflow | overflow | `visible` | 1.0000 | pass |  | overflow--overflow-02-visible |
| 258 | opacity | box | `0.08` | 1.0000 | pass |  | opacity--box-01-0-08 |
| 259 | border-top-left-radius | box | `30px 10px` | 1.0000 | pass |  | border-top-left-radius--box-04-30px-10px |
| 260 | border | padbox | `1px solid rgba(20, 25, 27, 0.08)` | 1.0000 | pass |  | border--padbox-04-1px-solid-rgba-20-25-27-0-08 |
| 261 | opacity | box | `0.5` | 1.0000 | pass |  | opacity--box-02-0-5 |
| 262 | transform | box | `scale(1.3)` | 1.0000 | pass |  | transform--box-03-scale-1-3 |
| 263 | scale | box | `0.5 1.5` | 1.0000 | pass |  | scale--box-03-0-5-1-5 |
| 264 | align-content | flex | `space-between` | 1.0000 | pass |  | align-content--flex-01-space-between |
| 265 | align-content | flex | `end` | 1.0000 | pass |  | align-content--flex-02-end |
| 266 | align-content | flex | `center` | 1.0000 | pass |  | align-content--flex-03-center |
| 267 | align-content | flex | `stretch` | 1.0000 | pass |  | align-content--flex-04-stretch |
| 268 | align-content | grid | `center` | 1.0000 | pass |  | align-content--grid-01-center |
| 269 | align-content | grid | `end` | 1.0000 | pass |  | align-content--grid-02-end |
| 270 | align-content | grid | `space-between` | 1.0000 | pass |  | align-content--grid-03-space-between |
| 271 | align-items | flex | `center` | 1.0000 | pass |  | align-items--flex-01-center |
| 272 | align-items | flex | `baseline` | 1.0000 | pass |  | align-items--flex-02-baseline |
| 273 | align-items | flex | `flex-start` | 1.0000 | pass |  | align-items--flex-03-flex-start |
| 274 | align-items | flex | `flex-end` | 1.0000 | pass |  | align-items--flex-04-flex-end |
| 275 | align-items | flex | `stretch` | 1.0000 | pass |  | align-items--flex-05-stretch |
| 276 | align-items | grid | `center` | 1.0000 | pass |  | align-items--grid-01-center |
| 277 | align-items | grid | `start` | 1.0000 | pass |  | align-items--grid-02-start |
| 278 | align-items | grid | `end` | 1.0000 | pass |  | align-items--grid-03-end |
| 279 | align-items | grid | `stretch` | 1.0000 | pass |  | align-items--grid-04-stretch |
| 280 | align-self | flexitem | `center` | 1.0000 | pass |  | align-self--flexitem-01-center |
| 281 | align-self | flexitem | `flex-end` | 1.0000 | pass |  | align-self--flexitem-02-flex-end |
| 282 | align-self | flexitem | `stretch` | 1.0000 | pass |  | align-self--flexitem-03-stretch |
| 283 | align-self | flexitem | `baseline` | 1.0000 | pass |  | align-self--flexitem-04-baseline |
| 284 | background | box | `#0b0d10` | 1.0000 | pass |  | background--box-01-0b0d10 |
| 285 | background | box | `var(--c)` | 1.0000 | pass |  | background--box-05-var-c |
| 286 | background | box | `rgba(214, 51, 108, 0.5)` | 1.0000 | pass |  | background--box-06-rgba-214-51-108-0-5 |
| 287 | background-color | box | `#2b6cb0` | 1.0000 | pass |  | background-color--box-01-2b6cb0 |
| 288 | background-color | box | `rgb(43 108 176 / 50%)` | 1.0000 | pass |  | background-color--box-02-rgb-43-108-176-50 |
| 289 | background-color | box | `var(--c)` | 1.0000 | pass |  | background-color--box-03-var-c |
| 290 | background-color | box | `hsl(150 60% 40%)` | 1.0000 | pass |  | background-color--box-04-hsl-150-60-40 |
| 291 | background-color | box | `transparent` | 1.0000 | pass |  | background-color--box-05-transparent |
| 292 | background-image | box | `$CHECK` | 1.0000 | pass |  | background-image--box-04-check |
| 293 | background-position | bgimg | `0 0` | 1.0000 | pass |  | background-position--bgimg-01-0-0 |
| 294 | background-position | bgimg | `center` | 1.0000 | pass |  | background-position--bgimg-02-center |
| 295 | background-position | bgimg | `100% 100%` | 1.0000 | pass |  | background-position--bgimg-03-100-100 |
| 296 | background-position | bgimg | `10px 20px` | 1.0000 | pass |  | background-position--bgimg-04-10px-20px |
| 297 | background-position | bgimg | `calc(100% - 10px) 50%` | 1.0000 | pass |  | background-position--bgimg-05-calc-100-10px-50 |
| 298 | background-repeat | bgimg | `no-repeat` | 1.0000 | pass |  | background-repeat--bgimg-01-no-repeat |
| 299 | background-repeat | bgimg | `repeat-x` | 1.0000 | pass |  | background-repeat--bgimg-02-repeat-x |
| 300 | background-repeat | bgimg | `repeat-y` | 1.0000 | pass |  | background-repeat--bgimg-03-repeat-y |
| 301 | background-size | bgimg | `20px 20px` | 1.0000 | pass |  | background-size--bgimg-01-20px-20px |
| 302 | background-size | bgimg | `256px 256px` | 1.0000 | pass |  | background-size--bgimg-02-256px-256px |
| 303 | background-size | bgimg | `50%` | 1.0000 | pass |  | background-size--bgimg-03-50 |
| 304 | background-size | bgimg | `cover` | 1.0000 | pass |  | background-size--bgimg-04-cover |
| 305 | background-size | bgimg | `contain` | 1.0000 | pass |  | background-size--bgimg-05-contain |
| 306 | background-size | bgimg | `100% 50%` | 1.0000 | pass |  | background-size--bgimg-06-100-50 |
| 307 | border | padbox | `none` | 1.0000 | pass |  | border--padbox-05-none |
| 308 | border-bottom | padbox | `none` | 1.0000 | pass |  | border-bottom--padbox-04-none |
| 309 | border-color | padbox | `var(--c)` | 1.0000 | pass |  | border-color--padbox-03-var-c |
| 310 | border-radius | box | `0` | 1.0000 | pass |  | border-radius--box-06-0 |
| 311 | border-right | padbox | `1px solid #444` | 1.0000 | pass |  | border-right--padbox-02-1px-solid-444 |
| 312 | border-right | padbox | `none` | 1.0000 | pass |  | border-right--padbox-04-none |
| 313 | border-top | padbox | `none` | 1.0000 | pass |  | border-top--padbox-03-none |
| 314 | border-top-width | padbox | `0` | 1.0000 | pass |  | border-top-width--padbox-01-0 |
| 315 | border-top-width | padbox | `12px` | 1.0000 | pass |  | border-top-width--padbox-02-12px |
| 316 | border-top-width | padbox | `1em` | 1.0000 | pass |  | border-top-width--padbox-03-1em |
| 317 | bottom | abs | `calc(100% - 100px)` | 1.0000 | pass |  | bottom--abs-02-calc-100-100px |
| 318 | bottom | abs | `-40%` | 1.0000 | pass |  | bottom--abs-03-40 |
| 319 | bottom | abs | `calc(50% + 1em)` | 1.0000 | pass |  | bottom--abs-04-calc-50-1em |
| 320 | bottom | abs | `calc(var(--vh) * 8)` | 1.0000 | pass |  | bottom--abs-05-calc-var-vh-8 |
| 321 | bottom | abs | `0` | 1.0000 | pass |  | bottom--abs-06-0 |
| 322 | box-shadow | box | `inset 0 0 0 6px #2b6cb0` | 1.0000 | pass |  | box-shadow--box-03-inset-0-0-0-6px-2b6cb0 |
| 323 | box-shadow | box | `none` | 1.0000 | pass |  | box-shadow--box-07-none |
| 324 | clip-path | box | `inset(10% 20% 30% 5%)` | 1.0000 | pass |  | clip-path--box-01-inset-10-20-30-5 |
| 325 | clip-path | box | `circle(0 at 50% 50%)` | 1.0000 | pass |  | clip-path--box-04-circle-0-at-50-50 |
| 326 | clip-path | box | `inset(100% 0 0 0)` | 1.0000 | pass |  | clip-path--box-07-inset-100-0-0-0 |
| 327 | column-gap | flex | `10px` | 1.0000 | pass |  | column-gap--flex-01-10px |
| 328 | column-gap | flex | `calc(var(--vh) * 4)` | 1.0000 | pass |  | column-gap--flex-02-calc-var-vh-4 |
| 329 | column-gap | flex | `1em` | 1.0000 | pass |  | column-gap--flex-03-1em |
| 330 | column-gap | flex | `5%` | 1.0000 | pass |  | column-gap--flex-04-5 |
| 331 | content | pseudo | `''` | 1.0000 | pass |  | content--pseudo-01-v |
| 332 | display | box | `block` | 1.0000 | pass |  | display--box-01-block |
| 333 | display | box | `inline-block` | 1.0000 | pass |  | display--box-02-inline-block |
| 334 | display | box | `flex` | 1.0000 | pass |  | display--box-03-flex |
| 335 | display | box | `grid` | 1.0000 | pass |  | display--box-04-grid |
| 336 | display | box | `none` | 1.0000 | pass |  | display--box-05-none |
| 337 | display | box | `inline-grid` | 1.0000 | pass |  | display--box-06-inline-grid |
| 338 | display | box | `inline` | 1.0000 | pass |  | display--box-07-inline |
| 339 | filter | box | `brightness(1.4)` | 1.0000 | pass |  | filter--box-05-brightness-1-4 |
| 340 | filter | box | `grayscale(1)` | 1.0000 | pass |  | filter--box-06-grayscale-1 |
| 341 | filter | box | `none` | 1.0000 | pass |  | filter--box-07-none |
| 342 | flex | flexitem | `none` | 1.0000 | pass |  | flex--flexitem-01-none |
| 343 | flex | flexitem | `1` | 1.0000 | pass |  | flex--flexitem-02-1 |
| 344 | flex | flexitem | `0 0 80px` | 1.0000 | pass |  | flex--flexitem-03-0-0-80px |
| 345 | flex | flexitem | `2 1 auto` | 1.0000 | pass |  | flex--flexitem-04-2-1-auto |
| 346 | flex | flexitem | `1 1 0` | 1.0000 | pass |  | flex--flexitem-05-1-1-0 |
| 347 | flex | flexitem | `1 0 calc(50% - 20px)` | 1.0000 | pass |  | flex--flexitem-06-1-0-calc-50-20px |
| 348 | flex-basis | flexitem | `100px` | 1.0000 | pass |  | flex-basis--flexitem-01-100px |
| 349 | flex-basis | flexitem | `50%` | 1.0000 | pass |  | flex-basis--flexitem-02-50 |
| 350 | flex-basis | flexitem | `calc(100% - 140px)` | 1.0000 | pass |  | flex-basis--flexitem-03-calc-100-140px |
| 351 | flex-basis | flexitem | `auto` | 1.0000 | pass |  | flex-basis--flexitem-04-auto |
| 352 | flex-direction | flex | `column` | 1.0000 | pass |  | flex-direction--flex-01-column |
| 353 | flex-direction | flex | `row-reverse` | 1.0000 | pass |  | flex-direction--flex-02-row-reverse |
| 354 | flex-direction | flex | `column-reverse` | 1.0000 | pass |  | flex-direction--flex-03-column-reverse |
| 355 | flex-direction | flex | `row` | 1.0000 | pass |  | flex-direction--flex-04-row |
| 356 | flex-grow | flexitem | `1` | 1.0000 | pass |  | flex-grow--flexitem-01-1 |
| 357 | flex-grow | flexitem | `3` | 1.0000 | pass |  | flex-grow--flexitem-02-3 |
| 358 | flex-grow | flexitem | `0` | 1.0000 | pass |  | flex-grow--flexitem-03-0 |
| 359 | flex-wrap | flex | `wrap` | 1.0000 | pass |  | flex-wrap--flex-01-wrap |
| 360 | flex-wrap | flex | `nowrap` | 1.0000 | pass |  | flex-wrap--flex-02-nowrap |
| 361 | flex-wrap | flex | `wrap-reverse` | 1.0000 | pass |  | flex-wrap--flex-03-wrap-reverse |
| 362 | font-size | text | `calc(var(--vh) * 10)` | 1.0000 | pass |  | font-size--text-03-calc-var-vh-10 |
| 363 | gap | flex | `0` | 1.0000 | pass |  | gap--flex-01-0 |
| 364 | gap | flex | `10px` | 1.0000 | pass |  | gap--flex-02-10px |
| 365 | gap | flex | `calc(var(--vw) * 5)` | 1.0000 | pass |  | gap--flex-03-calc-var-vw-5 |
| 366 | gap | flex | `5px 20px` | 1.0000 | pass |  | gap--flex-05-5px-20px |
| 367 | gap | grid | `0` | 1.0000 | pass |  | gap--grid-01-0 |
| 368 | gap | grid | `10px` | 1.0000 | pass |  | gap--grid-02-10px |
| 369 | gap | grid | `calc(var(--vw) * 3)` | 1.0000 | pass |  | gap--grid-03-calc-var-vw-3 |
| 370 | gap | grid | `0.5em` | 1.0000 | pass |  | gap--grid-04-0-5em |
| 371 | gap | grid | `4px 16px` | 1.0000 | pass |  | gap--grid-05-4px-16px |
| 372 | grid-area | griditem | `1 / 1` | 1.0000 | pass |  | grid-area--griditem-01-1-1 |
| 373 | grid-area | griditem | `2 / 2` | 1.0000 | pass |  | grid-area--griditem-02-2-2 |
| 374 | grid-area | griditem | `1 / 2 / 2 / 3` | 1.0000 | pass |  | grid-area--griditem-03-1-2-2-3 |
| 375 | grid-area | griditem | `1 / 1 / 3 / 2` | 1.0000 | pass |  | grid-area--griditem-04-1-1-3-2 |
| 376 | grid-area | griditem | `2 / 1 / span 1 / span 2` | 1.0000 | pass |  | grid-area--griditem-05-2-1-span-1-span-2 |
| 377 | grid-template-columns | grid | `60px 1fr` | 1.0000 | pass |  | grid-template-columns--grid-01-60px-1fr |
| 378 | grid-template-columns | grid | `1fr 2fr` | 1.0000 | pass |  | grid-template-columns--grid-02-1fr-2fr |
| 379 | grid-template-columns | grid | `repeat(2, 1fr)` | 1.0000 | pass |  | grid-template-columns--grid-03-repeat-2-1fr |
| 380 | grid-template-columns | grid | `50% 50%` | 1.0000 | pass |  | grid-template-columns--grid-05-50-50 |
| 381 | height | box | `100%` | 1.0000 | pass |  | height--box-01-100 |
| 382 | height | box | `calc(var(--vh) * 20)` | 1.0000 | pass |  | height--box-02-calc-var-vh-20 |
| 383 | height | box | `calc(100% - 40px)` | 1.0000 | pass |  | height--box-03-calc-100-40px |
| 384 | height | box | `calc(50% + 1em)` | 1.0000 | pass |  | height--box-04-calc-50-1em |
| 385 | height | box | `6em` | 1.0000 | pass |  | height--box-05-6em |
| 386 | height | box | `30px` | 1.0000 | pass |  | height--box-06-30px |
| 387 | inset | abs | `0` | 1.0000 | pass |  | inset--abs-01-0 |
| 388 | inset | abs | `10px 20px` | 1.0000 | pass |  | inset--abs-03-10px-20px |
| 389 | inset | abs | `5% 10% 15% 20%` | 1.0000 | pass |  | inset--abs-05-5-10-15-20 |
| 390 | inset | abs | `calc(50% - 30px) auto auto calc(50% - 40px)` | 1.0000 | pass |  | inset--abs-06-calc-50-30px-auto-auto-calc-50-40px |
| 391 | justify-content | flex | `space-between` | 1.0000 | pass |  | justify-content--flex-01-space-between |
| 392 | justify-content | flex | `center` | 1.0000 | pass |  | justify-content--flex-02-center |
| 393 | justify-content | flex | `flex-end` | 1.0000 | pass |  | justify-content--flex-03-flex-end |
| 394 | justify-content | flex | `flex-start` | 1.0000 | pass |  | justify-content--flex-06-flex-start |
| 395 | justify-content | grid | `center` | 1.0000 | pass |  | justify-content--grid-01-center |
| 396 | justify-content | grid | `end` | 1.0000 | pass |  | justify-content--grid-02-end |
| 397 | justify-content | grid | `space-between` | 1.0000 | pass |  | justify-content--grid-03-space-between |
| 398 | justify-items | grid | `center` | 1.0000 | pass |  | justify-items--grid-01-center |
| 399 | justify-items | grid | `start` | 1.0000 | pass |  | justify-items--grid-02-start |
| 400 | justify-items | grid | `end` | 1.0000 | pass |  | justify-items--grid-03-end |
| 401 | justify-items | grid | `stretch` | 1.0000 | pass |  | justify-items--grid-04-stretch |
| 402 | left | abs | `calc(100% - 40px)` | 1.0000 | pass |  | left--abs-02-calc-100-40px |
| 403 | left | abs | `calc(50% + 1em)` | 1.0000 | pass |  | left--abs-04-calc-50-1em |
| 404 | left | abs | `0` | 1.0000 | pass |  | left--abs-06-0 |
| 405 | margin | box | `0` | 1.0000 | pass |  | margin--box-01-0 |
| 406 | margin | box | `10px 20px` | 1.0000 | pass |  | margin--box-02-10px-20px |
| 407 | margin | box | `-10px 0 0 30px` | 1.0000 | pass |  | margin--box-04-10px-0-0-30px |
| 408 | margin | box | `1em` | 1.0000 | pass |  | margin--box-05-1em |
| 409 | margin | box | `5% 0 0 10%` | 1.0000 | pass |  | margin--box-06-5-0-0-10 |
| 410 | margin | box | `0 auto` | 1.0000 | pass |  | margin--box-07-0-auto |
| 411 | margin | flexitem | `0 auto` | 1.0000 | pass |  | margin--flexitem-01-0-auto |
| 412 | margin | flexitem | `auto 0 0 auto` | 1.0000 | pass |  | margin--flexitem-02-auto-0-0-auto |
| 413 | margin | flexitem | `10px 0 0 20px` | 1.0000 | pass |  | margin--flexitem-03-10px-0-0-20px |
| 414 | margin-bottom | box | `0.4em` | 1.0000 | pass |  | margin-bottom--box-02-0-4em |
| 415 | margin-bottom | box | `20px` | 1.0000 | pass |  | margin-bottom--box-03-20px |
| 416 | margin-bottom | box | `-10px` | 1.0000 | pass |  | margin-bottom--box-04-10px |
| 417 | margin-left | box | `30px` | 1.0000 | pass |  | margin-left--box-03-30px |
| 418 | margin-left | box | `10%` | 1.0000 | pass |  | margin-left--box-04-10 |
| 419 | margin-left | box | `-12px` | 1.0000 | pass |  | margin-left--box-05-12px |
| 420 | margin-right | inlinebox | `20px` | 1.0000 | pass |  | margin-right--inlinebox-02-20px |
| 421 | margin-right | inlinebox | `1em` | 1.0000 | pass |  | margin-right--inlinebox-03-1em |
| 422 | margin-right | inlinebox | `5%` | 1.0000 | pass |  | margin-right--inlinebox-04-5 |
| 423 | margin-top | box | `0` | 1.0000 | pass |  | margin-top--box-01-0 |
| 424 | margin-top | box | `calc(var(--u) * 5)` | 1.0000 | pass |  | margin-top--box-02-calc-var-u-5 |
| 425 | margin-top | box | `1em` | 1.0000 | pass |  | margin-top--box-03-1em |
| 426 | margin-top | box | `10%` | 1.0000 | pass |  | margin-top--box-04-10 |
| 427 | margin-top | box | `-8px` | 1.0000 | pass |  | margin-top--box-05-8px |
| 428 | mask-image | maskbox | `none` | 1.0000 | pass |  | mask-image--maskbox-04-none |
| 429 | mask-size | maskbox | `250% 100%` | 1.0000 | pass |  | mask-size--maskbox-02-250-100 |
| 430 | max-height | box | `40px` | 1.0000 | pass |  | max-height--box-01-40px |
| 431 | max-height | box | `20%` | 1.0000 | pass |  | max-height--box-02-20 |
| 432 | max-height | box | `calc(100% - 100px)` | 1.0000 | pass |  | max-height--box-03-calc-100-100px |
| 433 | max-height | box | `3em` | 1.0000 | pass |  | max-height--box-04-3em |
| 434 | max-height | box | `none` | 1.0000 | pass |  | max-height--box-05-none |
| 435 | max-width | box | `80px` | 1.0000 | pass |  | max-width--box-01-80px |
| 436 | max-width | box | `50%` | 1.0000 | pass |  | max-width--box-02-50 |
| 437 | max-width | box | `calc(100% - 180px)` | 1.0000 | pass |  | max-width--box-03-calc-100-180px |
| 438 | max-width | box | `4em` | 1.0000 | pass |  | max-width--box-04-4em |
| 439 | max-width | box | `none` | 1.0000 | pass |  | max-width--box-05-none |
| 440 | min-height | boxsmall | `40px` | 1.0000 | pass |  | min-height--boxsmall-01-40px |
| 441 | min-height | boxsmall | `1.5em` | 1.0000 | pass |  | min-height--boxsmall-02-1-5em |
| 442 | min-height | boxsmall | `1.2em` | 1.0000 | pass |  | min-height--boxsmall-03-1-2em |
| 443 | min-height | boxsmall | `calc(var(--u) * 6.2)` | 1.0000 | pass |  | min-height--boxsmall-04-calc-var-u-6-2 |
| 444 | min-height | boxsmall | `50%` | 1.0000 | pass |  | min-height--boxsmall-05-50 |
| 445 | min-width | boxsmall | `120px` | 1.0000 | pass |  | min-width--boxsmall-01-120px |
| 446 | min-width | boxsmall | `10em` | 1.0000 | pass |  | min-width--boxsmall-02-10em |
| 447 | min-width | boxsmall | `calc(100% + 40px)` | 1.0000 | pass |  | min-width--boxsmall-03-calc-100-40px |
| 448 | min-width | boxsmall | `50%` | 1.0000 | pass |  | min-width--boxsmall-04-50 |
| 449 | opacity | box | `0.8` | 1.0000 | pass |  | opacity--box-03-0-8 |
| 450 | opacity | box | `0` | 1.0000 | pass |  | opacity--box-04-0 |
| 451 | opacity | box | `1` | 1.0000 | pass |  | opacity--box-05-1 |
| 452 | opacity | svg | `0` | 1.0000 | pass |  | opacity--svg-02-0 |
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
