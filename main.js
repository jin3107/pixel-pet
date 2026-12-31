const { app, BrowserWindow, screen, Tray, Menu, ipcMain, dialog, nativeTheme, powerMonitor } = require('electron');
const fs = require('fs');
const path = require('path');
const {
  DEFAULT_GREETINGS, loadConfig, saveConfig, greetingsFor, storeBrainKey, brainKeyFor, envBrainKey, migrateLegacyConfig,
} = require('./config');
const awareness = require('./awareness');
const brain = require('./brain');
const updates = require('./updates');

if (!app.requestSingleInstanceLock()) {
  app.quit();
  process.exit(0);
}

migrateLegacyConfig(path.join(app.getPath('appData'), 'clawd-pet'), app.getPath('userData'));

app.disableHardwareAcceleration();
// Memory: fold the GPU process into main, share one renderer between windows, and cap V8's heap (the pet is tiny).
app.commandLine.appendSwitch('in-process-gpu');
app.commandLine.appendSwitch('renderer-process-limit', '1');
app.commandLine.appendSwitch('js-flags', '--max-old-space-size=48');

const PET_W = 66;
const PET_H = 66; // sprite is bottom-aligned; the height above the pet is headroom for the open parachute (it reaches ~160 units up)
const PET_BODY_H = 42; // the part of the window the pet itself fills (dodging only reacts to the cursor there, not in the empty headroom)
// Transparent rows under the sprite's feet inside the window; the pad pushes the window below the work area so the feet
// land on the taskbar edge.
const GROUND_PAD = 4;
const WALK_SPEED = 1.6;
const SURF_SPEED = 4.5;
const SKATE_SPEED = 2;
const SKATE_STOP_FRAMES = 17; // the clip's last half second, where it stands still
const ROCKET_CHANCE = 0.2;   // share of releases that launch the rocket pack
const ROCKET_SPEED = 10;     // px per tick
const ROCKET_WARMUP = 8;     // ticks of ignition before lift-off
// Landing timings measured from the real pet (12 beats a second, one tick here is 30 ms): a rocket lands with a 2-beat squash,
// a parachute with 4 (squash, then wide eyes while the canopy settles); both then relax for 5 beats.
const LAND_FRAMES_ROCKET = 6;
const LAND_FRAMES_CHUTE = 11;
const RELAX_FRAMES = 14;
const ROCKET_MIN_DIST = 250; // random destination is at least this far from the release point
const CLIMB_SPEED = 1.2;
const CLIMB_H = 90;
const AFK_MS = 12000;

let petConfig = null;
let CARE_MESSAGES = [];
let CARE_MIN_MS = 60 * 60 * 1000;
let CARE_MAX_MS = 75 * 60 * 1000;
const LOGIN_START_DELAY_MS = 45 * 1000;
const SETTINGS_W = 560;
const SETTINGS_H = 620;
const BUBBLE_W = 220;
// Rows of the pixel grid from the ground to the top of Clawd's raised claw in the talking pose: the text goes above it.
const TALK_ROWS = 22;

const { EMOTES, RANDOM, durationMs, occasion } = require('./renderer/emotes');

const EMOTE_NAMES = Object.keys(EMOTES);
const FAST_MS = 30;
const SLOW_MS = 150;
const STATIONARY = new Set(['idle', 'jump', 'code', 'soccer', 'pat', 'think', 'sleep', 'stretch', ...EMOTE_NAMES]);
STATIONARY.delete('skate'); // glides along the taskbar, so it needs the fast tick

let win;
let bubbleWin;
let tray;
let careBubbleActive = false;
let currentX = 0;
let currentY = 0;
let targetX = 0;
let facing = 1;
let state = 'idle';
let frames = 60;
let climbPhase = 'up';
let codePhase = 'prep';
let fallChute = false;
let fallScared = false;
let landChute = false; // the soft landing in progress came from a parachute (collapsing canopy, longer squash)
let fallSoft = false; // this fall ends in a soft landing (parachute or rocket): squash, then relax
let rocketX = 0;
let rocketY = 0;
let rocketWarm = 0;
let lastX = -1;
let lastY = -1;
let lastSentState = null;
let lastSentFacing = null;
let lastSentCareMsg = null;
let scheduledDelay = FAST_MS;

let dragging = false;
let dragOffX = 0;
let dragOffY = 0;
let vy = 0;
let patting = false;
let lastCursor = { x: 0, y: 0 };
let lastCursorMove = Date.now();
let tickN = 0;
let fleeing = false;
let activity = 'other'; // latest category from the awareness observer

const MIRROR_TRICK = { coding: 'code' };
const MUSIC_TRICKS = ['dance', 'hula', 'sway']; // taken in turn while music plays
let musicTurn = 0;
const MIRROR_CHANCE = 0.7;
// States that are safe to cut short; think (bubble), fall, climb, held and pat are left to finish.
const REACT_INTERRUPTIBLE = new Set(['idle', 'walk', 'jump', 'soccer', 'surf', 'code', 'stretch', ...EMOTE_NAMES]);

// Clawd dozes off after this long without any mouse or keyboard input, and stretches when the input comes back.
const SLEEP_AFTER_S = 180;
const STRETCH_FRAMES = 200; // one pass of the 72-frame, 12fps clip

// Seated coding, frame-accurate to the real sprite (see states.css): hard-cut poses in this order. one frame here is
// FAST_MS (30ms), and tick() shortens its delay so the one- and two-frame poses keep their length.
const CODE_NEXT = {
  prep: 'raise', raise: 'hold', hold: 'swing', swing: 'land', land: 'ears', ears: 'sit', sit: 'typing',
  typing: 'up', up: 'carry', carry: 'away', away: 'relax',
};
const CODE_PHASE_FRAMES = {
  prep: 14, raise: 3, hold: 6, swing: 3, land: 6, ears: 3, sit: 3, up: 3, carry: 3, away: 9, relax: 3,
};
const codePhaseFrames = (phase) => (phase === 'typing' ? 250 + Math.random() * 250 : CODE_PHASE_FRAMES[phase]);

const DODGE_MARGIN = 8;
const DODGE_DIST = 260;
const DODGEABLE = new Set(['idle', 'code', 'jump', 'soccer', 'think', 'walk', ...EMOTE_NAMES]);
DODGEABLE.delete('skate');

function workArea() {
  return screen.getPrimaryDisplay().workArea;
}

// Matches --bg in ui.css so the settings/picker windows do not flash white before the page paints in dark mode.
function uiBackground() {
  return nativeTheme.shouldUseDarkColors ? '#202020' : '#F3F3F3';
}

function baseY() {
  const wa = workArea();
  return wa.y + wa.height - PET_H + GROUND_PAD;
}

function clampX(x) {
  const wa = workArea();
  return Math.min(Math.max(x, wa.x), wa.x + wa.width - PET_W);
}

function createWindow() {
  const wa = workArea();
  currentX = wa.x + wa.width / 2 - PET_W / 2;
  currentY = baseY();

  win = new BrowserWindow({
    width: PET_W,
    height: PET_H,
    x: Math.round(currentX),
    y: Math.round(currentY),
    transparent: true,
    backgroundColor: '#00000000',
    frame: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    resizable: false,
    focusable: false,
    hasShadow: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
    },
  });

  win.setAlwaysOnTop(true, 'screen-saver');
  win.setIgnoreMouseEvents(true, { forward: true });
  win.loadFile(path.join(__dirname, 'renderer', 'index.html'));

  startIdle();
  scheduledDelay = FAST_MS;
  setTimeout(tick, scheduledDelay);
}

// The bubble window is created per care message and destroyed on hide: it only shows about once an hour, so keeping
// its renderer alive would cost memory for nothing.
function createBubbleWindow(text) {
  bubbleWin = new BrowserWindow({
    width: BUBBLE_W,
    height: 10,
    x: 0,
    y: 0,
    transparent: true,
    backgroundColor: '#00000000',
    frame: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    resizable: false,
    focusable: false,
    hasShadow: false,
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'bubblePreload.js'),
      contextIsolation: true,
    },
  });
  bubbleWin.setAlwaysOnTop(true, 'screen-saver');
  bubbleWin.setIgnoreMouseEvents(true, { forward: true });
  bubbleWin.webContents.once('did-finish-load', () => {
    if (bubbleWin && !bubbleWin.isDestroyed()) bubbleWin.webContents.send('bubble-text', text);
  });
  bubbleWin.loadFile(path.join(__dirname, 'renderer', 'bubble.html'));
}

function hideBubble() {
  if (bubbleWin && !bubbleWin.isDestroyed()) bubbleWin.destroy();
  bubbleWin = null;
}

function pickTarget(minDist) {
  const wa = workArea();
  const minX = wa.x;
  const maxX = wa.x + wa.width - PET_W;
  let t;
  let tries = 0;
  do {
    t = minX + Math.random() * Math.max(0, maxX - minX);
  } while (Math.abs(t - currentX) < minDist && ++tries < 20);
  return t;
}

function startIdle() {
  state = 'idle';
  frames = 60 + Math.random() * 180;
  fleeing = false;
}

function mirrorTrick() {
  const trick = activity === 'music' ? MUSIC_TRICKS[musicTurn % MUSIC_TRICKS.length] : MIRROR_TRICK[activity];
  return trick && !skinSkips.has(trick) ? trick : null;
}

// Random tricks are dealt like a deck of cards: nothing comes back until the rest has had its turn.
const TRICKS = ['code', 'jump', 'soccer', 'climb', 'surf', 'think', 'stretch', ...RANDOM];
const HOLIDAY_COPIES = 3; // so the day's special turns up a few times per deck
const RARE_TRICKS = new Set(['breakdance', 'confetti', 'spark', 'desktop', 'snowman', 'skate']); // the showy ones join every other deck
let deck = [];
let deckCount = 0;
let recentTricks = [];
let justPerformed = false;
let pointedAt = 0; // the cursor rest already pointed out
const POINT_REACH = 220;

function drawTrick() {
  if (!deck.length) {
    const withRare = deckCount++ % 2 === 1;
    deck = TRICKS.filter((t) => withRare || !RARE_TRICKS.has(t));
    const holiday = occasion();
    if (holiday) deck.push(...Array(HOLIDAY_COPIES).fill(holiday));
    deck = deck.filter((t) => !skinSkips.has(t));
    for (let i = deck.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [deck[i], deck[j]] = [deck[j], deck[i]];
    }
    // Cards are taken from the end, so the ones just shown go to the front of the new deck.
    deck.sort((a, b) => recentTricks.includes(b) - recentTricks.includes(a));
  }
  const trick = deck.pop();
  recentTricks = [...recentTricks, trick].slice(-5);
  return trick;
}

// When the user's activity changes, switch right away instead of waiting for the next idle roll.
function reactToActivity() {
  const mirror = mirrorTrick();
  if (!mirror || state === mirror || dragging || patting || !REACT_INTERRUPTIBLE.has(state)) return;
  fleeing = false;
  startTrick(mirror);
}

// Dev menu helper: play a trick on demand instead of waiting for the random pick.
function devPlayTrick(trick) {
  if (dragging || patting) return;
  fleeing = false;
  startTrick(trick);
}

function nextAction() {
  // Nobody has touched the machine for a while: sleep until they do (music keeps the pet awake).
  if (!mirrorTrick() && activity !== 'music' && powerMonitor.getSystemIdleTime() >= SLEEP_AFTER_S) {
    startTrick('sleep');
    frames = Infinity;
    return;
  }

  // User is away from the machine: stay put instead of wandering (also saves the 30ms tick work).
  if (activity === 'away') {
    startIdle();
    frames = 300;
    return;
  }

  // Mini brain: apply the answer that arrived since the last decision point, then ask for the next one. While the brain
  // is cooling down, waiting on the API, backing off after an error or off, nothing is taken and the state machine below
  // runs as usual. This sits before the AFK branch because a typing user rarely moves the mouse, so AFK is the common case.
  const thought = brain.take();
  brain.request({
    petName: petConfig?.petName || 'Pixel Pet',
    hour: new Date().getHours(),
    activity,
    state,
  });
  if (thought && applyBrainDecision(thought)) return;

  const afk = Date.now() - lastCursorMove > AFK_MS;
  if (afk) {
    // Standing near a resting cursor: point it out, once per rest.
    const off = lastCursor.x - (currentX + PET_W / 2);
    if (pointedAt !== lastCursorMove && Math.abs(off) > PET_W / 2 && Math.abs(off) < POINT_REACH) {
      pointedAt = lastCursorMove;
      facing = off > 0 ? 1 : -1;
      startTrick('point');
      return;
    }
    if (Math.random() < 0.25) {
      state = 'jump';
      frames = 40;
    } else {
      state = 'walk';
      targetX = clampX(lastCursor.x - PET_W / 2 + (Math.random() * 160 - 80));
    }
    return;
  }

  // Mirror what the user is doing most of the time, but keep some wandering so it does not look frozen.
  const mirror = mirrorTrick();
  if (mirror && Math.random() < MIRROR_CHANCE) {
    if (activity === 'music') musicTurn++;
    startTrick(mirror);
    return;
  }

  // A breather between performances: after a trick comes a stroll or a rest, never another trick straight away.
  if (justPerformed || Math.random() < 0.45) {
    const rest = justPerformed && Math.random() < 0.3;
    justPerformed = false;
    if (rest) {
      startIdle();
    } else {
      state = 'walk';
      targetX = pickTarget(40);
    }
    return;
  }

  justPerformed = true;
  startTrick(drawTrick());
}

// Returns false when the decision cannot be applied (the caller then falls back to the state machine).
function applyBrainDecision({ state: next, say }) {
  console.log(`[brain] apply state=${next} say=${say ? JSON.stringify(say) : 'none'}`);
  if (say && showCareMessage(say)) return true;
  if (!brain.STATES.includes(next)) return false;
  fleeing = false;
  if (next === 'idle') {
    startIdle();
  } else if (next === 'walk') {
    state = 'walk';
    targetX = pickTarget(40);
  } else {
    startTrick(next);
  }
  return true;
}

function startTrick(trick) {
  if (skinSkips.has(trick)) return startIdle();
  if (EMOTES[trick]) {
    state = trick;
    frames = durationMs(EMOTES[trick]) / FAST_MS;
    if (trick === 'skate') {
      // set off towards the side with more room
      const wa = workArea();
      facing = currentX + PET_W / 2 < wa.x + wa.width / 2 ? 1 : -1;
    }
    return;
  }
  switch (trick) {
    case 'code':
      state = 'code';
      codePhase = 'prep';
      frames = codePhaseFrames('prep');
      break;
    case 'sleep':
      state = 'sleep';
      facing = 1; // the Z's only read the right way round unflipped
      frames = 400; // a replay from the menu; a real nap sets Infinity
      break;
    case 'stretch':
      state = 'stretch';
      frames = STRETCH_FRAMES;
      break;
    case 'think':
      state = 'think';
      frames = 180 + Math.random() * 200;
      break;
    case 'jump':
      state = 'jump';
      frames = 45;
      break;
    case 'soccer':
      state = 'soccer';
      frames = 260 + Math.random() * 150;
      break;
    case 'climb':
      state = 'climb';
      climbPhase = 'up';
      break;
    case 'surf':
      state = 'surf';
      targetX = pickTarget(300);
      break;
  }
}

function tick() {
  tickN++;
  const cur = screen.getCursorScreenPoint();
  if (Math.abs(cur.x - lastCursor.x) > 2 || Math.abs(cur.y - lastCursor.y) > 2) {
    lastCursor = { x: cur.x, y: cur.y };
    lastCursorMove = Date.now();
  }

  const by = baseY();

  if (state === 'sleep' && frames === Infinity && powerMonitor.getSystemIdleTime() < 2) startTrick('stretch');

  if (!dragging && !patting && !fleeing && DODGEABLE.has(state) &&
      cur.x > currentX - DODGE_MARGIN && cur.x < currentX + PET_W + DODGE_MARGIN &&
      cur.y > currentY + PET_H - PET_BODY_H - DODGE_MARGIN && cur.y < currentY + PET_H + DODGE_MARGIN) {
    const away = cur.x < currentX + PET_W / 2 ? 1 : -1;
    targetX = clampX(currentX + away * DODGE_DIST);
    state = 'walk';
    fleeing = true;
  }

  if (dragging) {
    state = 'held';
    currentX = cur.x - dragOffX;
    currentY = cur.y - dragOffY;
  } else if (state === 'fall') {
    if (fallChute) {
      vy += 0.25;
      if (vy > 2.6) vy = 2.6;
    } else {
      vy += 0.9;
    }
    currentY += vy;
    currentX = clampX(currentX);
    if (currentY >= by) {
      currentY = by;
      if (vy > 5) vy = -vy * 0.35;
      else if (fallSoft) {
        state = 'land';
        landChute = fallChute;
        frames = landChute || skinLands ? LAND_FRAMES_CHUTE : LAND_FRAMES_ROCKET;
      } else startIdle();
    }
  } else if (state === 'rocket') {
    if (rocketWarm > 0) {
      rocketWarm--;
    } else {
      const dx = rocketX - currentX;
      const dy = rocketY - currentY;
      const dist = Math.hypot(dx, dy);
      if (dist <= ROCKET_SPEED) {
        // Out of fuel: drop from wherever it landed on the random target, sometimes under the parachute.
        currentX = rocketX;
        currentY = rocketY;
        vy = 0;
        state = 'fall';
        fallChute = Math.random() < 0.5;
        fallScared = false;
        fallSoft = true;
      } else {
        facing = dx >= 0 ? 1 : -1;
        currentX += (dx / dist) * ROCKET_SPEED;
        currentY += (dy / dist) * ROCKET_SPEED;
      }
    }
  } else if (patting && ['idle', 'walk', 'code', 'jump', 'soccer', 'pat', 'sleep', 'stretch', ...EMOTE_NAMES].includes(state)) {
    state = 'pat';
    currentY = by;
  } else if (state === 'pat') {
    startIdle();
  } else if (state === 'walk' || state === 'surf') {
    const dx = targetX - currentX;
    if (state === 'walk') {
      if (Math.abs(dx) < 4) {
        startIdle();
      } else if (tickN % 2 === 0) {
        facing = dx > 0 ? 1 : -1;
        currentX += facing * 3.2;
      }
    } else {
      if (Math.abs(dx) < SURF_SPEED + 1) {
        startIdle();
      } else {
        facing = dx > 0 ? 1 : -1;
        currentX += facing * SURF_SPEED;
      }
    }
    currentY = by;
  } else if (state === 'climb') {
    const topY = by - CLIMB_H;
    if (climbPhase === 'up') {
      currentY -= CLIMB_SPEED;
      if (currentY <= topY) {
        currentY = topY;
        climbPhase = 'pause';
        frames = 80 + Math.random() * 120;
      }
    } else if (climbPhase === 'pause') {
      if (--frames <= 0) climbPhase = 'down';
    } else {
      currentY += CLIMB_SPEED * 1.6;
      if (currentY >= by) {
        currentY = by;
        startIdle();
      }
    }
  } else {
    currentY = by;
    if (state === 'skate' && frames > SKATE_STOP_FRAMES) {
      const next = currentX + facing * SKATE_SPEED;
      currentX = clampX(next);
      if (currentX !== next) facing = -facing; // turn back at the edge of the screen
    }
    frames -= scheduledDelay / FAST_MS;
    if (frames <= 0) {
      if (state === 'idle') nextAction();
      else if (state === 'code' && CODE_NEXT[codePhase]) {
        codePhase = CODE_NEXT[codePhase];
        frames = codePhaseFrames(codePhase);
      } else if (state === 'land') {
        state = 'relax';
        frames = RELAX_FRAMES;
      } else startIdle();
    }
  }

  if (careBubbleActive && state !== 'think') {
    careBubbleActive = false;
    hideBubble();
  }

  if (!win || win.isDestroyed()) return;

  const nx = Math.round(currentX);
  const ny = Math.round(currentY);
  if (nx !== lastX || ny !== lastY) {
    win.setBounds({ x: nx, y: ny, width: PET_W, height: PET_H });
    lastX = nx;
    lastY = ny;
  }

  const sentState =
    state === 'climb' ? `climb-${climbPhase}` :
    state === 'code' ? `code-${codePhase}` :
    state === 'fall' ? `fall${fallChute ? '-chute' : ''}${fallScared ? '-scared' : ''}` :
    state === 'land' || state === 'relax' ? `${state}${landChute ? '-chute' : ''}` :
    state;
  if (sentState !== lastSentState || facing !== lastSentFacing || careBubbleActive !== lastSentCareMsg) {
    // The frame can be mid-reload (model switch) or gone (quit); skip and retry on the next tick instead of throwing.
    try {
      win.webContents.send('pet-state', { state: sentState, facing, careMsg: careBubbleActive });
      lastSentState = sentState;
      lastSentFacing = facing;
      lastSentCareMsg = careBubbleActive;
    } catch {}
  }

  let nextDelay = !dragging && STATIONARY.has(state) ? SLOW_MS : FAST_MS;
  if (state === 'code' && codePhase !== 'typing') nextDelay = Math.max(FAST_MS, Math.min(nextDelay, frames * FAST_MS));
  scheduledDelay = nextDelay;
  setTimeout(tick, nextDelay);
}

// Optional image skins kept outside the repo, one folder each in ../pet-skins; see renderer/skin.js.
// Files are <state><frame>.png|webp (idle.png, walk2.png); an optional skin.json holds the playback options.
const SKINS_DIR = path.join(__dirname, '..', 'pet-skins');
const FRAME_FILE = /^([a-z]+)\d*\.(png|webp)$/;

function listSkins() {
  if (!fs.existsSync(SKINS_DIR)) return [];
  const hasIdle = (dir) => fs.readdirSync(dir).some((name) => FRAME_FILE.exec(name)?.[1] === 'idle');
  const folders = fs.readdirSync(SKINS_DIR, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
  return ['.', ...folders].filter((skin) => hasIdle(path.join(SKINS_DIR, skin)));
}

let skinSkips = new Set(); // tricks the current skin leaves out (skin.json "skip")
let skinLands = false; // the skin draws its own touchdown, so every fall ends in one
let skinBubbleFloor = 0; // CSS px above the ground the speech bubble must clear for a skin with no talking pose

ipcMain.handle('pet-skin', () => {
  skinBubbleFloor = 0;
  skinSkips = new Set();
  skinLands = false;
  deck = [];
  const skin = (petConfig || loadConfig()).skin;
  if (!skin || !listSkins().includes(skin)) return null;
  const dir = path.join(SKINS_DIR, skin);
  const states = {};
  for (const name of fs.readdirSync(dir).sort((x, y) => x.localeCompare(y, 'en', { numeric: true }))) {
    const m = FRAME_FILE.exec(name);
    if (!m) continue;
    (states[m[1]] ||= []).push(`data:image/${m[2]};base64,${fs.readFileSync(path.join(dir, name)).toString('base64')}`);
  }
  let options = {};
  try {
    options = JSON.parse(fs.readFileSync(path.join(dir, 'skin.json'), 'utf-8'));
  } catch {}
  if (!states.talk) skinBubbleFloor = Math.min(options.height ?? 50, 62);
  skinSkips = new Set(options.skip);
  skinLands = !!states.land;
  return { states, options };
});

const HATS = [['', 'Không đội'], ['witch', 'Mũ phù thủy'], ['helmet', 'Nón bảo hiểm'], ['beanie', 'Nón len']];

ipcMain.handle('pet-hat', () => {
  const { hat, cape } = petConfig || loadConfig();
  return [hat && `hat-${hat}`, cape && 'cape'].filter(Boolean);
});

// Accessories are drawn on Clawd, so picking one also switches back from an image skin.
function selectHat(hat) {
  petConfig = { ...(petConfig || loadConfig()), hat };
  selectSkin('');
}

function hatMenuItem() {
  const current = petConfig?.hat || '';
  return {
    label: 'Phụ kiện',
    submenu: [
      ...HATS.map(([hat, label]) => ({ label, type: 'radio', checked: current === hat, click: () => selectHat(hat) })),
      { type: 'separator' },
      {
        label: 'Đồ đi kèm (áo choàng, khăn)', type: 'checkbox', checked: !!petConfig?.cape,
        click: (item) => { petConfig = { ...(petConfig || loadConfig()), cape: item.checked }; selectSkin(''); },
      },
    ],
  };
}

function selectSkin(skin) {
  petConfig = { ...(petConfig || loadConfig()), skin };
  saveConfig(petConfig);
  if (win && !win.isDestroyed()) {
    win.setIgnoreMouseEvents(true, { forward: true });
    // The reloaded page starts blank, so have tick() send the current state again.
    win.webContents.once('did-finish-load', () => { lastSentState = null; });
    win.webContents.reload();
  }
  buildTrayMenu();
}

function skinMenuItem() {
  const current = petConfig?.skin || '';
  const item = (label, skin) => ({ label, type: 'radio', checked: current === skin, click: () => selectSkin(skin) });
  return {
    label: 'Skin',
    submenu: [item('Clawd (mặc định)', ''), ...listSkins().map((s) => item(s === '.' ? 'pet-skins (ảnh rời)' : s, s))],
  };
}

ipcMain.on('pet-interactive', (_e, on) => {
  if (win && !win.isDestroyed()) win.setIgnoreMouseEvents(!on, { forward: true });
});

ipcMain.on('pet-drag-start', (_e, { x, y }) => {
  dragging = true;
  patting = false;
  dragOffX = x;
  dragOffY = y;
  if (careBubbleActive) {
    careBubbleActive = false;
    hideBubble();
  }
});

ipcMain.on('bubble-size', (_e, { w, h }) => {
  if (!bubbleWin || bubbleWin.isDestroyed() || !careBubbleActive) return;
  const wa = workArea();
  const bx = Math.min(Math.max(Math.round(currentX + PET_W / 2 - w / 2), wa.x), wa.x + wa.width - w);
  // Same rounding as pixel.js: a grid cell is a whole number of device pixels.
  const dpr = screen.getPrimaryDisplay().scaleFactor;
  const cell = Math.max(1, Math.round(3.75 * (PET_W / 184) * dpr)) / dpr;
  const by = Math.round(currentY + PET_H - GROUND_PAD - Math.max(TALK_ROWS * cell, skinBubbleFloor) - h);
  bubbleWin.setBounds({ x: bx, y: by, width: w, height: h });
  bubbleWin.showInactive();
});

ipcMain.on('pet-drag-end', () => {
  if (!dragging) return;
  dragging = false;
  vy = 0;
  if (!skinSkips.has('rocket') && Math.random() < ROCKET_CHANCE) {
    launchRocket();
    return;
  }
  state = 'fall';
  fallChute = Math.random() < 0.35;
  fallScared = Math.random() < 0.5;
  fallSoft = fallChute || skinLands;
});

// Random point anywhere on the work area (at least ROCKET_MIN_DIST away), then the pet falls from there.
function launchRocket() {
  const wa = workArea();
  const maxY = baseY();
  let tries = 0;
  do {
    rocketX = wa.x + Math.random() * (wa.width - PET_W);
    rocketY = wa.y + Math.random() * (maxY - wa.y);
  } while (Math.hypot(rocketX - currentX, rocketY - currentY) < ROCKET_MIN_DIST && ++tries < 20);
  rocketWarm = ROCKET_WARMUP;
  state = 'rocket';
}

ipcMain.on('pet-pat', (_e, on) => {
  if (!dragging) patting = on;
  if (!on) patting = false;
});

function scheduleCareMessage() {
  const delay = CARE_MIN_MS + Math.random() * (CARE_MAX_MS - CARE_MIN_MS);
  setTimeout(() => {
    // With awareness on, the gate decides when to speak; the blind timer would just be noise on top.
    if (!awareness.isRunning()) showCareMessage();
    scheduleCareMessage();
  }, delay);
}

// Returns true if the bubble was shown (the pet may be busy falling/climbing/being dragged).
function showCareMessage(text) {
  if (!win || win.isDestroyed() || dragging || state === 'fall' || state === 'rocket' || state === 'land' || state === 'climb') return false;
  const msg = text || CARE_MESSAGES[Math.floor(Math.random() * CARE_MESSAGES.length)];
  state = 'think';
  frames = Math.max(200, Math.min(360, msg.length * 9));
  careBubbleActive = true;
  hideBubble();
  createBubbleWindow(msg);
  return true;
}

function setAwareness(on) {
  if (on) {
    awareness.start({
      onActivity: (category) => {
        const changed = category !== activity;
        activity = category;
        if (changed) reactToActivity();
      },
      onSay: (text) => showCareMessage(text),
    });
  } else {
    awareness.stop();
    activity = 'other';
  }
}

function hasBrainKey() {
  return brain.isConfigured();
}

function buildTrayMenu() {
  const openAtLogin = app.getLoginItemSettings().openAtLogin;
  // Without a key the toggle would do nothing, so it opens the settings window where the key is entered.
  const brainItem = hasBrainKey()
    ? {
        label: 'Mini brain (LLM)',
        type: 'checkbox',
        checked: !!petConfig?.brain,
        click: (item) => {
          petConfig = { ...(petConfig || loadConfig()), brain: item.checked };
          saveConfig(petConfig);
          applyBrain(petConfig);
          buildTrayMenu();
        },
      }
    : { label: 'Mini brain (LLM): chưa thiết lập...', click: () => createSettingsWindow(false) };

  tray.setContextMenu(
    Menu.buildFromTemplate([
      { label: 'Cài đặt...', click: () => createSettingsWindow(false) },
      { type: 'separator' },
      {
        label: 'Pet quan sát app đang dùng',
        type: 'checkbox',
        checked: !!petConfig?.awareness,
        click: (item) => {
          petConfig = { ...(petConfig || loadConfig()), awareness: item.checked };
          saveConfig(petConfig);
          setAwareness(item.checked);
          buildTrayMenu();
        },
      },
      brainItem,
      skinMenuItem(),
      hatMenuItem(),
      {
        label: 'Chạy cùng Windows',
        type: 'checkbox',
        checked: openAtLogin,
        click: (item) => {
          app.setLoginItemSettings({ openAtLogin: item.checked });
          buildTrayMenu();
        },
      },
      ...(app.isPackaged ? [] : [
        { type: 'separator' },
        {
          label: '[dev] Thử nghiệm',
          submenu: [
            { label: 'Nói ngay', click: () => showCareMessage(awareness.previewLine()) },
            { label: 'Replay: gõ code', click: () => devPlayTrick('code') },
            { label: 'Replay: lướt ván', click: () => devPlayTrick('surf') },
            { label: 'Replay: đá bóng', click: () => devPlayTrick('soccer') },
            { label: 'Replay: ngủ gật', click: () => devPlayTrick('sleep') },
            { label: 'Replay: vươn vai', click: () => devPlayTrick('stretch') },
            ...EMOTE_NAMES.map((name) => ({ label: `Replay: ${EMOTES[name].label}`, click: () => devPlayTrick(name) })),
          ],
        },
      ]),
      { type: 'separator' },
      { label: `Version ${app.getVersion()}`, enabled: false },
      updates.menuItem(),
      { label: 'Exit', click: () => app.quit() },
    ])
  );
}

function applyBrain(config) {
  brain.configure({
    enabled: !!config.brain,
    apiKey: brainKeyFor(config),
    model: config.brainModel || brain.DEFAULT_MODEL,
    endpoint: config.brainEndpoint || brain.DEFAULT_ENDPOINT,
    reasoningEffort: config.brainReasoningEffort || '',
  });
}

function applyConfig(config) {
  petConfig = config;
  applyBrain(config);
  CARE_MESSAGES = greetingsFor(config);
  CARE_MIN_MS = config.intervalMinMin * 60 * 1000;
  CARE_MAX_MS = config.intervalMaxMin * 60 * 1000;
  if (tray && !tray.isDestroyed()) tray.setToolTip(config.petName);
}

let settingsWin = null;
let settingsFirstRun = false;

function sameHost(a, b) {
  try {
    return new URL(a).host === new URL(b).host;
  } catch {
    return false;
  }
}

// The renderer sends the key as plain form data; it is encrypted here and never written to the config as text. A stored
// key belongs to one provider, so moving to another host without typing a new key drops it instead of sending it there.
function splitBrainKey(data) {
  const { brainApiKey, clearBrainKey, ...rest } = data;
  const cur = loadConfig();
  if (brainApiKey) {
    rest.brainKeyEnc = storeBrainKey(brainApiKey);
    rest.xaiApiKey = '';
  } else if (clearBrainKey || (rest.brainEndpoint && !sameHost(rest.brainEndpoint, cur.brainEndpoint))) {
    rest.brainKeyEnc = '';
    rest.xaiApiKey = '';
  }
  return rest;
}

function createSettingsWindow(isFirstRun) {
  if (settingsWin && !settingsWin.isDestroyed()) {
    settingsWin.focus();
    return;
  }

  settingsFirstRun = isFirstRun;
  const wa = workArea();
  let saved = false;

  settingsWin = new BrowserWindow({
    width: SETTINGS_W,
    height: SETTINGS_H,
    x: Math.round(wa.x + wa.width / 2 - SETTINGS_W / 2),
    y: Math.round(wa.y + wa.height / 2 - SETTINGS_H / 2),
    resizable: false,
    backgroundColor: uiBackground(),
    icon: path.join(__dirname, 'renderer', 'app-icon.png'),
    title: 'Pixel Pet - Cài đặt',
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'settingsPreload.js'),
      contextIsolation: true,
    },
  });
  settingsWin.loadFile(path.join(__dirname, 'renderer', 'settings.html'));

  const onSave = (_e, data) => {
    let patch;
    try {
      patch = splitBrainKey(data);
    } catch (err) {
      dialog.showErrorBox('Không lưu được key', err.message);
      return;
    }
    saved = true;
    applyConfig(saveConfigAndReturn(patch));
    if (tray && !tray.isDestroyed()) buildTrayMenu();
    settingsWin.close();
    if (isFirstRun) startApp();
  };
  ipcMain.on('settings-save', onSave);

  settingsWin.on('closed', () => {
    ipcMain.removeListener('settings-save', onSave);
    settingsWin = null;
    if (isFirstRun && !saved) {
      applyConfig(saveConfigAndReturn({}));
      startApp();
    }
  });
}

function saveConfigAndReturn(data) {
  const config = { ...loadConfig(), ...data, firstRunDone: true };
  saveConfig(config);
  return config;
}

// The stored key (encrypted or legacy plaintext) stays in the main process; the form only learns whether one exists.
ipcMain.handle('settings-get-initial', () => {
  const { brainKeyEnc, xaiApiKey, ...config } = petConfig || loadConfig();
  return {
    ...config,
    defaultGreetings: DEFAULT_GREETINGS,
    isFirstRun: settingsFirstRun,
    hasStoredKey: !!(brainKeyEnc || xaiApiKey),
    hasEnvKey: !!envBrainKey(),
  };
});

ipcMain.handle('brain-test', (_e, form) => {
  const cur = petConfig || loadConfig();
  const apiKey = form.apiKey || envBrainKey() || (sameHost(form.endpoint, cur.brainEndpoint) ? brainKeyFor(cur) : '');
  return brain.test({ endpoint: form.endpoint, model: form.model, reasoningEffort: form.reasoningEffort, apiKey });
});

function startApp() {
  createWindow();

  tray = new Tray(path.join(__dirname, 'renderer', 'tray-icon.png'));
  tray.setToolTip(petConfig.petName);
  buildTrayMenu();
  scheduleCareMessage();
  if (petConfig.awareness) setAwareness(true);

  screen.on('display-metrics-changed', () => {
    currentX = clampX(currentX);
  });
}

app.whenReady().then(() => {
  const loginSettings = app.getLoginItemSettings();
  const config = loadConfig();
  if (!config.firstRunDone) {
    // Start with Windows is on for a new install only; afterwards the tray checkbox decides.
    if (app.isPackaged) app.setLoginItemSettings({ openAtLogin: true });
    createSettingsWindow(true);
    return;
  }

  applyConfig(config);
  const delay = loginSettings.wasOpenedAtLogin ? LOGIN_START_DELAY_MS : 0;
  setTimeout(startApp, delay);
  updates.start({ changed: () => tray && buildTrayMenu(), say: showCareMessage });
});

app.on('window-all-closed', () => app.quit());
