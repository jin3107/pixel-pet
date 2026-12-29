// Accessories, painted on top of the finished pixel canvas so they work for every pose: simulated, clip or held.
// Each rect is [x, y, width, height, colour] in grid cells, measured from the top-left corner of the torso (16 cells wide).
(function () {
  const HATS = {
    witch: [
      [-3, -2, 22, 2, '#3A245C'], [2, -5, 12, 3, '#6E44A8'], [2, -4, 12, 1, '#FFCB2E'], [3, -7, 9, 2, '#6E44A8'],
      [3, -9, 6, 2, '#6E44A8'], [1, -10, 5, 2, '#6E44A8'], [0, -9, 2, 2, '#3A245C'],
    ],
    helmet: [
      [2, -6, 12, 1, '#22B39B'], [0, -5, 16, 2, '#22B39B'], [-1, -3, 18, 3, '#22B39B'], [-1, -3, 3, 3, '#15806F'],
      [7, -6, 3, 6, '#FFFFFF'], [-2, 0, 20, 1, '#3B4A63'], [-1, 1, 1, 6, '#3B4A63'], [16, 1, 1, 6, '#3B4A63'],
    ],
    beanie: [
      [6, -8, 4, 3, '#FFF0D6'], [2, -5, 12, 2, '#DE3E4E'], [0, -3, 16, 2, '#DE3E4E'], [0, -1, 16, 2, '#FFF0D6'],
      ...[1, 4, 7, 10, 13].map((x) => [x, -1, 1, 2, '#AA283E']),
    ],
  };
  const TORSO = 16;
  const CAPE = '#5A3FA0', FOLD = '#3A245C', CLASP = '#FFCB2E';

  // The cape hangs behind the pet, so it only fills empty cells; the tie across the chest goes over the body.
  function cape(paint, flip) {
    const flutter = document.body.classList.contains('walk') ? Math.floor(performance.now() / 160) % 2 : 0;
    for (let row = 4; row <= 14; row++) {
      const spread = 2 + Math.floor((row - 4) / 2.5);
      const back = spread + (row > 9 ? flutter : 0); // the side away from where it walks swings out
      const left = -(flip ? spread : back), right = TORSO + (flip ? back : spread);
      paint(left, row, right - left, 1, row === 14 ? FOLD : CAPE, false);
      paint(left, row, 1, 1, FOLD, false);
      paint(right - 1, row, 1, 1, FOLD, false);
    }
    paint(0, 9, TORSO, 1, FOLD, true);
    paint(7, 9, 2, 2, CLASP, true);
  }
  // The knit hat comes with a matching scarf: a band below the face and a short tail.
  function scarf(paint, flip) {
    const [main, stripe] = ['#FFF0D6', '#DE3E4E'];
    const wave = document.body.classList.contains('walk') ? Math.floor(performance.now() / 160) % 2 : 0;
    const side = (x, y, w, h, c) => paint(flip ? TORSO - x - w : x, y, w, h, c); // written for facing right
    side(-1, 9, TORSO + 2, 2, main);
    for (let x = 1; x < TORSO; x += 4) side(x, 9, 2, 2, stripe);
    side(1, 11, 3, 2, main); side(1, 11 + wave, 3, 1, stripe); side(1, 13, 1, 1, stripe); side(3, 13, 1, 1, stripe);
  }
  const MIN_RUN = 12; // shorter runs of body colour are arms, legs or small props

  const isBody = (d, i) => d[i + 3] > 0 && d[i] > 170 && d[i + 1] > 90 && d[i + 1] < 140 && d[i + 2] > 60 && d[i + 2] < 115;
  const isEye = (d, i) => d[i + 3] > 0 && d[i] < 40 && d[i + 1] < 40 && d[i + 2] < 40;

  // Top-left cell of the torso: the first row holding a long enough run of body colour.
  function findHead(d, cols, rows) {
    for (let y = 0; y < rows; y++) {
      let run = 0;
      for (let x = 0; x <= cols; x++) {
        if (x < cols && isBody(d, (y * cols + x) * 4)) { run++; continue; }
        if (run >= MIN_RUN) return { x: Math.round(x - run / 2 - TORSO / 2), y };
        run = 0;
      }
    }
    return null;
  }

  // ctx holds the finished frame at one canvas pixel per cell. Accessories cover the pet and empty space, never a prop.
  function draw(ctx, cols, rows, flip) {
    const on = (c) => document.body.classList.contains(c);
    const name = Object.keys(HATS).find((hat) => on(`hat-${hat}`));
    if ((!name && !on('cape')) || on('chute') || on('collapse')) return;
    const d = ctx.getImageData(0, 0, cols, rows).data;
    const head = findHead(d, cols, rows);
    if (!head) return;
    // x, y are cells from the torso's top-left corner; with onPet false only empty cells are filled.
    const paint = (x, y, w, h, colour, onPet = true) => {
      ctx.fillStyle = colour;
      for (let cy = head.y + y; cy < head.y + y + h; cy++) {
        for (let cx = head.x + x; cx < head.x + x + w; cx++) {
          if (cx < 0 || cy < 0 || cx >= cols || cy >= rows) continue;
          const i = (cy * cols + cx) * 4;
          if (d[i + 3] === 0 || (onPet && (isBody(d, i) || isEye(d, i)))) ctx.fillRect(cx, cy, 1, 1);
        }
      }
    };
    if (on('cape') && name !== 'helmet') (name === 'beanie' ? scarf : cape)(paint, flip); // the helmet goes alone
    if (name) for (const [x, y, w, h, colour] of HATS[name]) paint(flip ? TORSO - x - w : x, y, w, h, colour);
  }

  window.PetHats = { draw };
})();
