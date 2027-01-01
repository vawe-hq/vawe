import test from 'node:test';
import assert from 'node:assert/strict';
import { probeEntries } from '../../harness/lib/ffprobe.mjs';

test('probeEntries reads the same pairs from LF and from the CRLF ffprobe prints on Windows', () => {
  const pairs = [['width', '160'], ['avg_frame_rate', '60/1'], ['duration', 'N/A'], ['duration', '2.000000']];
  const text = pairs.map((p) => p.join('=')).join('\n');
  assert.deepEqual(probeEntries(`${text}\n`), pairs);
  assert.deepEqual(probeEntries(`${text.replaceAll('\n', '\r\n')}\r\n`), pairs);
  assert.deepEqual(probeEntries(''), []);
});
