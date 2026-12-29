// Pixel-grid renderer.
//
// The SVG in #creature (plus states.css / keyframes.css) stays the simulation: it keeps running, keeps receiving the mouse, and
// is hidden with opacity 0. Every frame this file reads where each <rect> really is on screen (transforms and animations
// included) and repaints it on a small canvas where ONE CANVAS PIXEL = ONE GRID CELL (CELL user units). Rect edges are rounded
// to whole cells and painted with fillRect, never anti-aliased, so shapes are hard pixels and anything that glides smoothly in
// the SVG moves in whole-cell jumps. The canvas is then shown with nearest-neighbour scaling at a whole number of DEVICE pixels
// per cell, so every cell is identical on screen at any DPI.
//
// Add ?pixel=0 to the page URL to see the raw SVG instead.

(function () {
  const params = new URLSearchParams(location.search);
  if (params.get('pixel') === '0') return;

  const CELL = 3.75;                                 // user units per grid cell: half of the 7.5-unit cell the real Clawd (12x8) is built on
  // Grid origin = top-left of the canvas. x and y both sit 2.5 past a multiple of 3.75, so every 7.5-unit cell edge of the sprites
  // (columns x = 10 + 7.5k, rows y = -5 + 7.5j, feet on y = 55) is also a cell edge here. It is a little outside the #creature
  // viewBox (-52 -54 184 120).
  // The parachute reaches up to y = -106, far above the #creature viewBox, so the canvas starts higher than the viewBox does.
  const VB = { x: -50, y: -110, w: 187.5, h: 180 };
  const COLS = Math.round(VB.w / CELL);              // 50
  const ROWS = Math.round(VB.h / CELL);              // 48
  const ANCHOR = { x: 40, y: 55 };                   // sprite centre line / ground line: keeps its screen position unchanged
  const FRAME_MS = 30;

  let svg = null;
  let canvas = null;
  let ctx = null;
  let items = [];                                    // { el, fill, chain, clip }
  let fillsDirty = true;
  const clipPaths = new Map();                       // clip-path id -> Path2D in grid space
  const opacityOf = new Map();                       // refilled every frame
  const hiddenOf = new Map();                        // refilled every frame: element has display: none itself

  function opacity(el) {
    let v = opacityOf.get(el);
    if (v === undefined) {
      v = parseFloat(getComputedStyle(el).opacity);
      opacityOf.set(el, v);
    }
    return v;
  }

  // getBoundingClientRect() cannot be used to spot display: none: Chromium 126 (Electron 31) still returns a size for a rect inside
  // a hidden group, which made every prop of every state draw at once. The computed display of the element and its ancestors is reliable.
  function isHidden(el) {
    let v = hiddenOf.get(el);
    if (v === undefined) {
      v = getComputedStyle(el).display === 'none';
      hiddenOf.set(el, v);
    }
    return v;
  }

  // Rounds an SVG clipPath polygon (M/L/Z with absolute coordinates) to whole cells so the clip edge is as hard as the rects.
  function clipPathFor(id) {
    if (clipPaths.has(id)) return clipPaths.get(id);
    let path = null;
    const d = svg.querySelector(`#${id} path`)?.getAttribute('d');
    if (d) {
      path = new Path2D();
      const nums = d.match(/-?\d+(?:\.\d+)?|[MLZ]/g) || [];
      for (let i = 0; i < nums.length; i++) {
        const c = nums[i];
        if (c === 'Z') { path.closePath(); continue; }
        const x = Math.round((parseFloat(nums[++i]) - VB.x) / CELL);
        const y = Math.round((parseFloat(nums[++i]) - VB.y) / CELL);
        if (c === 'M') path.moveTo(x, y); else path.lineTo(x, y);
      }
    }
    clipPaths.set(id, path);
    return path;
  }

  function collect() {
    items = [];
    svg.querySelectorAll('rect').forEach((el) => {
      if (el.closest('defs, clipPath')) return;
      const chain = [el];
      let clip = null;
      for (let p = el.parentElement; p && p !== svg; p = p.parentElement) {
        if (p.tagName.toLowerCase() === 'g') chain.push(p);
        const m = (p.getAttribute('clip-path') || '').match(/url\(#([^)]+)\)/);
        if (m) clip = m[1];
      }
      // Local geometry in the rect's own user space; where it ends up is read from its CTM each frame.
      const g = { x: el.x.baseVal.value, y: el.y.baseVal.value, w: el.width.baseVal.value, h: el.height.baseVal.value };
      items.push({ el, g, fill: null, chain, clip });
    });
    fillsDirty = true;
  }

  function refreshFills() {
    for (const it of items) {
      const f = getComputedStyle(it.el).fill;
      it.fill = f === 'none' || /^rgba\(.*,\s*0\)$/.test(f) ? null : f;
    }
    fillsDirty = false;
  }

  function layout(ctm) {
    // Whole device pixels per cell, so no cell is ever wider than its neighbour.
    const dpr = window.devicePixelRatio || 1;
    const scale = Math.max(1, Math.round(CELL * ctm.a * dpr));
    const cssCell = scale / dpr;
    const snap = (v) => Math.round(v * dpr) / dpr;
    const left = snap(ctm.e + ANCHOR.x * ctm.a - ((ANCHOR.x - VB.x) / CELL) * cssCell);
    const top = snap(ctm.f + ANCHOR.y * ctm.d - ((ANCHOR.y - VB.y) / CELL) * cssCell);
    const s = canvas.style;
    s.left = `${left}px`;
    s.top = `${top}px`;
    s.width = `${COLS * cssCell}px`;
    s.height = `${ROWS * cssCell}px`;
  }

  // Hand-drawn clips (renderer/clips.js, edited in the Frame Lab): { "<class>[.<class>]": { fps, loopFrom, palette: ["#rrggbb"], frames: [[48 rows
  // of 50 chars; '.' = empty, '0'..'9a'..'z' = palette index]] } }. When every class of a key is on <body>, the clip is painted instead
  // of the simulated rects (the longest matching key wins). window.PET_CLIP_OFF turns this off; window.PET_CLIP_TIME (ms) pins the frame.
  function activeClip() {
    const clips = window.PET_CLIPS;
    if (!clips || window.PET_CLIP_OFF) return null;
    let best = null, bestLen = 0;
    for (const key in clips) {
      const parts = key.split('.');
      if (parts.length > bestLen && clips[key].frames && clips[key].frames.length && parts.every((c) => document.body.classList.contains(c))) {
        best = clips[key]; bestLen = parts.length;
      }
    }
    return best;
  }

  // A clip starts at frame 0 when it takes over, plays through, then repeats from loopFrom (the last index = hold the pose).
  let playing = null, playingSince = 0;
  function paintClip(clip) {
    if (clip !== playing) { playing = clip; playingSince = performance.now(); }
    const t = window.PET_CLIP_TIME ?? performance.now() - playingSince;
    const n = clip.frames.length;
    let i = Math.floor((t / 1000) * (clip.fps || 8));
    const loopFrom = clip.loopFrom || 0;
    if (i >= n) i = loopFrom + ((i - n) % (n - loopFrom));
    // Clips are drawn facing right; mirror around the sprite centre line when the pet faces left.
    const flip = document.getElementById('flip-group')?.style.transform.includes('-1');
    const mirror = Math.round(((ANCHOR.x - VB.x) / CELL) * 2) - 1;
    const rows = clip.frames[i];
    for (let y = 0; y < rows.length; y++) {
      const row = rows[y];
      for (let x = 0; x < row.length; x++) {
        const ch = row[x];
        if (ch === '.') continue;
        ctx.fillStyle = clip.palette[parseInt(ch, 36)];
        ctx.fillRect(flip ? mirror - x : x, y, 1, 1);
      }
    }
  }

  function draw() {
    const ctm = svg.getScreenCTM();
    if (!ctm) return;
    layout(ctm);
    if (fillsDirty) refreshFills();
    const clip = activeClip();
    const facingLeft = !!document.getElementById('flip-group')?.style.transform.includes('-1');
    if (clip) { ctx.clearRect(0, 0, COLS, ROWS); paintClip(clip); window.PetHats?.draw(ctx, COLS, ROWS, facingLeft); return; }
    playing = null;
    opacityOf.clear();
    hiddenOf.clear();
    ctx.clearRect(0, 0, COLS, ROWS);

    for (const it of items) {
      let visible = !isHidden(it.el);
      if (visible) for (const el of it.chain) if (isHidden(el) || opacity(el) < 0.5) { visible = false; break; }
      if (!visible) continue;

      // Where the rect's centre is on screen and how much it is scaled, with the rotation thrown away: a rotated limb keeps
      // its size and just shifts to where its centre moved, so it stays a clean rectangle instead of a rotated blob.
      const m = it.el.getScreenCTM();
      if (!m) continue;
      // Geometry and fill are read live from the computed style: states.css reshapes arms with x/y/width/height and animates fills
      // (arm-sip, cp-*), none of which shows up in the attributes read once by collect().
      const cs = getComputedStyle(it.el);
      const f = cs.fill;
      if (f === 'none' || /^rgba\(.*,\s*0\)$/.test(f)) continue;
      const g = {
        x: parseFloat(cs.x), y: parseFloat(cs.y), w: parseFloat(cs.width), h: parseFloat(cs.height),
      };
      if (!(g.w >= 0) || !(g.h >= 0) || Number.isNaN(g.x) || Number.isNaN(g.y)) { g.x = it.g.x; g.y = it.g.y; g.w = it.g.w; g.h = it.g.h; }
      const lx = g.x + g.w / 2;
      const ly = g.y + g.h / 2;
      const cx = (m.a * lx + m.c * ly + m.e - ctm.e) / ctm.a;       // user units of the root <svg>
      const cy = (m.b * lx + m.d * ly + m.f - ctm.f) / ctm.d;
      const hw = (g.w * Math.hypot(m.a, m.b)) / ctm.a / 2;
      const hh = (g.h * Math.hypot(m.c, m.d)) / ctm.d / 2;
      const x0 = Math.round((cx - hw - VB.x) / CELL);
      const y0 = Math.round((cy - hh - VB.y) / CELL);
      const x1 = Math.max(x0 + 1, Math.round((cx + hw - VB.x) / CELL));
      const y1 = Math.max(y0 + 1, Math.round((cy + hh - VB.y) / CELL));

      const clip = it.clip && clipPathFor(it.clip);
      if (clip) { ctx.save(); ctx.clip(clip); }
      ctx.fillStyle = f;
      ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
      if (clip) ctx.restore();
    }
    window.PetHats?.draw(ctx, COLS, ROWS, facingLeft);
  }

  let last = 0;
  function frame(t) {
    requestAnimationFrame(frame);
    if (t - last < FRAME_MS) return;
    last = t;
    draw();
  }

  // pet.js calls this once the sprite markup is in #creature, and again whenever the state classes change (fills can depend on them).
  window.PixelRenderer = {
    start(creature) {
      svg = creature;
      canvas = document.createElement('canvas');
      canvas.id = 'px';
      canvas.width = COLS;
      canvas.height = ROWS;
      ctx = canvas.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      document.body.appendChild(canvas);
      document.body.classList.add('px');
      collect();
      requestAnimationFrame(frame);
    },
    stylesChanged() { fillsDirty = true; },
    draw,
    COLS,
    ROWS,
  };
})();
