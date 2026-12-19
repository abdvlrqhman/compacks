// Builds the logo files in assets/brand. The other images: hero.mjs (hero / social preview), art.mjs (diagrams),
// chart.mjs (benchmark chart), shots.sh (CLI screenshots). Run: cd scripts && npm install && node brand.mjs
import { markGlyphs, png, save, svg, tile } from './lib.mjs'

const mark = save('brand/compacks-mark.svg', svg(128, 128, tile()))
png(mark, mark.replace('.svg', '.png'), 512, 512)
save('brand/compacks-mark-mono.svg', svg(110, 110, markGlyphs()))
