const creature = document.getElementById('creature');
let flipGroup = null;
let headZone = null;
let held = false;

const CODE_PHASES = ['prep', 'raise', 'hold', 'swing', 'land', 'ears', 'sit', 'typing', 'up', 'carry', 'away', 'relax'];
// Group classes for states.css (see the seated-coding comment there).
const CODE_GROUPS = {
  'cs-seated': new Set(['sit', 'typing', 'up']),
  'cs-shade': new Set(['ears', 'sit', 'typing', 'up', 'carry']),
  'cs-look': new Set(['sit', 'typing', 'up', 'carry']),
  'cs-open': new Set(['land', 'ears', 'sit', 'typing', 'up']),
};
const STATES = ['walk', 'idle', 'surf', 'climb', 'code', 'jump', 'soccer', 'held', 'fall', 'rocket', 'land', 'relax', 'pat', 'think', 'sleep', 'stretch', ...window.PET_EMOTES];

function scheduleBlink() {
  const delay = 3500 + Math.random() * 4000;
  setTimeout(() => {
    const eyes = document.querySelectorAll('.eye');
    eyes.forEach((eye) => eye.classList.add('blinking'));
    setTimeout(() => {
      eyes.forEach((eye) => eye.classList.remove('blinking'));
      scheduleBlink();
    }, 250);
  }, delay);
}

// ?lab=1: the Frame Lab drives the sprite itself (no IPC).
const labMode = !!new URLSearchParams(location.search).get('lab');

async function init() {
  document.body.classList.add('model-clawd');

  // Use innerHTML on the SVG element so content is parsed in SVG namespace
  // (template elements parse SVG as HTML nodes — wrong namespace, won't render)
  const scriptEl = document.getElementById('tpl-clawd');
  creature.innerHTML = scriptEl.textContent;

  flipGroup = document.getElementById('flip-group');
  // Rocket pack goes first so the body and arms draw over the pods.
  flipGroup.insertAdjacentHTML('afterbegin', document.getElementById('tpl-rocket').textContent);
  headZone = document.getElementById('head-zone');
  window.ClawdPose.attach(flipGroup);
  // Hard-pixel repaint of the SVG onto a canvas (see pixel.js); the SVG stays as the hidden, still-interactive simulation.
  window.PixelRenderer?.start(creature);

  const applyState = ({ state, facing, careMsg }) => {
    const base =
      state.startsWith('climb') ? 'climb' :
      state.startsWith('code')  ? 'code'  :
      state.startsWith('fall')  ? 'fall'  :
      state.startsWith('land')  ? 'land'  :
      state.startsWith('relax') ? 'relax' : state;
    STATES.forEach((s) => document.body.classList.toggle(s, s === base));
    document.body.classList.toggle('hang',    state === 'climb-pause');
    // One class per seated-coding phase (cp-draw … cp-closing); states.css builds the sequence from them.
    CODE_PHASES.forEach((p) => document.body.classList.toggle(`cp-${p}`, state === `code-${p}`));
    const codePhase = state.startsWith('code-') ? state.slice(5) : '';
    Object.entries(CODE_GROUPS).forEach(([cls, phases]) => document.body.classList.toggle(cls, phases.has(codePhase)));
    document.body.classList.toggle('chute',   state.startsWith('fall') && state.includes('chute'));
    document.body.classList.toggle('scared',  state.startsWith('fall') && state.includes('scared'));
    // a parachute landing: the canopy collapses on the ground during land + relax (see states.css)
    document.body.classList.toggle('collapse', /^(land|relax)-chute$/.test(state));
    document.body.classList.toggle('care-msg', !!careMsg);
    window.PixelRenderer?.stylesChanged();
    // Every sprite is drawn facing right, so facing = 1 is the unflipped pose.
    flipGroup.style.transform = `scaleX(${facing})`;
    document.body.classList.toggle('face-left', facing < 0);
    window.ClawdPose?.update(base === 'held', facing);
  };

  if (labMode) {
    // lab.html tooling: no state loop, the lab drives the sprite itself.
    document.body.classList.add('preview');
    window.__labApply = applyState;
    const tag = document.createElement('script');
    tag.src = 'lab.js';
    document.body.appendChild(tag);
    return;
  }
  window.petAPI.onState(applyState);
  window.petAPI.getHat?.().then((worn) => {
    if (!worn?.length) return;
    document.body.classList.add(...worn);
    window.PixelRenderer?.stylesChanged();
  });

  const bindGrab = (el) => {
    el.addEventListener('mouseenter', () => window.petAPI.setInteractive(true));

    el.addEventListener('mouseleave', () => {
      if (!held) {
        window.petAPI.setInteractive(false);
        window.petAPI.setPat(false);
      }
    });

    el.addEventListener('mousedown', (e) => {
      e.preventDefault();
      held = true;
      window.petAPI.setPat(false);
      window.petAPI.dragStart(e.clientX, e.clientY);
    });
  };
  bindGrab(creature);
  window.bindPetGrab = bindGrab;

  window.addEventListener('mousemove', (e) => {
    if (held) window.ClawdPose?.move(e.screenX, e.screenY);
  });

  window.addEventListener('mouseup', () => {
    if (held) {
      held = false;
      window.petAPI.dragEnd();
    }
  });

  headZone.addEventListener('mouseenter', () => {
    if (!held) window.petAPI.setPat(true);
  });

  headZone.addEventListener('mouseleave', () => window.petAPI.setPat(false));

  scheduleBlink();
}

init();
