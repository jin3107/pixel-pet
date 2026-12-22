// Frame Lab: step through every animation frame by frame, bake it into hand-editable pixel frames, paint them, play them back.
// Open with `npm run lab` (index.html?lab=1). Loaded by pet.js only in lab mode; it is never part of the running pet.
//
// Two layers:
//   SIM   = the SVG simulation drawn by pixel.js (CSS animations paused and seeked to the scrubber time).
//   CLIPS = hand-drawn frames: window.PET_CLIPS[key] = { fps, palette, frames: [[48 strings of 50 chars]] }, saved to renderer/clips.js
//           through scripts/lab-server.js and played by pixel.js whenever all classes of the key are on <body>.
(function () {
  const COLS = window.PixelRenderer.COLS;
  const ROWS = window.PixelRenderer.ROWS;
  const GROUND_ROW = 44;       // feet bottom edge (y = 55)
  const CENTER_COL = 24;       // sprite centre line (x = 40) is the edge between col 23 and col 24

  const STATES = ['idle', 'walk', 'jump', 'think', 'pat', 'held', 'rocket', 'fall', 'fall-chute', 'fall-scared', 'land', 'relax',
                  'surf', 'climb', 'code', 'soccer', 'sleep', 'stretch', ...window.PET_EMOTES];
  // Body classes each lab state turns on: the clip key is built from these (e.g. fall-chute -> "fall.chute").
  const KEY_OF = { 'fall-chute': 'fall.chute', 'fall-scared': 'fall.scared' };

  const clips = (window.PET_CLIPS = window.PET_CLIPS || {});
  const ui = {};
  const S = {
    state: 'idle', t: 0, dur: 2000, step: 100, playing: false, speed: 1,
    view: 'sim',            // 'sim' | 'clip'
    frame: 0, tool: 'pen', color: '#D87656', mirror: false, onion: true, grid: true, zoom: 12,
    undo: [], saveTimer: 0,
  };

  // ── DOM ────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  const css = `
    body.lab { background:#17171b !important; overflow:auto; color:#d8d8de; font:12px/1.4 system-ui,sans-serif; }
    #lab { position:fixed; inset:0; display:grid; grid-template-columns:210px 1fr 230px; gap:0; z-index:99; background:#17171b; }
    #lab * { box-sizing:border-box; }
    #lab .col { padding:10px; overflow:auto; border-right:1px solid #2b2b33; }
    #lab .col:last-child { border:0; border-left:1px solid #2b2b33; }
    #lab h3 { margin:12px 0 6px; font-size:11px; letter-spacing:.06em; text-transform:uppercase; color:#8d8d99; }
    #lab button, #lab input, #lab select { background:#25252d; color:#d8d8de; border:1px solid #3a3a45; border-radius:4px; padding:3px 7px; font:inherit; }
    #lab button { cursor:pointer; } #lab button:hover { background:#30303a; } #lab button.on { background:#D87656; color:#111; border-color:#D87656; }
    #lab .row { display:flex; gap:4px; flex-wrap:wrap; align-items:center; margin:4px 0; }
    #lab .states button { flex:1 0 45%; text-align:left; }
    #lab input[type=range] { width:100%; padding:0; }
    #lab input[type=number] { width:62px; }
    #stage { display:flex; flex-direction:column; align-items:center; padding:10px; overflow:auto; }
    #view { image-rendering:pixelated; background:#101013; border:1px solid #2b2b33; cursor:crosshair; touch-action:none; }
    #info { margin:6px 0; color:#8d8d99; min-height:1.4em; }
    #strip { display:flex; flex-direction:column; gap:6px; }
    #strip canvas { image-rendering:pixelated; width:100%; background:#101013; border:2px solid #2b2b33; cursor:pointer; }
    #strip canvas.cur { border-color:#D87656; }
    #pal { display:flex; flex-wrap:wrap; gap:3px; }
    #pal i { width:20px; height:20px; border:2px solid #17171b; cursor:pointer; outline:1px solid #3a3a45; }
    #pal i.cur { outline:2px solid #fff; }
    #px { z-index:98 !important; }
  `;
  const style = document.createElement('style');
  style.textContent = css;
  document.head.appendChild(style);
  document.body.classList.add('lab');

  const root = document.createElement('div');
  root.id = 'lab';
  root.innerHTML = `
    <div class="col" id="left">
      <h3>Animation (sim)</h3><div class="states row" id="states"></div>
      <h3>Time</h3>
      <input type="range" id="t" min="0" max="2000" value="0">
      <div class="row"><button id="prev">◀ step</button><button id="play">▶ play</button><button id="next">step ▶</button></div>
      <div class="row">step <input type="number" id="stepMs" value="100" min="10" step="10"> ms · length <input type="number" id="durMs" value="2000" min="100" step="100"> ms</div>
      <div class="row">speed <select id="speed"><option value="1">1×</option><option value="0.5">½×</option><option value="0.25">¼×</option></select></div>
      <div id="timeInfo" style="color:#8d8d99"></div>
      <h3>View</h3>
      <div class="row"><button id="vSim" class="on">Simulation</button><button id="vClip">My frames</button></div>
      <div class="row"><label><input type="checkbox" id="grid" checked> grid</label><label><input type="checkbox" id="onion" checked> onion skin</label></div>
      <div class="row">zoom <input type="number" id="zoom" value="12" min="4" max="24"></div>
      <h3>Pet size (real)</h3><canvas id="real" style="image-rendering:pixelated;background:#101013;border:1px solid #2b2b33"></canvas>
    </div>
    <div id="stage"><canvas id="view"></canvas><div id="info"></div></div>
    <div class="col" id="right">
      <h3>Clip</h3>
      <div class="row">key <input id="key" size="14"></div>
      <div class="row">fps <input type="number" id="fps" value="8" min="1" max="30"></div>
      <div class="row"><button id="bake">Bake sim → frames</button></div>
      <div class="row"><button id="snap">+ frame from sim</button><button id="blank">+ blank</button></div>
      <div class="row"><button id="dup">Duplicate</button><button id="del">Delete</button></div>
      <div class="row"><button id="left1">◀ move</button><button id="right1">move ▶</button><button id="delclip">Delete clip</button></div>
      <h3>Tools</h3>
      <div class="row"><button id="pen" class="on">Pen</button><button id="erase">Erase</button><button id="fill">Fill</button><button id="pick">Pick</button></div>
      <div class="row"><label><input type="checkbox" id="mirror"> mirror L/R</label><button id="undoBtn">Undo</button></div>
      <h3>Colour</h3><div id="pal"></div>
      <div class="row"><input type="color" id="col" value="#d87656"><button id="addcol">Add colour</button></div>
      <h3>Frames</h3><div id="strip"></div>
      <div class="row"><button id="save">Save to clips.js</button><span id="saved" style="color:#8d8d99"></span></div>
    </div>`;
  document.body.appendChild(root);
  const $ = (id) => root.querySelector('#' + id);
  const view = $('view'), vctx = view.getContext('2d');
  const real = $('real'), rctx = real.getContext('2d');

  // ── helpers ────────────────────────────────────────────────────────────────────────────────────────────────────────────
  const px = () => document.getElementById('px');
  const keyOf = () => KEY_OF[S.state] || S.state;
  const clip = () => clips[$('key').value.trim()];
  const emptyRows = () => Array.from({ length: ROWS }, () => '.'.repeat(COLS));
  const hex2 = (n) => n.toString(16).padStart(2, '0');
  const rgb2hex = (r, g, b) => '#' + hex2(r) + hex2(g) + hex2(b);
  const hex2rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

  function setSim(time) {
    S.t = Math.max(0, time);
    window.PET_CLIP_OFF = true; window.PET_CLIP_TIME = undefined;
    document.getAnimations().forEach((a) => { try { a.pause(); a.currentTime = S.t; } catch (_) {} });
    window.PixelRenderer.stylesChanged();
    window.PixelRenderer.draw();
  }

  function applyLabState(name) {
    S.state = name;
    window.PET_CLIP_OFF = true;
    window.__labApply({ state: name, facing: 1, careMsg: false });
    $('key').value = keyOf();
    S.frame = 0;
    setSim(0);
    ui.states.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.s === name));
    refreshClipUi();
  }

  // The canvas of pixel.js -> palette rows. Colours are matched exactly; new ones are appended to the clip palette.
  function grabSim(c) {
    const cv = px();
    const d = cv.getContext('2d').getImageData(0, 0, COLS, ROWS).data;
    const rows = [];
    for (let y = 0; y < ROWS; y++) {
      let row = '';
      for (let x = 0; x < COLS; x++) {
        const o = (y * COLS + x) * 4;
        if (d[o + 3] < 128) { row += '.'; continue; }
        const h = rgb2hex(d[o], d[o + 1], d[o + 2]);
        let i = c.palette.indexOf(h);
        if (i < 0) { i = c.palette.length; c.palette.push(h); }
        row += i.toString(36);
      }
      rows.push(row);
    }
    return rows;
  }

  function ensureClip() {
    const k = $('key').value.trim();
    if (!k) return null;
    if (!clips[k]) clips[k] = { fps: Number($('fps').value) || 8, palette: [], frames: [] };
    return clips[k];
  }

  // Undo works on whole clips: a snapshot before every change (paint stroke, bake, add/delete/move frame, delete clip).
  function remember() {
    const k = $('key').value.trim();
    S.undo.push([k, clips[k] ? JSON.stringify(clips[k]) : null, S.frame]);
    if (S.undo.length > 100) S.undo.shift();
  }

  function scheduleSave() {
    clearTimeout(S.saveTimer);
    $('saved').textContent = 'unsaved…';
    S.saveTimer = setTimeout(save, 800);
  }
  async function save() {
    try {
      const r = await fetch('/clips', { method: 'PUT', body: JSON.stringify(clips, (k, v) => (v?.builtin ? undefined : v)) });
      $('saved').textContent = r.ok ? 'saved ' + new Date().toLocaleTimeString() : 'save failed';
    } catch (e) { $('saved').textContent = 'no server: run npm run lab'; }
  }

  // ── rendering ──────────────────────────────────────────────────────────────────────────────────────────────────────────
  function drawCells(ctx, rows, palette, alpha, zoom) {
    ctx.globalAlpha = alpha;
    for (let y = 0; y < rows.length; y++) for (let x = 0; x < COLS; x++) {
      const ch = rows[y][x];
      if (ch === '.') continue;
      ctx.fillStyle = palette[parseInt(ch, 36)];
      ctx.fillRect(x * zoom, y * zoom, zoom, zoom);
    }
    ctx.globalAlpha = 1;
  }

  function render() {
    const z = S.zoom;
    view.width = COLS * z; view.height = ROWS * z;
    vctx.imageSmoothingEnabled = false;
    vctx.clearRect(0, 0, view.width, view.height);
    const c = clip();
    if (S.view === 'sim') {
      window.PET_CLIP_OFF = true;
      vctx.drawImage(px(), 0, 0, COLS * z, ROWS * z);
    } else if (c && c.frames.length) {
      const f = Math.min(S.frame, c.frames.length - 1);
      if (S.onion && f > 0) drawCells(vctx, c.frames[f - 1], c.palette, 0.3, z);
      drawCells(vctx, c.frames[f], c.palette, 1, z);
    }
    if (S.grid) {
      vctx.strokeStyle = 'rgba(255,255,255,.07)'; vctx.lineWidth = 1; vctx.beginPath();
      for (let x = 0; x <= COLS; x++) { vctx.moveTo(x * z + .5, 0); vctx.lineTo(x * z + .5, ROWS * z); }
      for (let y = 0; y <= ROWS; y++) { vctx.moveTo(0, y * z + .5); vctx.lineTo(COLS * z, y * z + .5); }
      vctx.stroke();
    }
    vctx.strokeStyle = 'rgba(120,200,255,.55)'; vctx.beginPath();
    vctx.moveTo(0, GROUND_ROW * z + .5); vctx.lineTo(COLS * z, GROUND_ROW * z + .5);
    vctx.moveTo(CENTER_COL * z + .5, 0); vctx.lineTo(CENTER_COL * z + .5, ROWS * z);
    vctx.stroke();

    // real size preview: 2 device px per cell, playing the clip when there is one
    const rz = 2;
    real.width = COLS * rz; real.height = ROWS * rz; real.style.width = COLS * rz / (devicePixelRatio || 1) + 'px';
    real.style.height = ROWS * rz / (devicePixelRatio || 1) + 'px';
    rctx.imageSmoothingEnabled = false;
    if (S.view === 'clip' && c && c.frames.length) drawCells(rctx, c.frames[Math.min(S.frame, c.frames.length - 1)], c.palette, 1, rz);
    else rctx.drawImage(px(), 0, 0, COLS * rz, ROWS * rz);

    $('t').max = S.dur; $('t').value = Math.min(S.t, S.dur);
    $('timeInfo').textContent = `t = ${Math.round(S.t)} ms · frame ${Math.round(S.t / S.step)} (step ${S.step} ms)`;
  }

  function refreshClipUi() {
    const c = clip();
    const strip = $('strip'); strip.innerHTML = '';
    if (c) {
      $('fps').value = c.fps;
      c.frames.forEach((rows, i) => {
        const t = document.createElement('canvas'); t.width = COLS; t.height = ROWS;
        drawCells(t.getContext('2d'), rows, c.palette, 1, 1);
        t.className = i === S.frame ? 'cur' : ''; t.title = 'frame ' + i;
        t.onclick = () => { S.frame = i; S.view = 'clip'; syncView(); refreshClipUi(); render(); };
        strip.appendChild(t);
      });
    }
    const pal = $('pal'); pal.innerHTML = '';
    (c ? c.palette : []).forEach((h) => {
      const i = document.createElement('i'); i.style.background = h; i.title = h;
      if (h.toLowerCase() === S.color.toLowerCase()) i.className = 'cur';
      i.onclick = () => { S.color = h; $('col').value = h; refreshClipUi(); };
      pal.appendChild(i);
    });
    $('info').textContent = c ? `${c.frames.length} frame(s) in "${$('key').value}"` : `no clip "${$('key').value}" yet — Bake or add a frame`;
  }
  function syncView() {
    $('vSim').classList.toggle('on', S.view === 'sim'); $('vClip').classList.toggle('on', S.view === 'clip');
  }

  // ── painting ───────────────────────────────────────────────────────────────────────────────────────────────────────────
  function paletteIndex(c, hex) {
    let i = c.palette.indexOf(hex);
    if (i < 0) { i = c.palette.length; c.palette.push(hex); }
    return i.toString(36);
  }
  function setCell(rows, x, y, ch) {
    if (x < 0 || y < 0 || x >= COLS || y >= ROWS) return;
    rows[y] = rows[y].slice(0, x) + ch + rows[y].slice(x + 1);
  }
  function flood(rows, x, y, ch) {
    const from = rows[y][x]; if (from === ch) return;
    const st = [[x, y]];
    while (st.length) {
      const [cx, cy] = st.pop();
      if (cx < 0 || cy < 0 || cx >= COLS || cy >= ROWS || rows[cy][cx] !== from) continue;
      setCell(rows, cx, cy, ch); st.push([cx + 1, cy], [cx - 1, cy], [cx, cy + 1], [cx, cy - 1]);
    }
  }
  function paintAt(e, first) {
    const key = $('key').value.trim(); if (!key) return;
    if (S.view !== 'clip') {
      // First click from the simulation: take what is on screen as frame 1 (never a blank frame), then paint on it.
      if (!first) return;
      const had = clips[key] && clips[key].frames.length;
      remember();
      const c0 = ensureClip();
      if (!had) { window.PET_CLIP_OFF = true; window.PixelRenderer.draw(); c0.frames.push(grabSim(c0)); S.frame = 0; scheduleSave(); }
      S.view = 'clip'; syncView(); refreshClipUi(); render();
      if (had) return;                                    // existing frames: this click only switches to them, the next one paints
    }
    const c = ensureClip(); if (!c) return;
    if (!c.frames.length) { remember(); c.frames.push(emptyRows()); S.frame = 0; }
    const r = view.getBoundingClientRect();
    const x = Math.floor((e.clientX - r.left) / r.width * COLS), y = Math.floor((e.clientY - r.top) / r.height * ROWS);
    if (x < 0 || y < 0 || x >= COLS || y >= ROWS) return;
    const rows = c.frames[S.frame];
    $('info').textContent = `col ${x} · row ${y} · ${(x - CENTER_COL) * 3.75 + 40}u, ${(y - GROUND_ROW) * 3.75 + 55}u`;
    if (first) remember();
    const put = (xx, yy, ch) => { setCell(rows, xx, yy, ch); if (S.mirror) setCell(rows, 47 - xx, yy, ch); };
    if (S.tool === 'pick') {
      const ch = rows[y][x]; if (ch !== '.') { S.color = c.palette[parseInt(ch, 36)]; $('col').value = S.color; S.tool = 'pen'; syncTools(); refreshClipUi(); }
    } else if (S.tool === 'fill') {
      if (first) { const ch = paletteIndex(c, S.color); flood(rows, x, y, ch); if (S.mirror) flood(rows, 47 - x, y, ch); }
    } else put(x, y, S.tool === 'erase' ? '.' : paletteIndex(c, S.color));
    scheduleSave(); render();
  }
  function syncTools() { ['pen', 'erase', 'fill', 'pick'].forEach((t) => $(t).classList.toggle('on', S.tool === t)); }

  // ── wiring ─────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ui.states = $('states');
  STATES.forEach((s) => { const b = document.createElement('button'); b.textContent = s; b.dataset.s = s; b.onclick = () => { applyLabState(s); const c = clip(); S.view = c && c.frames.length ? 'clip' : 'sim'; syncView(); refreshClipUi(); render(); }; ui.states.appendChild(b); });

  $('t').oninput = (e) => { setSim(Number(e.target.value)); render(); };   // time only drives the simulation; it never changes the view
  $('stepMs').onchange = (e) => { S.step = Math.max(10, Number(e.target.value) || 100); };
  $('durMs').onchange = (e) => { S.dur = Math.max(100, Number(e.target.value) || 2000); };
  $('speed').onchange = (e) => { S.speed = Number(e.target.value); };
  $('prev').onclick = () => { setSim(S.t - S.step); render(); };
  $('next').onclick = () => { setSim(S.t + S.step); render(); };
  $('play').onclick = () => { S.playing = !S.playing; $('play').textContent = S.playing ? '❚❚ pause' : '▶ play'; };
  $('vSim').onclick = () => { S.view = 'sim'; syncView(); render(); };
  $('vClip').onclick = () => { S.view = 'clip'; syncView(); render(); };
  $('grid').onchange = (e) => { S.grid = e.target.checked; render(); };
  $('onion').onchange = (e) => { S.onion = e.target.checked; render(); };
  $('zoom').onchange = (e) => { S.zoom = Math.min(24, Math.max(4, Number(e.target.value) || 12)); render(); };
  $('mirror').onchange = (e) => { S.mirror = e.target.checked; };
  ['pen', 'erase', 'fill', 'pick'].forEach((t) => { $(t).onclick = () => { S.tool = t; syncTools(); }; });
  $('col').oninput = (e) => { S.color = e.target.value; };
  $('addcol').onclick = () => { const c = ensureClip(); if (c) { paletteIndex(c, S.color); refreshClipUi(); scheduleSave(); } };
  $('key').onchange = () => { S.frame = 0; refreshClipUi(); render(); };
  $('fps').onchange = (e) => { const c = clip(); if (c) { c.fps = Math.max(1, Number(e.target.value) || 8); scheduleSave(); } };
  $('save').onclick = save;

  $('snap').onclick = () => {
    remember(); const c = ensureClip(); if (!c) return;
    window.PET_CLIP_OFF = true; window.PixelRenderer.draw();
    c.frames.splice(S.frame + (c.frames.length ? 1 : 0), 0, grabSim(c));
    S.frame = Math.min(c.frames.length - 1, S.frame + (c.frames.length > 1 ? 1 : 0));
    refreshClipUi(); scheduleSave(); render();
  };
  $('bake').onclick = () => {
    const c = ensureClip(); if (!c) return;
    if (c.frames.length && !confirm('Replace the existing frames of "' + $('key').value + '"?')) return;
    remember(); c.frames = []; c.fps = Math.round(1000 / S.step);
    $('fps').value = c.fps;
    for (let t = 0; t < S.dur; t += S.step) { setSim(t); c.frames.push(grabSim(c)); }
    setSim(S.t); S.frame = 0; S.view = 'clip'; syncView(); refreshClipUi(); scheduleSave(); render();
  };
  $('blank').onclick = () => { remember(); const c = ensureClip(); if (!c) return; c.frames.splice(S.frame + 1, 0, emptyRows()); S.frame = c.frames.length > 1 ? S.frame + 1 : 0; S.view = 'clip'; syncView(); refreshClipUi(); scheduleSave(); render(); };
  $('dup').onclick = () => { const c = clip(); if (!c || !c.frames.length) return; remember(); c.frames.splice(S.frame + 1, 0, c.frames[S.frame].slice()); S.frame++; refreshClipUi(); scheduleSave(); render(); };
  $('del').onclick = () => { const c = clip(); if (!c || !c.frames.length) return; remember(); c.frames.splice(S.frame, 1); S.frame = Math.max(0, Math.min(S.frame, c.frames.length - 1)); refreshClipUi(); scheduleSave(); render(); };
  $('left1').onclick = () => { const c = clip(); if (!c || S.frame < 1) return; remember(); [c.frames[S.frame - 1], c.frames[S.frame]] = [c.frames[S.frame], c.frames[S.frame - 1]]; S.frame--; refreshClipUi(); scheduleSave(); render(); };
  $('right1').onclick = () => { const c = clip(); if (!c || S.frame >= c.frames.length - 1) return; remember(); [c.frames[S.frame + 1], c.frames[S.frame]] = [c.frames[S.frame], c.frames[S.frame + 1]]; S.frame++; refreshClipUi(); scheduleSave(); render(); };
  $('delclip').onclick = () => { const k = $('key').value.trim(); if (clips[k] && confirm('Delete the whole clip "' + k + '"? The pet goes back to the simulation.')) { remember(); delete clips[k]; S.frame = 0; refreshClipUi(); scheduleSave(); render(); } };
  const undo = () => {
    const u = S.undo.pop(); if (!u) return;
    if (u[1] === null) delete clips[u[0]]; else clips[u[0]] = JSON.parse(u[1]);
    $('key').value = u[0]; S.frame = u[2];
    const c = clips[u[0]]; if (!c || !c.frames.length) { S.view = 'sim'; syncView(); }
    refreshClipUi(); scheduleSave(); render();
  };
  $('undoBtn').onclick = undo;

  root.addEventListener('click', (e) => { if (e.target.tagName === 'BUTTON') e.target.blur(); });
  $('t').addEventListener('keydown', (e) => e.preventDefault());   // arrows / , . belong to frame stepping, not to the slider
  let down = false;
  view.onpointerdown = (e) => { down = true; view.setPointerCapture(e.pointerId); paintAt(e, true); };
  view.onpointermove = (e) => {
    if (down && S.tool !== 'fill' && S.tool !== 'pick') return paintAt(e, false);
    const r = view.getBoundingClientRect();
    const x = Math.floor((e.clientX - r.left) / r.width * COLS), y = Math.floor((e.clientY - r.top) / r.height * ROWS);
    if (x >= 0 && y >= 0 && x < COLS && y < ROWS) $('info').textContent = `col ${x} · row ${y} · ${(x - CENTER_COL) * 3.75 + 40}u, ${(y - GROUND_ROW) * 3.75 + 55}u`;
  };
  view.onpointerup = () => { down = false; };
  addEventListener('keydown', (e) => {
    if (e.target.tagName === 'INPUT' && !['range', 'checkbox', 'color', 'button'].includes(e.target.type)) return;
    if ((e.ctrlKey || e.metaKey) && e.key === 'z') { e.preventDefault(); undo(); }
    else if (e.key === ',' || e.key === 'ArrowLeft') { S.view === 'clip' ? (S.frame = Math.max(0, S.frame - 1), refreshClipUi(), render()) : $('prev').click(); }
    else if (e.key === '.' || e.key === 'ArrowRight') { const c = clip(); S.view === 'clip' && c ? (S.frame = Math.min(c.frames.length - 1, S.frame + 1), refreshClipUi(), render()) : $('next').click(); }
    else if (e.key === ' ') { e.preventDefault(); $('play').click(); }
    else if (e.key === 'p') { S.tool = 'pen'; syncTools(); } else if (e.key === 'e') { S.tool = 'erase'; syncTools(); }
    else if (e.key === 'f') { S.tool = 'fill'; syncTools(); } else if (e.key === 'i') { S.tool = 'pick'; syncTools(); }
  });

  // playback: sim time advances, or the clip frames loop at their fps
  let last = performance.now();
  setInterval(() => {
    const now = performance.now(), dt = (now - last) * S.speed; last = now;
    if (S.playing) {
      if (S.view === 'sim') { setSim((S.t + dt) % S.dur); }
      else { const c = clip(); if (c && c.frames.length) { S.clipT = (S.clipT || 0) + dt; S.frame = Math.floor(S.clipT / 1000 * c.fps) % c.frames.length; refreshClipUi(); } }
    } else if (S.view === 'sim') { window.PET_CLIP_OFF = true; window.PixelRenderer.draw(); }
    render();
  }, 33);

  window.__lab = { S, clips, applyLabState, setSim, render, grabSim };
  applyLabState('idle');
  render();
})();
