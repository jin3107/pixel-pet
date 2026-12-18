// Clawd carried by the mouse. The pose depends on how the pointer moves, so it is built here instead of in CSS: the body and
// legs trail behind the drag (rows shift more the lower they are), the arms flap between level and raised while moving, and
// the legs take turns kicking. Coordinates are sprite pixels: x from the centre line, y up from the ground (negative is up).
// pixel.js paints these rects like any other part of the sprite.
(function () {
  const CELL = 3.75;                        // one sprite pixel; the torso is 16x12 of them
  const ORIGIN = { x: 40, y: 55 };          // sprite centre line / ground line
  const BEATS_PER_SECOND = 12;
  const BODY = '#D87656';
  const EYE = '#000000';
  const POOL = 56;

  let rects = [];
  let active = false;
  let facing = 1;
  let pointer = null;                       // last pointer sample: { x, y, t }
  const velocity = { x: 0, y: 0 };          // screen px per second
  let lean = 0;                             // sprite pixels, follows a damped spring so the body swings
  let leanSpeed = 0;
  let last = 0;
  let used = 0;

  const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);

  function put(fill, x, y, w, h) {
    const r = rects[used++];
    r.setAttribute('x', ORIGIN.x + x * CELL);
    r.setAttribute('y', ORIGIN.y + y * CELL);
    r.setAttribute('width', w * CELL);
    r.setAttribute('height', h * CELL);
    r.setAttribute('fill', fill);
  }

  // A block drawn row by row so it can lean: nothing moves at the head, everything from the hips down moves the full amount.
  function slab(x, y, w, h) {
    for (let row = y; row < y + h; row++) {
      const share = clamp(Math.floor((row + 16) / 4) / 3, 0, 1);
      put(BODY, x + Math.round(lean * share), row, w, 1);
    }
  }

  function render(seconds) {
    used = 0;
    carried(seconds);
    for (let i = used; i < rects.length; i++) rects[i].setAttribute('fill', 'none');
  }

  function carried(seconds) {
    const beat = Math.floor(seconds * BEATS_PER_SECOND);
    const moving = Math.abs(velocity.x) + Math.abs(velocity.y) > 120;
    const armTop = moving ? [-12, -19][beat % 2] : -12;
    const armHeight = armTop < -16 ? 6 : 4;
    const legs = moving || beat % 14 < 2 ? [[5, 3, 5, 3], [3, 5, 3, 5]][beat % 2] : [4, 5, 5, 4];
    const look = clamp(Math.round((velocity.x * facing) / 350), -1, 1) + Math.round(lean / 8);

    slab(-8, -16, 16, 12);
    slab(-12, armTop, 4, armHeight);
    slab(8, armTop, 4, armHeight);
    [-8, -4, 2, 6].forEach((x, i) => slab(x, -4, 2, legs[i]));
    for (const x of [-6, 4]) put(EYE, x + look, moving ? -15 : -14, 2, moving ? 3 : 2);
  }

  function frame(t) {
    if (!active) return;
    requestAnimationFrame(frame);
    const dt = Math.min((t - last) / 1000, 0.05);
    last = t;
    if (!(dt > 0)) return;
    // the pointer has stopped: let the speed die away
    if (!pointer || t - pointer.t > 40) {
      const k = Math.exp(-12 * dt);
      velocity.x *= k;
      velocity.y *= k;
    }
    const target = clamp(-velocity.x * facing * 0.009, -4, 4);
    leanSpeed += ((target - lean) * 130 - leanSpeed * 9) * dt;
    lean += leanSpeed * dt;
    render((window.PET_CLIP_TIME ?? t) / 1000);
  }

  window.ClawdPose = {
    // Call before PixelRenderer.start(), which collects the rects once.
    attach(group) {
      const g = document.createElementNS('http://www.w3.org/2000/svg', 'g');
      g.id = 'pose';
      rects = Array.from({ length: POOL }, () => g.appendChild(document.createElementNS(g.namespaceURI, 'rect')));
      rects.forEach((r) => r.setAttribute('fill', 'none'));
      group.appendChild(g);
    },
    update(isHeld, dir) {
      facing = dir;
      if (isHeld === active || !rects.length) return;
      active = isHeld;
      if (!active) return;
      velocity.x = velocity.y = lean = leanSpeed = 0;
      pointer = null;
      last = performance.now();
      render((window.PET_CLIP_TIME ?? last) / 1000);
      requestAnimationFrame(frame);
    },
    // Screen coordinates: the window follows the cursor, so window-relative ones would barely change.
    move(x, y) {
      const t = performance.now();
      if (pointer) {
        const dt = Math.max(t - pointer.t, 8) / 1000;
        velocity.x += ((x - pointer.x) / dt - velocity.x) * 0.35;
        velocity.y += ((y - pointer.y) / dt - velocity.y) * 0.35;
      }
      pointer = { x, y, t };
    },
  };
})();
