// LINUX-808 web app. The page holds one copy of the engine for the song (M); the audio thread holds another.
const PT = (navigator.language || '').toLowerCase().startsWith('pt');
const T = PT ? {
  tap: 'bater', sound: 'Som', steps: 'Passos', song: 'Música', cancel: 'Cancelar',
  voices: ['Bombo', 'Tarola', 'Tom baixo', 'Tom médio', 'Tom alto', 'Rim', 'Palmas', 'Cowbell', 'Prato', 'Hi-hat aberto', 'Hi-hat', 'Acento'],
  alt: { 2: 'Conga baixa', 3: 'Conga média', 4: 'Conga alta', 5: 'Claves', 6: 'Maracas' },
  par: { level: 'Volume', tune: 'Afinação', tone: 'Tom', decay: 'Duração', snappy: 'Esteira', gain: 'Ganho', pan: 'Lado' },
  mute: 'Silenciar', solo: 'Só este', trig: 'Clique em cada acento', trigLevel: 'Clique', trigTone: 'Clique a zap', accent: 'Acento',
  kind: 'Tipo de passo que o toque escreve', normal: 'Normal', weak: 'Fraco', flam: 'Flam', hits: n => n + ' batidas',
  length: 'Comprimento', speed: 'Velocidade da grelha', copy: 'Copiar', paste: 'Colar', clearV: 'Limpar instrumento', clearAll: 'Limpar tudo',
  letters: 'Mantém uma letra premida para a juntar às que tocam em sequência.',
  volume: 'Volume', swing: 'Swing', kit: 'Kit', rhythms: 'Ritmos', starter: 'Ritmos iniciais', wav: 'Partilhar áudio (WAV)',
  save: 'Exportar ritmos', load: 'Importar ritmos', files: 'Os ficheiros de ritmos também abrem no plugin, em BANK, Import.',
  replace: 'Isto substitui todos os teus ritmos e kits atuais. Exporta-os primeiro se os quiseres guardar.', yes: 'Substituir',
  clearAsk: 'Limpar todos os instrumentos desta letra?', clearYes: 'Limpar', copied: v => `Letra ${v} copiada.`,
  badFile: 'Este ficheiro não tem ritmos do LINUX-808. Escolhe um ficheiro .l808bank.', loaded: 'Ritmos carregados.',
  noAudio: 'O som não arrancou. Fecha a app, abre-a outra vez e toca em play.', noSave: 'Não consigo guardar neste aparelho. Exporta os ritmos antes de sair.',
  install: 'Para instalar: toca em Partilhar e depois em Adicionar ao ecrã principal.', ok: 'Está bem', play: 'Tocar', stop: 'Parar', slower: 'Mais lento', faster: 'Mais rápido', pattern: 'Ritmo', step: 'Passo', L: 'E', R: 'D',
} : {
  tap: 'tap', sound: 'Sound', steps: 'Steps', song: 'Song', cancel: 'Cancel',
  voices: ['Bass drum', 'Snare', 'Low tom', 'Mid tom', 'High tom', 'Rim shot', 'Clap', 'Cowbell', 'Cymbal', 'Open hat', 'Closed hat', 'Accent'],
  alt: { 2: 'Low conga', 3: 'Mid conga', 4: 'High conga', 5: 'Claves', 6: 'Maracas' },
  par: { level: 'Level', tune: 'Tune', tone: 'Tone', decay: 'Decay', snappy: 'Snappy', gain: 'Gain', pan: 'Pan' },
  mute: 'Mute', solo: 'Solo', trig: 'Click on every accent', trigLevel: 'Click', trigTone: 'Click to zap', accent: 'Accent',
  kind: 'What a tap writes', normal: 'Normal', weak: 'Weak', flam: 'Flam', hits: n => n + ' hits',
  length: 'Length', speed: 'Grid speed', copy: 'Copy', paste: 'Paste', clearV: 'Clear instrument', clearAll: 'Clear all',
  letters: 'Hold a letter to add it to the ones that play in turn.',
  volume: 'Volume', swing: 'Swing', kit: 'Kit', rhythms: 'Rhythms', starter: 'Starter rhythms', wav: 'Share audio (WAV)',
  save: 'Export rhythms', load: 'Import rhythms', files: 'Rhythm files also open in the plug-in, under BANK, Import.',
  replace: 'This replaces all your current rhythms and kits. Export them first if you want to keep them.', yes: 'Replace',
  clearAsk: 'Clear every instrument in this letter?', clearYes: 'Clear', copied: v => `Letter ${v} copied.`,
  badFile: 'This file has no LINUX-808 rhythms. Choose a .l808bank file.', loaded: 'Rhythms loaded.',
  noAudio: 'The sound did not start. Close the app, open it again and tap play.', noSave: 'This device will not let me save. Export your rhythms before you leave.',
  install: 'To install: tap Share, then Add to Home Screen.', ok: 'Got it', play: 'Play', stop: 'Stop', slower: 'Slower', faster: 'Faster', pattern: 'Rhythm', step: 'Step', L: 'L', R: 'R',
};
const $ = id => document.getElementById(id);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const LET = 'ABCDEFGH', AC = 11, SCALES = ['Sixteenth', 'EighthTriplet', 'ThirtySecond', 'SixteenthTriplet'], SCALE_NAMES = ['1/16', '1/8 T', '1/32', '1/16 T'];
const PARS = ['level', 'tune', 'tone', 'decay', 'snappy', 'gain', 'pan'];
// What each instrument's sound listens to, most used first.
const SHOW = [['tone', 'decay', 'tune'], ['tone', 'snappy', 'tune', 'decay'], ['tune', 'decay'], ['tune', 'decay'], ['tune', 'decay'], ['tune'], ['decay'], ['tune', 'decay'], ['tone', 'decay'], ['decay'], ['decay']];
document.documentElement.lang = PT ? 'pt' : 'en';
document.querySelectorAll('[data-t]').forEach(e => { e.textContent = T[e.dataset.t]; });

// ---------------------------------------------------------------- engine copies
let wasm, M, meta, ctx, node, starting, queue = [];
let sel = 0, edit = 0, chain = [0], paint = { weak: false, flam: false, sub: 0 }, clip = null, playing = false;
const pats = [];
const dec = new TextDecoder(), enc = new TextEncoder();
const textOut = n => dec.decode(new Uint8Array(M.memory.buffer, M.l808_text_ptr(), n));
const bytesOut = n => new Uint8Array(M.memory.buffer, M.l808_text_ptr(), n).slice();
function put(name, text, ...rest) {
  const b = typeof text === 'string' ? enc.encode(text) : text;
  const at = M.l808_text(b.length); // may grow the memory, which replaces its buffer
  new Uint8Array(M.memory.buffer, at, b.length).set(b);
  return M['l808_' + name](...rest);
}
const tell = m => node ? node.port.postMessage(m) : queue.push(m);
/** Change the song in both copies. */
function both(name, ...a) { M['l808_' + name](...a); tell([name, ...a]); }
const pat = (i = meta.pattern) => pats[i] || (pats[i] = JSON.parse(textOut(M.l808_get_pattern(i))));
const track = (t = sel, v = edit) => pat().vars[v].tracks[t];
const readMeta = () => { meta = JSON.parse(textOut(M.l808_get_meta())); };
function syncAll() {
  tell(['put_bank', bytesOut(M.l808_get_bank())]);
  tell(['put_meta', bytesOut(M.l808_get_meta())]);
  tell(['vars', mask()]);
}
const mask = () => chain.reduce((m, v) => m | 1 << v, 0);

async function audio() {
  if (starting) return;
  if (ctx) { if (ctx.state !== 'running') ctx.resume().catch(() => {}); return; }
  if (!wasm) return;
  starting = true;
  try {
    // Play even when the phone's ring switch is on silent, as a music app does.
    if (navigator.audioSession) navigator.audioSession.type = 'playback';
    ctx = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: 'interactive' });
    ctx.resume().catch(() => {});
    await ctx.audioWorklet.addModule('worklet.js');
    const n = new AudioWorkletNode(ctx, 'l808', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { wasm } });
    n.onprocessorerror = () => note(T.noAudio);
    n.port.onmessage = e => { state = e.data; };
    n.connect(ctx.destination);
    const waiting = queue.filter(m => m[0] === 'hit' || m[0] === 'start' || m[0] === 'stop');
    queue = []; node = n;
    syncAll();
    waiting.forEach(tell);
  } catch (e) { console.error(e); ctx = null; note(T.noAudio); }
  starting = false;
}
// iPhone only allows sound to start from a finished touch or a click.
for (const ev of ['touchend', 'pointerup', 'click', 'keydown']) addEventListener(ev, audio, { passive: true });
document.addEventListener('visibilitychange', () => { if (document.hidden) flush(); else if (ctx && ctx.state !== 'running') ctx.resume().catch(() => {}); });
addEventListener('pagehide', () => flush());

// ---------------------------------------------------------------- saving
let db, dirty = new Set(), timer, warned;
const store = mode => db.transaction('s', mode).objectStore('s');
const openDb = () => new Promise((ok, no) => {
  const r = indexedDB.open('linux-808', 1);
  r.onupgradeneeded = () => r.result.createObjectStore('s');
  r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error);
});
const readAll = () => new Promise((ok, no) => {
  const out = {}, r = store('readonly').openCursor();
  r.onsuccess = () => { const c = r.result; if (c) { out[c.key] = c.value; c.continue(); } else ok(out); };
  r.onerror = () => no(r.error);
});
function changed(...keys) { keys.forEach(k => dirty.add(k)); clearTimeout(timer); timer = setTimeout(flush, 500); }
function flush() {
  if (!dirty.size) return;
  if (!db) { if (!warned) note(T.noSave); warned = true; return; }
  try {
    const s = store('readwrite');
    s.transaction.onabort = () => note(T.noSave);
    for (const k of dirty) s.put(k === 'meta' ? textOut(M.l808_get_meta()) : k === 'ui' ? { sel, edit, chain } : JSON.stringify(pat(k)), k);
    dirty.clear();
  } catch { note(T.noSave); }
}
const allKeys = () => ['meta', 'ui', ...Array(64).keys()];

// ---------------------------------------------------------------- small pieces
let noteTimer;
function note(text, sticky) {
  const n = $('note'); clearTimeout(noteTimer);
  n.replaceChildren(el('span', { textContent: text }));
  if (sticky) n.append(el('button', { textContent: T.ok, onclick: () => { n.classList.remove('show'); sticky(); } }));
  else noteTimer = setTimeout(() => n.classList.remove('show'), 3200);
  n.classList.add('show');
}
const ask = (text, yes) => new Promise(ok => {
  const d = $('ask'); d.querySelector('p').textContent = text; d.querySelector('.strong').textContent = yes;
  d.onclose = () => ok(d.returnValue === 'yes'); d.returnValue = 'no'; d.showModal();
});
$('ask').addEventListener('click', e => { if (e.target.value) $('ask').close(e.target.value); });
function slider(name, value, set, text = v => Math.round(v * 10 * 10) / 10) {
  const i = el('input', { type: 'range', min: 0, max: 1, step: 0.005, value }), o = el('output');
  const show = () => { o.textContent = text(+i.value); i.style.setProperty('--at', i.value * 100 + '%'); };
  i.setAttribute('aria-label', name);
  i.oninput = () => { show(); set(+i.value); };
  show();
  return el('div', { className: 'row' }, el('span', { textContent: name }), i, o);
}
function chip(text, on, act) {
  const b = el('button', { className: 'chip', textContent: text, onclick: act });
  if (on !== null) b.setAttribute('aria-pressed', !!on);
  return b;
}
const chips = (...c) => el('div', { className: 'chips' }, ...c);
const head = text => el('p', { className: 'head', textContent: text });
function menu(names, value, set, label) {
  const s = el('select'); s.setAttribute('aria-label', label);
  names.forEach((n, i) => s.add(new Option(n, i))); s.value = value; s.onchange = () => set(+s.value);
  return el('div', { className: 'row' }, el('span', { textContent: label }), el('label', { className: 'pick' }, s));
}
const isAlt = i => i < 2 ? false : i < 5 ? meta.kit.conga[i - 2] : i === 5 ? meta.kit.claves : i === 6 ? meta.kit.maracas : false;
const voiceName = i => isAlt(i) ? T.alt[i] : T.voices[i];

// ---------------------------------------------------------------- building the screen
const voices = [], ticks = [], tiles = [], vars = [];
for (let i = 0; i < 12; i++) {
  const bar = el('i'), b = el('button', { className: 'voice' }, el('span'), bar);
  b.dataset.v = i; ticks[i] = [];
  for (let s = 0; s < 16; s++) { ticks[i][s] = el('b'); bar.append(ticks[i][s]); }
  const press = () => { if (i !== AC) { tell(['hit', i]); } if (sel !== i) { sel = i; drawAll(); changed('ui'); } };
  b.onpointerdown = press;
  b.onclick = e => { if (e.detail === 0) press(); };
  voices.push(b); $('voices').append(b);
}
let brush = null;
function setStep(s, on) {
  const st = track().steps[s];
  Object.assign(st, on ? { on: true, ...(sel === AC ? { weak: false, flam: false, sub: 0 } : paint) } : { on: false, weak: false, flam: false, sub: 0 });
  both('step', meta.pattern, edit, sel, s, st.on | st.weak << 1 | st.flam << 2 | st.sub << 3);
  drawGrid(); drawTicks(); changed(meta.pattern);
}
// Tapping a lit step with another step type chosen changes its type; otherwise it switches off.
function wants(s) {
  const st = track().steps[s];
  return !st.on || (sel !== AC && (st.weak !== paint.weak || st.flam !== paint.flam || st.sub !== paint.sub));
}
for (let s = 0; s < 16; s++) {
  const b = el('button', { className: 'tile' }, el('span')); b.dataset.s = s;
  b.onclick = e => { if (e.detail === 0) setStep(s, wants(s)); };
  tiles.push(b); $('grid').append(b);
}
$('grid').onpointerdown = e => {
  const b = e.target.closest('.tile'); if (!b) return;
  if (b.hasPointerCapture && b.hasPointerCapture(e.pointerId)) b.releasePointerCapture(e.pointerId);
  const s = +b.dataset.s; brush = { id: e.pointerId, on: wants(s), last: s }; setStep(s, brush.on);
};
$('grid').onpointermove = e => {
  if (!brush || brush.id !== e.pointerId) return;
  const b = document.elementFromPoint(e.clientX, e.clientY)?.closest('.tile');
  if (b && +b.dataset.s !== brush.last) { brush.last = +b.dataset.s; if (track().steps[brush.last].on !== brush.on) setStep(brush.last, brush.on); }
};
for (const ev of ['pointerup', 'pointercancel']) addEventListener(ev, () => { brush = null; });

function choose(v, add) {
  if (add) chain = chain.includes(v) ? (chain.length > 1 ? chain.filter(c => c !== v) : chain) : [...chain, v].sort();
  else chain = [v];
  edit = add && !chain.includes(v) ? chain[0] : v;
  both('vars', mask()); drawAll(); changed('ui');
}
for (let v = 0; v < 8; v++) {
  const b = el('button', { textContent: LET[v] }); let hold, held;
  b.onpointerdown = () => { held = false; hold = setTimeout(() => { held = true; choose(v, true); }, 420); };
  for (const ev of ['pointerup', 'pointercancel', 'pointerleave']) b.addEventListener(ev, () => clearTimeout(hold));
  b.onclick = e => { if (!held) choose(v, e.shiftKey); held = false; };
  b.oncontextmenu = e => e.preventDefault();
  vars.push(b); $('vars').append(b);
}

function drawTicks() {
  for (let i = 0; i < 12; i++) { const tr = track(i); ticks[i].forEach((b, s) => b.classList.toggle('on', tr.steps[s].on && s < tr.last)); }
  vars.forEach((b, v) => b.classList.toggle('has', pat().vars[v].tracks.some(t => t.steps.some(s => s.on))));
}
function drawGrid() {
  const tr = track(), ac = track(AC);
  $('grid').classList.toggle('ac', sel === AC);
  $('grid').setAttribute('aria-label', voiceName(sel));
  tiles.forEach((b, s) => {
    const st = tr.steps[s];
    b.classList.toggle('on', st.on); b.classList.toggle('weak', st.on && st.weak); b.classList.toggle('out', s >= tr.last);
    b.classList.toggle('accent', ac.steps[s % ac.last].on);
    b.firstChild.textContent = !st.on ? '' : st.sub ? '×' + st.sub : st.flam ? 'flam' : '';
    b.setAttribute('aria-pressed', st.on); b.setAttribute('aria-label', `${T.step} ${s + 1}`);
  });
}
function drawVoices() {
  const solo = meta.solo.some(Boolean);
  voices.forEach((b, i) => {
    b.firstChild.textContent = voiceName(i); b.setAttribute('aria-pressed', i === sel);
    b.classList.toggle('muted', i !== AC && (solo ? !meta.solo[i] : meta.mute[i]));
  });
  vars.forEach((b, v) => { b.setAttribute('aria-pressed', chain.includes(v)); b.classList.toggle('edit', v === edit); });
}
function drawTop() {
  const s = $('pattern');
  s.replaceChildren(...Array.from({ length: 64 }, (_, i) => new Option(names[i], i)));
  s.value = meta.pattern; $('bpm').textContent = Math.round(meta.tempo);
}
const setPar = id => v => { both('set', id, v); readMeta(); changed('meta'); };
const flag = (what, i, on) => { both('flag', what, i, on ? 1 : 0); readMeta(); changed('meta'); drawVoices(); drawSound(); };
const panText = v => { const p = Math.round((v - 0.5) * 20); return p === 0 ? '0' : (p < 0 ? T.L : T.R) + Math.abs(p); };
function drawSound() {
  const box = $('sound'), i = sel, at = box.scrollTop;
  if (i === AC) {
    const t = meta.trig;
    box.replaceChildren(slider(T.accent, meta.kit.accent, setPar(2)),
      chips(chip(T.trig, t.on, () => { both('set', 4, t.on ? 0 : 1); readMeta(); changed('meta'); drawSound(); })),
      ...(t.on ? [slider(T.trigLevel, t.level, setPar(5)), slider(T.trigTone, t.tone, setPar(6))] : []));
  } else {
    const p = meta.kit.params[i], row = k => slider(T.par[k], p[k], setPar(100 + i * 10 + PARS.indexOf(k)), k === 'pan' ? panText : k === 'gain' ? v => Math.round((v - 0.5) * 20) : undefined);
    box.replaceChildren(row('level'), ...SHOW[i].map(row),
      chips(...(T.alt[i] ? [chip(T.voices[i], !isAlt(i), () => flag(2, i, false)), chip(T.alt[i], isAlt(i), () => flag(2, i, true))] : []),
        chip(T.mute, meta.mute[i], () => flag(0, i, !meta.mute[i])), chip(T.solo, meta.solo[i], () => flag(1, i, !meta.solo[i]))),
      row('pan'), row('gain'));
  }
  box.scrollTop = at;
}
function sendTracks(list) {
  for (const t of list) {
    const tr = track(t);
    tr.steps.forEach((st, s) => both('step', meta.pattern, edit, t, s, st.on | st.weak << 1 | st.flam << 2 | st.sub << 3));
    both('last', meta.pattern, edit, t, tr.last);
  }
  drawGrid(); drawTicks(); drawSteps(); changed(meta.pattern);
}
const wipe = t => track(t).steps.forEach(s => Object.assign(s, { on: false, weak: false, flam: false, sub: 0 }));
function drawSteps() {
  const kinds = [[T.normal, 0, 0, 0], [T.weak, 1, 0, 0], [T.flam, 0, 1, 0], [T.hits(2), 0, 0, 2], [T.hits(3), 0, 0, 3], [T.hits(4), 0, 0, 4]];
  const tr = track(), box = $('steps'), at = box.scrollTop;
  const len = slider(T.length, (tr.last - 1) / 15, v => { const n = 1 + Math.round(v * 15); if (n !== track().last) { track().last = n; both('last', meta.pattern, edit, sel, n); drawGrid(); drawTicks(); changed(meta.pattern); } }, v => 1 + Math.round(v * 15));
  len.querySelector('input').step = 1 / 15;
  box.replaceChildren(head(T.kind),
    chips(...kinds.map(([n, w, f, s]) => chip(n, paint.weak === !!w && paint.flam === !!f && paint.sub === s, () => { paint = { weak: !!w, flam: !!f, sub: s }; drawSteps(); }))),
    len,
    chips(chip(T.copy, null, () => { clip = JSON.stringify(pat().vars[edit]); note(T.copied(LET[edit])); drawSteps(); }),
      Object.assign(chip(T.paste, null, () => { pat().vars[edit] = JSON.parse(clip); sendTracks([...Array(12).keys()]); }), { disabled: !clip }),
      chip(T.clearV, null, () => { wipe(sel); sendTracks([sel]); }),
      chip(T.clearAll, null, async () => { if (await ask(T.clearAsk, T.clearYes)) { for (let t = 0; t < 12; t++) wipe(t); sendTracks([...Array(12).keys()]); } })),
    head(T.speed),
    chips(...SCALES.map((n, i) => chip(SCALE_NAMES[i], pat().scale === n, () => { pat().scale = n; both('scale', meta.pattern, i); drawSteps(); changed(meta.pattern); }))),
    el('p', { className: 'help', textContent: T.letters }));
  box.scrollTop = at;
}
function drawSong() {
  const box = $('song'), at = box.scrollTop;
  box.replaceChildren(slider(T.volume, meta.volume, setPar(0)), slider(T.swing, meta.shuffle, setPar(1)),
    menu(meta.kits.map(k => k.name), meta.kit_index, i => { both('kit', i); readMeta(); drawVoices(); drawSound(); changed('meta'); }, T.kit),
    chips(chip(T.wav, null, shareWav)),
    head(T.rhythms),
    chips(chip(T.starter, null, () => swap(() => M.l808_factory())), chip('LA Electro', null, () => swap(() => M.l808_bank(0)))),
    chips(chip(T.save, null, () => share(new File([bytesOut(M.l808_get_bank())], 'LINUX-808.l808bank', { type: 'application/json' }))), chip(T.load, null, () => $('file').click())),
    el('p', { className: 'help', textContent: T.files }));
  box.scrollTop = at;
}
let names = [];
function drawAll() { drawVoices(); drawGrid(); drawTicks(); drawSound(); drawSteps(); }
/** The whole song was replaced in M. */
function reloaded() {
  pats.length = 0; readMeta(); names = [];
  for (let i = 0; i < 64; i++) names.push(pat(i).name);
  drawTop(); drawAll(); drawSong();
}
async function swap(load) {
  if (!await ask(T.replace, T.yes)) return false;
  if (load() === 0) { note(T.badFile); return false; }
  chain = [0]; edit = 0; M.l808_vars(1); reloaded(); syncAll(); changed(...allKeys()); note(T.loaded);
  return true;
}

// ---------------------------------------------------------------- sharing
async function share(file) {
  // The share sheet on phones; a plain download on computers.
  const touch = matchMedia('(pointer:coarse)').matches;
  if (touch && navigator.canShare && navigator.canShare({ files: [file] })) {
    try { await navigator.share({ files: [file] }); return; } catch (e) { if (e.name === 'AbortError') return; }
  }
  const a = el('a', { href: URL.createObjectURL(file), download: file.name }); a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
function shareWav() {
  const sr = 44100, n = M.l808_loop(mask(), sr), b = M.memory.buffer;
  const l = new Float32Array(b, M.l808_loop_left(), n), r = new Float32Array(b, M.l808_loop_right(), n);
  const d = new DataView(new ArrayBuffer(44 + n * 4)), w = (o, s) => [...s].forEach((c, i) => d.setUint8(o + i, c.charCodeAt(0)));
  w(0, 'RIFF'); d.setUint32(4, 36 + n * 4, true); w(8, 'WAVEfmt '); d.setUint32(16, 16, true); d.setUint16(20, 1, true); d.setUint16(22, 2, true);
  d.setUint32(24, sr, true); d.setUint32(28, sr * 4, true); d.setUint16(32, 4, true); d.setUint16(34, 16, true); w(36, 'data'); d.setUint32(40, n * 4, true);
  const q = x => Math.round(Math.max(-1, Math.min(1, x)) * 32767);
  for (let i = 0; i < n; i++) { d.setInt16(44 + i * 4, q(l[i]), true); d.setInt16(46 + i * 4, q(r[i]), true); }
  const name = `${names[meta.pattern]} ${chain.map(v => LET[v]).join('')} ${Math.round(meta.tempo)} BPM.wav`.replace(/[^\p{L}\p{N} ._-]/gu, '');
  share(new File([d.buffer], name, { type: 'audio/wav' }));
}
$('file').onchange = async e => {
  const f = e.target.files[0]; e.target.value = ''; if (!f) return;
  const bytes = new Uint8Array(await f.arrayBuffer());
  await swap(() => put('put_bank', bytes));
};

// ---------------------------------------------------------------- transport
let lock;
async function toggle() {
  playing = !playing;
  tell([playing ? 'start' : 'stop']);
  $('play').setAttribute('aria-pressed', playing); $('play').setAttribute('aria-label', playing ? T.stop : T.play);
  try { if (playing) lock = await navigator.wakeLock?.request('screen'); else { await lock?.release(); lock = null; } } catch { /* the screen may dim */ }
}
$('play').onclick = toggle;
addEventListener('keydown', e => { if (e.code === 'Space' && !e.target.closest('button,select,input')) { e.preventDefault(); toggle(); } });
function tempo(v) { both('set', 3, Math.max(30, Math.min(300, v))); readMeta(); $('bpm').textContent = Math.round(meta.tempo); changed('meta'); }
for (const [id, d] of [['slower', -1], ['faster', 1]]) {
  let h; const b = $(id); b.setAttribute('aria-label', T[id]);
  const stop = () => { clearTimeout(h); };
  const go = wait => { tempo(Math.round(meta.tempo) + d); h = setTimeout(go, wait, 70); };
  b.onpointerdown = () => go(380);
  b.onclick = e => { if (e.detail === 0) tempo(Math.round(meta.tempo) + d); };
  for (const ev of ['pointerup', 'pointercancel', 'pointerleave']) b.addEventListener(ev, stop);
}
let taps = [];
$('tap').onpointerdown = e => {
  const t = e.timeStamp; if (taps.length && t - taps.at(-1) > 2000) taps = [];
  taps.push(t); taps = taps.slice(-5);
  if (taps.length > 1) tempo(60000 / ((taps.at(-1) - taps[0]) / (taps.length - 1)));
};
$('pattern').setAttribute('aria-label', T.pattern);
$('pattern').onchange = e => { both('pattern', +e.target.value); readMeta(); $('bpm').textContent = Math.round(meta.tempo); drawAll(); drawSong(); changed('meta'); };
const tabs = ['sound', 'steps', 'song'];
function openTab(name) { for (const t of tabs) { $('tab-' + t).setAttribute('aria-selected', t === name); $(t).hidden = t !== name; } }
tabs.forEach(t => { $('tab-' + t).onclick = () => openTab(t); });

// ---------------------------------------------------------------- lights
let state = null, lit = -1;
function frame() {
  requestAnimationFrame(frame);
  if (!state) return;
  const on = state[0] === 1, v = state[2 + sel * 2], s = state[3 + sel * 2];
  const now = on && state[1] === meta.pattern && v === edit ? s : -1;
  if (now !== lit) { tiles[lit]?.classList.remove('now'); tiles[now]?.classList.add('now'); lit = now; }
  vars.forEach((b, i) => b.classList.toggle('sounding', on && state[2 + AC * 2] === i));
  for (let i = 0; i < 11; i++) voices[i].classList.toggle('hit', state[26 + i] > 0.35);
}

// ---------------------------------------------------------------- start
wasm = await (await fetch('l808.wasm')).arrayBuffer();
M = (await WebAssembly.instantiate(wasm, {})).instance.exports;
M.l808_new(44100);
try {
  db = await openDb();
  const saved = await readAll();
  for (let i = 0; i < 64; i++) if (saved[i]) put('put_pattern', saved[i], i);
  if (saved.meta) put('put_meta', saved.meta);
  if (saved.ui) ({ sel, edit, chain } = saved.ui);
  M.l808_vars(mask());
  navigator.storage?.persist?.();
} catch (e) { console.error(e); }
$('play').setAttribute('aria-label', T.play);
reloaded(); openTab('sound'); frame();
if ('serviceWorker' in navigator) navigator.serviceWorker.register('sw.js').catch(() => {});
const installed = navigator.standalone || matchMedia('(display-mode: standalone)').matches;
if (/iPhone|iPad/.test(navigator.userAgent) && !installed) {
  let seen; try { seen = localStorage.getItem('install-seen'); } catch { /* private mode */ }
  if (!seen) note(T.install, () => { try { localStorage.setItem('install-seen', 1); } catch { /* private mode */ } });
}
window.l808ready = true;
