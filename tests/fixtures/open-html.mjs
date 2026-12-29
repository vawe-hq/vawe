import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { EnginePage } from '../../harness/lib/engine-page.mjs';

/** Runs `fn(page)` with `html` open in the engine, 1920x1080 and 10 s long unless `opts` says other. */
export async function withHtml(html, fn, opts = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-html-'));
  fs.writeFileSync(path.join(dir, 'page.html'), html);
  let page;
  try {
    page = await EnginePage.open(path.join(dir, 'page.html'), { width: 1920, height: 1080, duration: 10, ...opts });
    return await fn(page);
  } finally {
    await page?.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
