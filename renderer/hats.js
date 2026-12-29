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
  // Flight: the witch rides a broom and the helmet pilots a small plane, in place of the rocket pack (hidden in css/states.css).
  // Both are written for facing right, like the scarf, and sit in front of the pet's lower half.
  const BROOM = [
    [-3, 12, 24, 2, '#8A5A2B'], [21, 11, 3, 2, '#8A5A2B'], [-4, 11, 2, 4, '#DE3E4E'],
    [-7, 10, 3, 6, '#E8B84B'], [-9, 9, 2, 3, '#E8B84B'], [-9, 13, 2, 4, '#E8B84B'], [-8, 12, 1, 1, '#B98526'],
    [-7, 11, 3, 1, '#B98526'], [-7, 14, 3, 1, '#B98526'],
  ];
  const PLANE = [
    [-6, 4, 3, 6, '#22B39B'], [-8, 4, 2, 3, '#15806F'], // tail fin
    [-6, 9, 26, 5, '#22B39B'], [-3, 14, 21, 1, '#15806F'], [20, 9, 2, 5, '#FFFFFF'], [-6, 11, 26, 1, '#FFFFFF'],
    [3, 12, 10, 3, '#FFCB2E'], [5, 15, 9, 1, '#B98526'], // wing
    [22, 11, 1, 1, '#3B4A63'], [1, 15, 1, 2, '#3B4A63'], [15, 15, 1, 2, '#3B4A63'], [0, 17, 3, 1, '#3B4A63'], [14, 17, 3, 1, '#3B4A63'],
  ];
  const GLITTER = ['#FFCB2E', '#FFF6C2', '#FF7AC6', '#6FD8FF'];

  // Sparks shed by the bristles: they drift back and sink, so the trail reads the same flying level or falling.
  function glitter(side) {
    const now = performance.now() / 70;
    for (let i = 0; i < 14; i++) {
      const age = (now + i * 5.3) % 14;
      const x = -10 - Math.round(age * 0.4) - (i % 3 === 2 ? 1 : 0);
      const y = 9 + ((i * 5) % 7) + Math.round(age * 0.55);
      const colour = GLITTER[i % GLITTER.length];
      side(x, y, 1, 1, colour, false);
      if (age < 5 && i % 3 === 0) { side(x - 1, y, 3, 1, colour, false); side(x, y - 1, 1, 3, colour, false); }
    }
  }
  // Small exhaust puffs from the tail: each one grows once, rises a little and is gone.
  function smoke(side) {
    const now = performance.now() / 90;
    for (let i = 0; i < 5; i++) {
      const age = (now + i * 2.4) % 12;
      const size = age < 3 || age > 9 ? 1 : 2;
      side(-9 - Math.round(age * 0.5), 11 - Math.round(age / 3) + (i % 2), size, size, age < 6 ? '#B4B4BA' : '#D6D6DC', false);
    }
  }

  // The knit canopy: rows of stitches in a darker shade of each stripe.
  function knit(ctx, cols, rows) {
    const d = ctx.getImageData(0, 0, cols, rows).data;
    const shade = { '222,62,78': '#AA283E', '255,240,214': '#E2C79C' };
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        const i = (y * cols + x) * 4;
        const dark = d[i + 3] > 0 && shade[`${d[i]},${d[i + 1]},${d[i + 2]}`];
        if (dark && (x + (y % 2) * 2) % 4 === 0) { ctx.fillStyle = dark; ctx.fillRect(x, y, 1, 1); }
      }
    }
  }

  const MIN_RUN = 12; // shorter runs of body colour are arms, legs or small props

  const isBody = (d, i) => d[i + 3] > 0 && d[i] > 170 && d[i + 1] > 90 && d[i + 1] < 140 && d[i + 2] > 60 && d[i + 2] < 115;
  const isEye = (d, i) => d[i + 3] > 0 && d[i] < 40 && d[i + 1] < 40 && d[i + 2] < 40;

  const isString = (d, i) => d[i] === 119 && d[i + 1] === 119 && d[i + 2] === 124; // parachute lines run behind the hat
  const CANOPY_ROWS = 20; // an open canopy stays above this row, and its own orange must not be taken for the torso

  // Top-left cell of the torso: the first row holding a long enough run of body colour.
  function findHead(d, cols, rows, from) {
    for (let y = from; y < rows; y++) {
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
    if (!name && (!on('cape') || on('collapse'))) return;
    if (name === 'beanie' && (on('chute') || on('collapse'))) knit(ctx, cols, rows);
    const d = ctx.getImageData(0, 0, cols, rows).data;
    const head = findHead(d, cols, rows, on('chute') ? CANOPY_ROWS : 0);
    if (!head) return;
    // x, y are cells from the torso's top-left corner; with onPet false only empty cells are filled.
    const paint = (x, y, w, h, colour, onPet = true) => {
      ctx.fillStyle = colour;
      for (let cy = head.y + y; cy < head.y + y + h; cy++) {
        for (let cx = head.x + x; cx < head.x + x + w; cx++) {
          if (cx < 0 || cy < 0 || cx >= cols || cy >= rows) continue;
          const i = (cy * cols + cx) * 4;
          if (d[i + 3] === 0 || (onPet && (isBody(d, i) || isEye(d, i) || isString(d, i)))) ctx.fillRect(cx, cy, 1, 1);
        }
      }
    };
    const side = (x, y, w, h, c, onPet) => paint(flip ? TORSO - x - w : x, y, w, h, c, onPet);
    const flying = on('rocket') && (name === 'witch' || name === 'helmet');
    if (flying) (name === 'witch' ? glitter : smoke)(side);
    if (on('cape') && name !== 'helmet') (name === 'beanie' ? scarf : cape)(paint, flip); // the helmet goes alone
    if (flying) {
      // A vehicle goes in front of everything, arms and legs included.
      for (const [x, y, w, h, colour] of name === 'witch' ? BROOM : PLANE) {
        ctx.fillStyle = colour;
        ctx.fillRect(head.x + (flip ? TORSO - x - w : x), head.y + y, w, h);
      }
      if (name === 'helmet') side(22, Math.floor(performance.now() / 60) % 2 ? 8 : 11, 1, 4, '#8C8C8C', false); // propeller
    }
    if (name) for (const [x, y, w, h, colour] of HATS[name]) side(x, y, w, h, colour);
  }

  window.PetHats = { draw };
})();
