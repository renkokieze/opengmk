// Lists a game's folder for the web player: node make-manifest.mjs <game dir> <out.json> [file to leave out ...]
// Writes { files: [...] } with paths relative to the folder, "/"-separated. Leave out the player's own
// saves (e.g. save_data_main.ini) so the game starts fresh for everyone.
import { readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [dir, out, ...skip] = process.argv.slice(2);
if (!dir || !out) { console.error('usage: node make-manifest.mjs <game dir> <out.json> [skip ...]'); process.exit(1); }
const leaveOut = new Set(skip.map((s) => s.toLowerCase()));
const files = [];
(function walk(d, rel) {
  for (const e of readdirSync(d, { withFileTypes: true })) {
    const r = rel ? `${rel}/${e.name}` : e.name;
    if (leaveOut.has(r.toLowerCase())) continue;
    if (e.isDirectory()) walk(join(d, e.name), r);
    else files.push(r);
  }
})(dir, '');
files.sort();
writeFileSync(out, JSON.stringify({ files }) + '\n');
console.log(`${files.length} files -> ${out}`);
