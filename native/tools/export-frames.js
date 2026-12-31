// Renders every Clawd animation with the real Electron renderer and packs the pixel frames for the native build.
// Run from the repo root: node_modules/electron/dist/electron.exe native/tools/export-frames.js
const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');
const { EMOTES, occasion } = require('../../renderer/emotes');

const ROOT = path.join(__dirname, '..', '..');
const OUT = path.join(__dirname, '..', 'assets', 'clips.bin');

const CODE = ['prep', 'raise', 'hold', 'swing', 'land', 'ears', 'sit', 'typing', 'up', 'carry', 'away', 'relax'];
const STATES = [
  'idle', 'walk', 'surf', 'climb-up', 'climb-pause', 'climb-down', ...CODE.map((p) => `code-${p}`), 'jump', 'soccer', 'think',
  'sleep', 'stretch', 'pat', 'rocket', 'fall', 'fall-scared', 'fall-chute', 'fall-chute-scared', 'land', 'relax',
  'land-chute', 'relax-chute', ...Object.keys(EMOTES),
];

// Runs in the page. Time is set by hand on every animation, so the result does not depend on how fast this machine is.
function capture(name) {
  const gcd = (a, b) => (b ? gcd(b, a % b) : a);
  const canvas = document.getElementById('px');
  const context = canvas.getContext('2d');
  const read = () => { window.PixelRenderer.draw(); return context.getImageData(0, 0, canvas.width, canvas.height).data; };
  const blink = name === 'idle-blink';
  // The ride under a witch hat or a helmet: the rocket frames with the pack hidden and nothing painted on.
  const bare = name === 'rocket-bare';
  const hats = window.PetHats;
  // Thinking with a message showing: the bulb gives way to the text.
  const talk = name === 'talk';
  if (bare) window.PetHats = undefined;
  // Drop every state class first: an animation cancelled for the last state only restarts after it has left the page.
  window.__apply({ state: 'none', facing: 1 });
  document.getAnimations();
  window.__apply({ state: blink ? 'idle' : bare ? 'rocket' : talk ? 'think' : name, facing: 1, careMsg: talk });
  document.body.classList.toggle('hat-witch', bare);
  document.querySelectorAll('.eye').forEach((eye) => eye.classList.toggle('blinking', blink));

  const on = (c) => document.body.classList.contains(c);
  let clip = null, best = 0;
  for (const [key, value] of Object.entries(window.PET_CLIPS)) {
    const parts = key.split('.');
    if (parts.length > best && value.frames?.length && parts.every(on)) { clip = value; best = parts.length; }
  }
  const out = [];
  const push = (ms) => {
    const data = read();
    let key = '';
    for (let i = 0; i < data.length; i += 4) {
      key += data[i + 3] < 128 ? '.' : `#${((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]).toString(16).padStart(6, '0')}`;
      key += ',';
    }
    const last = out[out.length - 1];
    if (last && last.key === key) last.ms += ms; else out.push({ key, ms });
  };
  const animations = document.getAnimations();
  animations.forEach((a) => a.pause());
  let loopAt = 0;

  if (clip) {
    const step = 1000 / (clip.fps || 8);
    const loopFrom = clip.loopFrom || 0;
    for (let i = 0; i < clip.frames.length; i++) {
      window.PET_CLIP_TIME = (i + 0.5) * step;
      if (i === loopFrom) { loopAt = out.length; out.push({ key: null, ms: 0 }); }
      push(Math.round(step));
    }
    window.PET_CLIP_TIME = undefined;
  } else {
    let start = 0, period = 1, end = 0;
    for (const a of animations) {
      const t = a.effect.getComputedTiming();
      if (t.iterations === Infinity) {
        const p = Math.max(10, Math.round((t.duration * (t.direction.startsWith('alternate') ? 2 : 1)) / 10) * 10);
        period = Math.min((period * p) / gcd(period, p), 6000);
        start = Math.max(start, t.delay);
      } else end = Math.max(end, t.delay + t.duration * t.iterations);
    }
    start = Math.round(Math.max(start, end) / 10) * 10;
    const total = start + (period > 1 ? period : 10);
    for (let t = 0; t < total; t += 10) {
      animations.forEach((a) => { a.currentTime = t + 1; });
      if (t === start) { loopAt = out.length; out.push({ key: null, ms: 0 }); }
      push(10);
    }
  }
  // The marker entries only kept the loop start from merging with the frame before it.
  const frames = out.filter((f) => f.key !== null);
  animations.forEach((a) => a.cancel());
  window.PetHats = hats;
  document.body.classList.remove('hat-witch');
  return { frames, loopAt };
}

app.whenReady().then(async () => {
  const win = new BrowserWindow({
    width: 66, height: 66, show: false, frame: false,
    webPreferences: { offscreen: true, contextIsolation: false, sandbox: false, preload: path.join(__dirname, 'export-preload.js') },
  });
  await win.loadFile(path.join(ROOT, 'renderer/index.html'));
  await new Promise((r) => setTimeout(r, 800));

  const colours = ['.'];
  const frameIds = new Map();
  const images = [];
  const clips = [];
  for (const name of [...STATES, 'idle-blink', 'rocket-bare', 'talk']) {
    const { frames, loopAt } = await win.webContents.executeJavaScript(`(${capture})(${JSON.stringify(name)})`);
    const entries = [];
    for (const { key, ms } of frames) {
      if (!frameIds.has(key)) {
        const cells = key.split(',').slice(0, -1).map((c) => {
          if (!colours.includes(c)) colours.push(c);
          return colours.indexOf(c);
        });
        const runs = [];
        for (const cell of cells) {
          if (runs.length && runs[runs.length - 1][1] === cell && runs[runs.length - 1][0] < 255) runs[runs.length - 1][0]++;
          else runs.push([1, cell]);
        }
        frameIds.set(key, images.length);
        images.push(runs.flat());
      }
      entries.push([Math.min(ms, 65535), frameIds.get(key)]);
    }
    clips.push({ name, loopAt: Math.min(loopAt, entries.length - 1), entries });
    console.log(name, entries.length, 'frames, loop from', loopAt);
  }

  // Occasion days for the coming years, so the native build needs no lunar calendar.
  const days = [];
  for (const d = new Date(2026, 0, 1); d.getFullYear() <= 2040; d.setDate(d.getDate() + 1)) {
    const kind = ['noel', 'tet', 'trungthu'].indexOf(occasion(d));
    if (kind >= 0) days.push([d.getFullYear(), d.getMonth() + 1, d.getDate(), kind]);
  }

  const bytes = [];
  const u8 = (v) => bytes.push(v & 255);
  const u16 = (v) => { u8(v); u8(v >> 8); };
  u8(colours.length - 1);
  for (const c of colours.slice(1)) for (const i of [1, 3, 5]) u8(parseInt(c.slice(i, i + 2), 16));
  u16(images.length);
  for (const runs of images) { u16(runs.length); runs.forEach(u8); }
  u16(clips.length);
  for (const clip of clips) {
    u8(clip.name.length);
    [...clip.name].forEach((ch) => u8(ch.charCodeAt(0)));
    u16(clip.loopAt);
    u16(clip.entries.length);
    for (const [ms, frame] of clip.entries) { u16(ms); u16(frame); }
  }
  u16(days.length);
  for (const [year, month, day, kind] of days) { u16(year); u8(month); u8(day); u8(kind); }
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, Buffer.from(bytes));
  console.log(`${images.length} images, ${colours.length - 1} colours, ${days.length} occasion days, ${bytes.length} bytes`);
  app.quit();
});
