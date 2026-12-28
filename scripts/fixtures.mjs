// Makes a test library of short songs in many formats (needs ffmpeg)
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const ff = (args) => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args]);
const tone = (f, secs) => ['-f', 'lavfi', '-i', `sine=frequency=${f}:duration=${secs}:sample_rate=96000`];
const meta = (m) => Object.entries(m).flatMap(([k, v]) => ['-metadata', `${k}=${v}`]);

export function makeLibrary(root, { secs = 4 } = {}) {
  if (fs.existsSync(path.join(root, '.listo'))) return root;
  fs.rmSync(root, { recursive: true, force: true });
  const art = path.join(root, '_arte');
  fs.mkdirSync(art, { recursive: true });
  const covers = [['ambar', 'c=0xc98a2b'], ['azul', 'c=0x2b5fc9'], ['gris', 'c=0x777777'], ['verde', 'c=0x2f9d6a']];
  for (const [n, c] of covers) {
    ff(['-f', 'lavfi', '-i', `color=${c}:s=600x600`, '-f', 'lavfi', '-i', 'color=c=0x1a1a1a:s=300x300', '-filter_complex', '[0][1]overlay=150:150', '-frames:v', '1', path.join(art, n + '.png')]);
  }
  const album = (dir, a, tracks, codec, ext, extra = [], cover = null) => {
    fs.mkdirSync(path.join(root, dir), { recursive: true });
    tracks.forEach((title, i) => {
      const out = path.join(root, dir, `${String(i + 1).padStart(2, '0')} ${title}.${ext}`);
      const pic = cover && ['mp3', 'flac', 'm4a'].includes(ext) ? ['-i', path.join(art, cover + '.png'), '-map', '0:a', '-map', '1:v', '-disposition:v', 'attached_pic', ...(ext === 'mp3' ? ['-id3v2_version', '3'] : []), '-c:v', ext === 'm4a' ? 'png' : 'png'] : [];
      ff([...tone(220 + i * 110, secs), ...pic, ...meta({ title, artist: a.artist, album_artist: a.artist, album: a.album, date: a.year, track: `${i + 1}/${tracks.length}`, genre: a.genre || 'Rock' }), '-c:a', codec, ...extra, out]);
    });
  };
  album('Artista Uno/Prueba Uno (2001)', { artist: 'Artista Uno', album: 'Prueba Uno', year: 2001 }, ['Mañana', 'Río abajo', 'Luz de agosto', 'Final'], 'flac', 'flac', ['-sample_fmt', 's32', '-ar', '96000'], 'ambar');
  album('Artista Dos/Segundo disco', { artist: 'Artista Dos', album: 'Segundo disco', year: 2015, genre: 'Pop' }, ['Uno', 'Dos', 'Tres'], 'libmp3lame', 'mp3', ['-b:a', '320k', '-ar', '44100'], 'azul');
  album('Artista Dos/Tercero', { artist: 'Artista Dos', album: 'Tercero', year: 2019 }, ['Alfa', 'Beta'], 'aac', 'm4a', ['-b:a', '256k', '-ar', '48000'], 'verde');
  album('Artista Tres/Gris', { artist: 'Artista Tres', album: 'Gris', year: 1999 }, ['Niebla', 'Ceniza'], 'alac', 'm4a', ['-ar', '44100']);
  fs.copyFileSync(path.join(art, 'gris.png'), path.join(root, 'Artista Tres/Gris/cover.png'));
  const fmt = path.join(root, 'Formatos');
  fs.mkdirSync(fmt, { recursive: true });
  const one = [
    ['wav', 'pcm_s24le', ['-ar', '96000']], ['aiff', 'pcm_s16be', ['-ar', '44100']], ['ogg', 'libvorbis', ['-ar', '44100']],
    ['opus', 'libopus', ['-ar', '48000']], ['wma', 'wmav2', ['-ar', '44100']], ['wv', 'wavpack', ['-ar', '48000']],
    ['tta', 'tta', ['-ar', '44100']], ['mka', 'flac', ['-ar', '48000']], ['ac3', 'ac3', ['-ar', '48000']], ['mp2', 'mp2', ['-ar', '48000']]
  ];
  one.forEach(([ext, codec, extra], i) => {
    ff([...tone(330 + i * 40, secs), ...meta({ title: `Prueba ${ext.toUpperCase()}`, artist: 'Formatos', album: 'Todos los formatos', track: i + 1 }), '-c:a', codec, ...extra, path.join(fmt, `${ext}.${ext}`)]);
  });
  // A damaged file
  fs.writeFileSync(path.join(fmt, 'dañado.mp3'), Buffer.from('ID3\u0003\u0000\u0000\u0000\u0000\u0000\u0000esto no es audio'.repeat(40)));
  fs.writeFileSync(path.join(root, 'Artista Uno/Prueba Uno (2001)/01 Mañana.lrc'), '[00:00.50]Primera línea de prueba\n[00:02.00]Segunda línea\n[00:03.20]Tercera\n');
  fs.rmSync(art, { recursive: true, force: true });
  fs.writeFileSync(path.join(root, '.listo'), '');
  return root;
}

if (import.meta.url === `file://${process.argv[1]}`) console.log(makeLibrary(process.argv[2] || '/tmp/melo-prueba/musica'));
