// Downloads mpv for Windows from the official builds linked from mpv.io, checks its SHA-256
// and puts mpv.exe in vendor/mpv. Usage: node scripts/get-mpv.mjs (needs 7-Zip)
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// Pinned version: to change it, update these three lines (SHA-256 of the .7z)
const VERSION = '0.41.0';
const URL = `https://downloads.sourceforge.net/project/mpv-player-windows/release/mpv-${VERSION}-x86_64.7z`;
const SHA256 = 'ef86fde0959d789d77a3ad7c3c2dca51c6999695363f493a6154f2c518634c0f';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const out = path.join(root, 'vendor', 'mpv');
const exe = path.join(out, 'mpv.exe');
const stamp = path.join(out, '.version');

if (fs.existsSync(exe) && fs.existsSync(stamp) && fs.readFileSync(stamp, 'utf8').trim() === SHA256) {
  console.log(`mpv ${VERSION} is already in vendor/mpv`);
  process.exit(0);
}

console.log(`Downloading mpv ${VERSION}…`);
const res = await fetch(URL, { redirect: 'follow', headers: { 'User-Agent': 'fudaastra-build' } });
if (!res.ok) throw new Error(`download failed: HTTP ${res.status}`);
const buf = Buffer.from(await res.arrayBuffer());
const got = createHash('sha256').update(buf).digest('hex');
if (got !== SHA256) throw new Error(`the download does not match (SHA-256 ${got}); not used`);

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'mpv-'));
const archive = path.join(tmp, 'mpv.7z');
fs.writeFileSync(archive, buf);
const sevenZip = process.platform === 'win32' && !hasCmd('7z') ? 'C:\\Program Files\\7-Zip\\7z.exe' : '7z';
execFileSync(sevenZip, ['e', '-y', `-o${tmp}`, archive, 'mpv.exe'], { stdio: 'ignore' });
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(path.join(tmp, 'mpv.exe'), exe);
fs.writeFileSync(stamp, SHA256 + '\n');
fs.rmSync(tmp, { recursive: true, force: true });
console.log(`Done: vendor/mpv/mpv.exe (mpv ${VERSION}, SHA-256 verified)`);

function hasCmd(name) {
  try { execFileSync(process.platform === 'win32' ? 'where' : 'which', [name], { stdio: 'ignore' }); return true; } catch { return false; }
}
