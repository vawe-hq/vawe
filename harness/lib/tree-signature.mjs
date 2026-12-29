// One hash of every file under some folders, so a cache can tell an unchanged page from an edited one.
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';

const CONTENT_HASH_CAP = 2 * 1024 * 1024;

// Size and mtime of every file under the dirs (any edit to the page folder or to core/ changes it), or with
// `content` the bytes of files <= 2 MB (and stat for huge video/audio assets): a checkout, rebase or touch then leaves it alone.
export function treeSignature(dirs, { content = false } = {}) {
  const h = createHash('sha1');
  const walk = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      if (e.name === 'node_modules' || e.name.startsWith('.')) continue;
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else {
        const st = fs.statSync(p);
        if (content && st.size <= CONTENT_HASH_CAP) h.update(`${p}:`).update(fs.readFileSync(p)).update(';');
        else h.update(`${p}:${st.size}:${st.mtimeMs};`);
      }
    }
  };
  for (const d of dirs) if (fs.existsSync(d)) walk(d);
  return h.digest('hex');
}
