// gm8emulator's browser side (linked with --js-library). The Rust imports are in
// gm8emulator/src/web.rs, src/render/opengl/webgl.rs, src/game/audio.rs and web/ramen/src/platform/web.rs.
//
// The page sets these on Module before the runtime starts (see web/player.html):
//   canvas        the <canvas> the game draws on and reads input from
//   gm8BaseUrl    where the game's files are served (ends with '/')
//   gm8Manifest   { files: ['SPOOKY.exe', 'DATA/TEX/a.png', ...] } relative to gm8BaseUrl
//   gm8OnMessage  optional (kind, text, default) => answer | Promise, for show_message (0), show_question
//                 (1: truthy = yes), get_string/get_integer (2: a string, null = cancel); without it messages
//                 are logged and answered with 1 / the default
//   gm8Prefetch   false to only fetch files when the game opens them (default: when the game opens a file,
//                 the rest of its folder is fetched in the background)
// The game's folder is /game; files the game writes that aren't its own go to /save (IndexedDB).

addToLibrary({
  $GM8__deps: ['$FS', '$GL'],
  $GM8__postset: 'GM8.init(); Module.gm8Lib = GM8;',
  $GM8: {
    // (the library is serialised into the output, so Maps and Sets are made here)
    init() {
      GM8.held = new Set();
      GM8.loading = new Map();
      GM8.prefetched = new Set();
    },
    events: [],
    held: null,
    mouse: { x: 0, y: 0 },      // in-window mouse, canvas pixels
    display: { x: 0, y: 0 },    // GM8's display_mouse_*, moved by pointer-lock deltas
    files: null,                // lower-case relative path -> real relative path
    dirs: null,                 // lower-case relative dir -> real relative dir
    byDir: null,                // real relative dir -> [real relative paths]
    loading: null,              // real relative path -> Promise
    fetched: 0,
    fetchedBytes: 0,
    audio: null,

    // KeyboardEvent.code -> Windows virtual key
    KEYS: (() => {
      const m = {
        Backspace: 8, Tab: 9, Enter: 13, NumpadEnter: 13, Pause: 19, CapsLock: 20, Escape: 27, Space: 32,
        PageUp: 33, PageDown: 34, End: 35, Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40,
        PrintScreen: 44, Insert: 45, Delete: 46, MetaLeft: 91, MetaRight: 92, ContextMenu: 93,
        NumpadMultiply: 106, NumpadAdd: 107, NumpadSubtract: 109, NumpadDecimal: 110, NumpadDivide: 111,
        NumLock: 144, ScrollLock: 145, ShiftLeft: 0xA0, ShiftRight: 0xA1, ControlLeft: 0xA2, ControlRight: 0xA3,
        AltLeft: 0xA4, AltRight: 0xA5, Semicolon: 0xBA, Equal: 0xBB, Comma: 0xBC, Minus: 0xBD, Period: 0xBE,
        Slash: 0xBF, Backquote: 0xC0, BracketLeft: 0xDB, Backslash: 0xDC, BracketRight: 0xDD, Quote: 0xDE,
        IntlBackslash: 0xE2,
      };
      for (let i = 0; i < 26; i++) m['Key' + String.fromCharCode(65 + i)] = 65 + i;
      for (let i = 0; i < 10; i++) { m['Digit' + i] = 48 + i; m['Numpad' + i] = 96 + i; }
      for (let i = 1; i <= 24; i++) m['F' + i] = 111 + i;
      return m;
    })(),

    push(kind, a, b) {
      GM8.events.push(kind, a | 0, b | 0);
      if (GM8.events.length > 3 * 4096) GM8.events.splice(0, 3 * 1024);
    },

    // a KeyboardEvent.code going down or up (the page can call this through gm8.key); false if unknown
    key(code, down) {
      const vk = GM8.KEYS[code];
      if (vk === undefined) return false;
      if (down) GM8.held.add(vk); else GM8.held.delete(vk);
      GM8.push(down ? 1 : 2, vk, 0);
      if (down) GM8.unlockAudio();
      return true;
    },
    releaseAll() {
      for (const vk of GM8.held) GM8.push(2, vk, 0);
      GM8.held.clear();
    },
    // mouse in canvas pixels
    mouseAt(x, y) {
      const c = Module.canvas;
      GM8.mouse.x = Math.max(0, Math.min(c.width - 1, Math.round(x)));
      GM8.mouse.y = Math.max(0, Math.min(c.height - 1, Math.round(y)));
      GM8.push(3, GM8.mouse.x, GM8.mouse.y);
    },
    // relative movement (pointer lock, or the page's own mouse look)
    mouseBy(dx, dy) {
      const c = Module.canvas;
      GM8.display.x += dx; GM8.display.y += dy;
      GM8.mouse.x = Math.max(0, Math.min(c.width - 1, GM8.display.x));
      GM8.mouse.y = Math.max(0, Math.min(c.height - 1, GM8.display.y));
      GM8.push(3, Math.round(GM8.mouse.x), Math.round(GM8.mouse.y));
    },
    // 0 left, 1 middle, 2 right
    mouseButton(button, down) {
      if (button < 0 || button > 2) return;
      GM8.push(down ? 4 : 5, button, 0);
      if (down) GM8.unlockAudio();
    },
    wheel(dy) { if (dy) GM8.push(6, dy < 0 ? -1 : 1, 0); },

    attach() {
      const c = Module.canvas;
      if (!c || GM8.attached) return;
      GM8.attached = true;
      const locked = () => document.pointerLockElement === c;
      const at = (e) => {
        const r = c.getBoundingClientRect();
        return [(e.clientX - r.left) * c.width / (r.width || 1), (e.clientY - r.top) * c.height / (r.height || 1)];
      };
      for (const type of ['keydown', 'keyup']) {
        c.addEventListener(type, (e) => {
          if (e.repeat) { if (GM8.KEYS[e.code] !== undefined) e.preventDefault(); return; }
          if (GM8.key(e.code, type === 'keydown')) e.preventDefault();
        });
      }
      c.addEventListener('mousemove', (e) => {
        // the display mouse (mouse look) always follows the movement; the window mouse is the pointer
        if (locked()) GM8.mouseBy(e.movementX, e.movementY);
        else { GM8.display.x += e.movementX; GM8.display.y += e.movementY; GM8.mouseAt(...at(e)); }
      });
      c.addEventListener('mousedown', (e) => {
        c.focus();
        if (Module.gm8PointerLock !== false && !locked() && c.requestPointerLock) {
          try { const p = c.requestPointerLock(); if (p && p.catch) p.catch(() => {}); } catch (_) {}
        }
        GM8.mouseButton(e.button, true);
        e.preventDefault();
      });
      c.addEventListener('mouseup', (e) => { GM8.mouseButton(e.button, false); e.preventDefault(); });
      c.addEventListener('contextmenu', (e) => e.preventDefault());
      c.addEventListener('wheel', (e) => { GM8.wheel(e.deltaY); e.preventDefault(); }, { passive: false });
      c.addEventListener('blur', () => GM8.releaseAll());
      window.addEventListener('blur', () => GM8.releaseAll());
      for (const type of ['pointerdown', 'keydown', 'touchstart']) window.addEventListener(type, () => GM8.unlockAudio(), true);
    },

    // ---- files ----
    setManifest(list) {
      GM8.files = new Map(); GM8.dirs = new Map(); GM8.byDir = new Map();
      for (const f of list) {
        GM8.files.set(f.toLowerCase(), f);
        const parts = f.split('/');
        for (let i = 1; i < parts.length; i++) {
          const d = parts.slice(0, i).join('/');
          GM8.dirs.set(d.toLowerCase(), d);
        }
        const dir = parts.slice(0, -1).join('/');
        if (!GM8.byDir.has(dir)) GM8.byDir.set(dir, []);
        GM8.byDir.get(dir).push(f);
      }
    },
    mkdirs(path) {
      let p = '';
      for (const part of path.split('/').filter(Boolean)) {
        p += '/' + part;
        try { FS.mkdir(p); } catch (_) {}
      }
    },
    // fetches one of the game's files (real relative path) into /game
    load(real) {
      let p = GM8.loading.get(real);
      if (p) return p;
      p = (async () => {
        const url = Module.gm8BaseUrl + real.split('/').map(encodeURIComponent).join('/');
        let lastErr;
        for (let attempt = 0; attempt < 3; attempt++) {
          try {
            const r = await fetch(url);
            if (!r.ok) throw new Error(`${real}: HTTP ${r.status}`);
            const data = new Uint8Array(await r.arrayBuffer());
            const full = '/game/' + real;
            GM8.mkdirs(full.slice(0, full.lastIndexOf('/')));
            FS.writeFile(full, data);
            GM8.fetched++; GM8.fetchedBytes += data.length;
            return true;
          } catch (e) { lastErr = e; }
        }
        err(`gm8: couldn't fetch ${real}: ${lastErr}`);
        GM8.loading.delete(real);
        return false;
      })();
      GM8.loading.set(real, p);
      return p;
    },
    prefetchQueue: [],
    prefetchRunning: 0,
    prefetchDir(dir) {
      if (Module.gm8Prefetch === false) return;
      if (GM8.prefetched.has(dir)) return;
      GM8.prefetched.add(dir);
      for (const f of GM8.byDir.get(dir) || []) if (!GM8.loading.has(f)) GM8.prefetchQueue.push(f);
      GM8.pumpPrefetch();
    },
    pumpPrefetch() {
      while (GM8.prefetchRunning < 6 && GM8.prefetchQueue.length) {
        const f = GM8.prefetchQueue.shift();
        if (GM8.loading.has(f)) continue;
        GM8.prefetchRunning++;
        GM8.load(f).finally(() => { GM8.prefetchRunning--; GM8.pumpPrefetch(); });
      }
    },
    normalise(path) {
      let p = path.replace(/\\/g, '/');
      if (/^[a-zA-Z]:\//.test(p)) p = p.slice(2);   // "C:/..." from a game that builds absolute paths
      if (!p.startsWith('/')) p = FS.cwd().replace(/\/$/, '') + '/' + p;
      const out = [];
      for (const part of p.split('/')) {
        if (!part || part === '.') continue;
        if (part === '..') out.pop(); else out.push(part);
      }
      return '/' + out.join('/');
    },
    // game path -> file system path; fetches the game's own files on first use
    async resolve(path) {
      const p = GM8.normalise(path);
      const lower = p.toLowerCase();
      if (!GM8.files || !(lower === '/game' || lower.startsWith('/game/'))) return p;
      const rel = lower.slice(6);
      if (rel === '') return '/game';
      const real = GM8.files.get(rel);
      if (real !== undefined) {
        const full = '/game/' + real;
        if (!FS.analyzePath(full).exists) {
          const dir = real.includes('/') ? real.slice(0, real.lastIndexOf('/')) : '';
          const done = GM8.load(real);
          if (dir) GM8.prefetchDir(dir);
          await done;
        }
        return full;
      }
      const dir = GM8.dirs.get(rel);
      if (dir !== undefined) {
        GM8.mkdirs('/game/' + dir);
        return '/game/' + dir;
      }
      // not one of the game's files: something it writes (or checks for), kept in /save
      const save = '/save/' + rel;
      GM8.mkdirs(save.slice(0, save.lastIndexOf('/')));
      return save;
    },

    // ---- audio: Rust mixes, the worklet plays what it's given ----
    initAudio() {
      if (GM8.audio) return GM8.audio;
      const a = GM8.audio = { ctx: null, node: null, gain: null, pushed: 0, played: 0, rate: 48000, t0: 0, dropped: 0 };
      try {
        const AC = window.AudioContext || window.webkitAudioContext;
        a.ctx = new AC({ latencyHint: 'interactive' });
        a.rate = a.ctx.sampleRate;
        a.gain = a.ctx.createGain();
        a.gain.gain.value = Module.gm8Volume ?? 1;
        a.gain.connect(a.ctx.destination);
        const src = `class P extends AudioWorkletProcessor {
          constructor() { super(); this.q = []; this.off = 0; this.played = 0; this.n = 0;
            this.port.onmessage = (e) => { if (e.data === 'flush') { this.q = []; this.off = 0; } else this.q.push(e.data); }; }
          process(_, outs) {
            const o = outs[0], l = o[0], r = o[1] || o[0], n = l.length;
            for (let i = 0; i < n; i++) {
              while (this.q.length && this.off >= this.q[0].length) { this.q.shift(); this.off = 0; }
              if (!this.q.length) { l[i] = 0; r[i] = 0; continue; }
              const c = this.q[0]; l[i] = c[this.off]; r[i] = c[this.off + 1]; this.off += 2; this.played++;
            }
            if (++this.n % 8 === 0) this.port.postMessage(this.played);
            return true;
          }
        }
        registerProcessor('gm8-out', P);`;
        const url = URL.createObjectURL(new Blob([src], { type: 'application/javascript' }));
        a.ready = a.ctx.audioWorklet.addModule(url).then(() => {
          a.node = new AudioWorkletNode(a.ctx, 'gm8-out', { numberOfInputs: 0, outputChannelCount: [2] });
          a.node.port.onmessage = (e) => { a.played = e.data; };
          a.node.connect(a.gain);
        }).catch((e) => err(`gm8: no audio worklet: ${e}`));
      } catch (e) {
        err(`gm8: no audio: ${e}`);
      }
      return a;
    },
    unlockAudio() {
      const a = GM8.audio;
      if (a && a.ctx && a.ctx.state !== 'running') a.ctx.resume().catch(() => {});
    },
  },

  gm8_win_init__deps: ['$GM8'],
  gm8_win_init: (w, h) => {
    const c = Module.canvas;
    if (c.width !== w) c.width = w;
    if (c.height !== h) c.height = h;
    GM8.attach();
  },
  gm8_win_set_size__deps: ['$GM8'],
  gm8_win_set_size: (w, h) => {
    const c = Module.canvas;
    if (c.width !== w || c.height !== h) {
      c.width = w; c.height = h;
      GM8.push(9, w, h);
      Module.gm8OnResize?.(w, h);
    }
  },
  gm8_win_set_title__deps: ['$UTF8ToString'],
  gm8_win_set_title: (ptr, len) => {
    Module.gm8Title = UTF8ToString(ptr, len);
  },
  gm8_win_set_cursor: (cursor) => {
    const css = ['default', 'none', 'crosshair', 'pointer', 'help', 'text', 'progress', 'nesw-resize', 'ns-resize',
      'nwse-resize', 'ew-resize', 'move', 'not-allowed', 'wait', 'default'];
    if (Module.canvas) Module.canvas.style.cursor = css[cursor] || 'default';
  },
  gm8_win_set_visible: (v) => {},
  gm8_poll_events__deps: ['$GM8'],
  gm8_poll_events: (buf, cap) => {
    const q = GM8.events;
    const n = Math.min(cap, q.length / 3);
    if (n) {
      HEAP32.set(q.slice(0, n * 3), buf >> 2);
      q.splice(0, n * 3);
    }
    return n;
  },

  gm8_gl_init__deps: ['$GL', '$GM8'],
  gm8_gl_init: () => {
    const c = Module.canvas;
    const h = GL.createContext(c, {
      majorVersion: 2, minorVersion: 0, alpha: false, depth: true, stencil: true, antialias: false,
      premultipliedAlpha: false, preserveDrawingBuffer: true, powerPreference: 'high-performance',
    });
    if (!h) return 0;
    GL.makeContextCurrent(h);
    const gl = GL.currentContext.GLctx;
    const pv = gl.getExtension('WEBGL_provoking_vertex');
    if (pv) pv.provokingVertexWEBGL(pv.FIRST_VERTEX_CONVENTION_WEBGL);
    Module.gm8GL = gl;
    return h;
  },

  gm8_resolve_path__deps: ['$GM8', '$UTF8ToString'],
  gm8_resolve_path__async: true,
  gm8_resolve_path: async (ptr, len, out, cap) => {
    const path = UTF8ToString(ptr, len);
    let res;
    try { res = await GM8.resolve(path); } catch (e) { err(`gm8: resolve ${path}: ${e}`); return -1; }
    const bytes = new TextEncoder().encode(res);
    if (bytes.length <= cap) HEAPU8.set(bytes, out);
    return bytes.length;
  },

  gm8_display_mouse__deps: ['$GM8'],
  gm8_display_mouse: (xy) => {
    HEAP32[xy >> 2] = Math.round(GM8.display.x);
    HEAP32[(xy >> 2) + 1] = Math.round(GM8.display.y);
  },
  gm8_display_mouse_set__deps: ['$GM8'],
  gm8_display_mouse_set: (x, y) => { GM8.display.x = x; GM8.display.y = y; },
  gm8_window_mouse_set__deps: ['$GM8'],
  gm8_window_mouse_set: (x, y) => { GM8.display.x = x; GM8.display.y = y; GM8.mouse.x = x; GM8.mouse.y = y; },

  gm8_message__deps: ['$GM8', '$UTF8ToString'],
  gm8_message__async: true,
  gm8_message: async (kind, ptr, len) => {
    let text = UTF8ToString(ptr, len, true), def = '';   // (true: on past the NUL)
    if (kind === 2) {   // get_string: "prompt\0default", answered with a string (null = cancelled)
      const i = text.indexOf('\0');
      if (i >= 0) { def = text.slice(i + 1); text = text.slice(0, i); }
    }
    GM8.releaseAll();
    let answer = kind === 2 ? def : 1;
    if (Module.gm8OnMessage) {
      try { answer = await Module.gm8OnMessage(kind, text, def); } catch (e) { err(`gm8: message: ${e}`); }
    }
    GM8.releaseAll();   // keys used on the box mustn't reach the game as held
    if (kind === 2) {
      if (answer == null || answer === false) return 0;
      GM8.answer = String(answer);
      return 1;
    }
    return answer === false ? 0 : (answer | 0) || (answer === 0 ? 0 : 1);
  },
  gm8_message_answer__deps: ['$GM8'],
  gm8_message_answer: (out, cap) => {
    const bytes = new TextEncoder().encode(GM8.answer ?? '');
    if (bytes.length <= cap) HEAPU8.set(bytes, out);
    return bytes.length;
  },

  gm8_audio_sample_rate__deps: ['$GM8'],
  gm8_audio_sample_rate: () => GM8.initAudio().rate,
  // how many frames to mix now: enough to keep ~100 ms queued (or, while the browser hasn't let sound
  // start yet, what the elapsed time would have played, which is then thrown away)
  gm8_audio_wanted__deps: ['$GM8'],
  gm8_audio_wanted: () => {
    const a = GM8.audio;
    if (!a) return 0;
    const now = performance.now();
    if (!a.node || !a.ctx || a.ctx.state !== 'running') {
      const last = a.t0 || now;
      a.t0 = now;
      a.silent = true;
      return Math.min(Math.round((now - last) * a.rate / 1000), a.rate >> 2);
    }
    if (a.silent) { a.silent = false; a.pushed = a.played; a.node.port.postMessage('flush'); }
    a.t0 = now;
    const queued = a.pushed - a.played;
    const target = Math.round(a.rate * 0.1);
    return Math.max(0, Math.min(target - queued, a.rate >> 2));
  },
  gm8_audio_push__deps: ['$GM8'],
  gm8_audio_push: (ptr, frames) => {
    const a = GM8.audio;
    if (!a || a.silent || !a.node || frames <= 0) return;
    const chunk = HEAPF32.slice(ptr >> 2, (ptr >> 2) + frames * 2);
    // The mixer only sums the game's sounds; a few loud ones together pass 1 (measured 1.3-1.6), which
    // the output would hard-clip. A soft knee above KNEE bends them into (KNEE, 1) instead.
    const KNEE = 0.8, ROOM = 1 - KNEE;
    let peak = 0;
    for (let i = 0; i < chunk.length; i++) {
      const v = chunk[i], m = Math.abs(v);
      if (m > peak) peak = m;
      if (m > KNEE) chunk[i] = Math.sign(v) * (KNEE + ROOM * Math.tanh((m - KNEE) / ROOM));
    }
    a.peak = Math.max(a.peak || 0, peak);   // loudest mixed sample so far, before the knee (tests read it)
    a.node.port.postMessage(chunk, [chunk.buffer]);
    a.pushed += frames;
  },
});
