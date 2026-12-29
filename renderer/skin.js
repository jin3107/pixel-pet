// Optional external skin: images kept outside the repo (../pet-skins/<state><frame>.png|webp) replace the sprite.
// Only idle is required; a state without its own frames uses idle and moves as a whole (css/skin.css).
// The near-white background connected to the border is hidden at load time; the files themselves are never modified.
// A skin with "framed": true in skin.json draws all of its own motion:
//   { "framed": true, "frameMs": 60, "height": 50, "timing": { "<state>": { "ms": 50, "loopFrom": 3 } }, "use": { "<state>": "<state with frames>" } }
// It may also have frames for "hang" (holding still on a climb) and "talk" (a care message is showing).
(async function () {
  const data = await window.petAPI?.getSkin?.();
  if (!data) return; // Clawd
  const sources = data.states;
  const { framed = false, frameMs = 250, height = 50, timing = {}, use = {} } = data.options;
  document.body.classList.add('skinned'); // hides Clawd while the frames are still decoding
  document.body.classList.toggle('skin-framed', framed);

  // Returns the image with its background removed, and the box of what is left.
  async function cutOut(url) {
    const img = new Image();
    img.src = url;
    await img.decode();
    const W = img.naturalWidth, H = img.naturalHeight;
    const src = document.createElement('canvas');
    src.width = W; src.height = H;
    const sctx = src.getContext('2d');
    sctx.drawImage(img, 0, 0);
    const data = sctx.getImageData(0, 0, W, H);
    const px = data.data;

    const isBackground = (i) => px[i * 4 + 3] < 16 || (px[i * 4] > 232 && px[i * 4 + 1] > 232 && px[i * 4 + 2] > 232);
    const seen = new Uint8Array(W * H);
    const stack = [];
    const visit = (i) => { if (!seen[i] && isBackground(i)) { seen[i] = 1; stack.push(i); } };
    for (let x = 0; x < W; x++) { visit(x); visit((H - 1) * W + x); }
    for (let y = 0; y < H; y++) { visit(y * W); visit(y * W + W - 1); }
    while (stack.length) {
      const i = stack.pop();
      px[i * 4 + 3] = 0;
      const x = i % W;
      if (x > 0) visit(i - 1);
      if (x < W - 1) visit(i + 1);
      if (i >= W) visit(i - W);
      if (i < W * (H - 1)) visit(i + W);
    }
    sctx.putImageData(data, 0, 0);

    // Framed skins are drawn for this canvas: keep the whole picture, empty margins included.
    if (framed) return { src, x0: 0, y0: 0, x1: W - 1, y1: H - 1 };

    let x0 = W, y0 = H, x1 = 0, y1 = 0;
    for (let i = 0; i < W * H; i++) {
      if (px[i * 4 + 3] === 0) continue;
      const x = i % W, y = (i / W) | 0;
      x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
    }
    return { src, x0, y0, x1, y1 };
  }

  const states = {};
  for (const [state, urls] of Object.entries(sources)) states[state] = await Promise.all(urls.map(cutOut));

  // Frames of the same size share one crop box, so the character does not jump between them.
  const boxes = {};
  for (const f of Object.values(states).flat()) {
    const key = `${f.src.width}x${f.src.height}`;
    const u = (boxes[key] ||= { x0: f.x0, y0: f.y0, x1: f.x1, y1: f.y1 });
    u.x0 = Math.min(u.x0, f.x0); u.y0 = Math.min(u.y0, f.y0); u.x1 = Math.max(u.x1, f.x1); u.y1 = Math.max(u.y1, f.y1);
  }
  const boxOf = (f) => boxes[`${f.src.width}x${f.src.height}`];

  const first = boxOf(states.idle[0]);
  if (first.x1 < first.x0) { document.body.classList.remove('skinned', 'skin-framed'); return; }

  const HEIGHT = Math.min(height, 62); // CSS px; the pet window is 66 tall, the rest is room to hop and tilt
  const width = 62; // room for poses wider than idle; frames keep their own proportions
  const dpr = window.devicePixelRatio || 1;
  const skin = document.createElement('canvas');
  skin.id = 'skin';
  skin.width = Math.round(width * dpr);
  skin.height = Math.round(HEIGHT * dpr);
  // Sized from the backing store, so a frame made for this canvas is not resampled.
  skin.style.width = `${skin.width / dpr}px`;
  skin.style.height = `${skin.height / dpr}px`;
  const ctx = skin.getContext('2d');

  const named = [...new Set([...Object.keys(states), ...Object.keys(use)])].filter((s) => s !== 'idle' && s !== 'hang' && s !== 'talk');
  function currentState() {
    const on = (c) => document.body.classList.contains(c);
    if (states.hang && on('hang')) return 'hang';
    if (states.talk && on('care-msg')) return 'talk';
    const s = named.find(on);
    return states[s] ? s : states[use[s]] ? use[s] : null;
  }

  // Every state starts on its first frame and runs on the clock, so a late timer never slows the motion down.
  let shown = null;
  let playing = null;
  let since = 0;
  function paint() {
    const own = currentState();
    const key = own || 'idle';
    const frames = states[key];
    if (key !== playing) { playing = key; since = performance.now(); }
    const { ms = frameMs, loopFrom = 0 } = timing[key] || {};
    let i = Math.floor((performance.now() - since) / ms);
    if (i >= frames.length) i = loopFrom + ((i - frames.length) % (frames.length - loopFrom));
    const f = frames[i];
    document.body.classList.toggle('skin-own', !!own);
    document.body.classList.toggle('emoting', window.PET_EMOTES.some((e) => document.body.classList.contains(e)));
    if (f === shown) return;
    shown = f;
    const b = boxOf(f);
    ctx.clearRect(0, 0, skin.width, skin.height);
    ctx.imageSmoothingEnabled = false;
    const w = b.x1 - b.x0 + 1, h = b.y1 - b.y0 + 1;
    const scale = Math.min(skin.width / w, skin.height / h);
    ctx.drawImage(f.src, b.x0, b.y0, w, h, Math.round((skin.width - w * scale) / 2), Math.round(skin.height - h * scale), Math.round(w * scale), Math.round(h * scale));
  }
  paint();
  setInterval(paint, framed ? 16 : frameMs);

  const box = document.createElement('div');
  box.id = 'skin-box';
  box.appendChild(skin);
  const fx = document.createElement('div');
  fx.id = 'skin-fx';
  fx.innerHTML = '<span></span><span></span><span></span>';
  document.body.append(box, fx);
  window.bindPetGrab?.(skin);
  // Clawd's head zone is hidden with the sprite, so the top of the picture is what gets patted.
  skin.addEventListener('mousemove', (e) => { if (!e.buttons) window.petAPI.setPat(e.offsetY < skin.clientHeight * 0.55); });
})();
