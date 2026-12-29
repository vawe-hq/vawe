// templates/README.md: one picture and one line per template, written from the cards.   node harness/lib/template-gallery.mjs
import fs from 'node:fs';
import path from 'node:path';
import { isMain } from './is-main.mjs';
import { CATEGORIES } from './template-card.mjs';

const ROOT = path.resolve(import.meta.dirname, '../../templates');
const COLUMNS = 3;

const picture = (c) => `<a href="${c.id}/preview.mp4"><img src="${c.id}/poster.webp" width="280" alt="${c.title}: ${c.summary.replaceAll('"', "'")}"></a>`;
const caption = (c) => `**[${c.id}](${c.id}/)**, ${c.length} s, ${c.aspect}<br>${c.summary}`;
const row = (cells) => `| ${[...cells, ...Array(COLUMNS - cells.length).fill('')].join(' | ')} |`;

function grid(cards) {
  const lines = [row([]), `|${'---|'.repeat(COLUMNS)}`];
  for (let i = 0; i < cards.length; i += COLUMNS) {
    const part = cards.slice(i, i + COLUMNS);
    lines.push(row(part.map(picture)), row(part.map(caption)));
  }
  return lines.join('\n');
}

export function gallery(cards) {
  const sections = CATEGORIES.map(({ id, label }) => [label, cards.filter((c) => c.category === id)]).filter(([, of]) => of.length);
  return `# Templates

${cards.length} films you can copy, free to use. Each one is a \`page.html\` with its fonts, pictures and recorded sounds. Click a
picture to play the film.

\`\`\`bash
npm install github:vawe-hq/vawe
npx vawe new my-film --template swiss-concert
npx vawe dev films/my-film/page.html
\`\`\`

\`new\` prints the words, colours and pictures to change. \`CREDITS.md\` in each template names the source and the
licence of every file.

${sections.map(([label, of]) => `## ${label}\n\n${grid(of)}`).join('\n\n')}
`;
}

export const readCards = (root = ROOT) => fs.readdirSync(root).filter((d) => fs.existsSync(path.join(root, d, 'template.json'))).sort()
  .map((d) => JSON.parse(fs.readFileSync(path.join(root, d, 'template.json'), 'utf8')));

if (isMain(import.meta.url)) fs.writeFileSync(path.join(ROOT, 'README.md'), gallery(readCards()));
