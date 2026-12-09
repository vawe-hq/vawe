Pinned fonts for the generic families, so frames do not depend on the machine.

| family | files | licence | source |
|---|---|---|---|
| sans-serif | Liberation Sans 2.x Regular and Bold | SIL OFL 1.1, `LICENSE-Liberation.txt` | pdfjs-dist 5.3.31 `standard_fonts` |
| serif | Fraunces | SIL OFL 1.1 | Fontsource |
| monospace | DejaVu Sans Mono Regular and Bold | Bitstream Vera, `LICENSE-DejaVu.txt` | matplotlib 3.11.2 `mpl-data/fonts/ttf` |

The `.woff` files hold the TrueType tables unchanged, zlib-compressed in WOFF 1.0.
Chrome on macOS draws these families in Helvetica, Times and Menlo. Liberation Sans has the advance widths of Helvetica, and DejaVu Sans Mono those of Menlo.
`src/fonts.rs` gives each face the line metrics that Chrome gives the macOS font.
