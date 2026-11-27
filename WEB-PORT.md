# OpenGMK web port (job file)

Goal: gm8emulator built for the browser (wasm32-unknown-emscripten) that runs the original
GameMaker 8.0 game "Spooky's House of Jump Scares" (Lag Studios, freeware, the developer allowed
hosting it on okieze.com) unchanged from its own SPOOKY.exe, so it can be played on the in-room
computer of the nekoweb site (C:\Users\abdel\Desktop\nekoweb), like Touhou 8 (th08/) and EasyRPG.

## Machine
- Windows 11, ~1.4 GB RAM free of 16: build with `CARGO_BUILD_JOBS=2`, no fat LTO while iterating.
- Rust: `%USERPROFILE%\.cargo\bin` (add to PATH), default toolchain stable-x86_64-pc-windows-gnu
  (1.100, no MSVC on this PC), target wasm32-unknown-emscripten installed. The repo's
  rust-toolchain.toml pins 1.77 for Win7; override it on this branch (stable).
- Emscripten: C:\Users\abdel\Desktop\emsdk (`emsdk_env.bat` / `emsdk_env.ps1`, "latest" activated).
- Game (read-only, never modify): C:\Program Files (x86)\Steam\steamapps\common\Spooky's House of Jump Scares
  (SPOOKY.exe 180 MB, DATA/ 136 MB: 3D/*.obj, TEX/EM/MAT *.png, SND *.mp3/*.wav; MBX.ini, save_data_main.ini,
  SurfaceFix.dll). Its decompiled project: C:\Users\abdel\Desktop\spooky.gm81 (GM8.0 .gmk format).
- Running downloaded exes may be blocked by auto mode: build from source instead; if blocked, stop and report.
- Browser for testing: Edge (C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe), headless works with GPU.
  The site's harness is nekoweb/tools/harness (see nekoweb/.claude/skills/room-verify/SKILL.md); a plain
  local static server + puppeteer-core/CDP script in your own scratch folder is fine for this phase.

## What the game uses (from the decompile)
~150 kernel functions: d3d_* heavy (walls/floors/blocks, models incl. its own OBJ loader via file_text_*,
fog, lighting, projections, transforms), sprite_add/replace/delete and background_add/replace at runtime
from DATA/ (837 .png refs, backslash paths `working_directory+"\DATA\..."`), sound_replace with .mp3/.wav,
sound_discard/restore, particles, ini_*, surfaces, mp_potential_step_object, paths, keyboard, joystick.
Unimplemented in OpenGMK and used: display_mouse_get_x/y, display_mouse_set, window_mouse_set (mouse look),
joystick_* (return 0/false), show_message (21), get_string (5), message_* (3), display_set_size (no-op).
SurfaceFix.dll via external_define (FixSurfaces, depth funcs, surface<->string/file): stub as no-ops /
sensible defaults (no DLLs on the web). Also `sleep` (3), screen_redraw, game_load, file_bin_*_surface.

## Plan
1. Branch `web` in this repo. Make gm8emulator build for wasm32-unknown-emscripten behind cfg:
   - window/input: replace ramen with an emscripten/web backend (canvas, keyboard events -> GM vk codes,
     mouse buttons, mouse position; display_mouse_* from pointer-lock deltas: get = centre + accumulated
     movement, set = re-centre).
   - GL: WebGL2 context (emscripten html5 API), functions via emscripten_webgl_get_proc_address /
     eglGetProcAddress into the existing gl_generator bindings; shaders to GLSL ES 300; drop what WebGL2 lacks.
   - audio: web backend for the mixer (AudioWorklet or emscripten SDL2/OpenAL; the page is
     cross-origin isolated, SharedArrayBuffer is available). Must start on a user gesture.
   - main loop: Game::run's blocking loop with sleep -> yield to the browser (Asyncify with emscripten_sleep
     is fine, or emscripten_set_main_loop around Game::frame). Same for show_message/get_string/sleep.
   - files: the game exe and DATA/ must be readable at the game's paths (backslashes, working_directory).
     Avoid preloading all 316 MB into memory if possible (lazy fetch on open is better); saves (ini files)
     persisted in IndexedDB (IDBFS or similar).
   - DLLs: external_define/external_call -> dummy that returns 0 / "" for SurfaceFix.dll.
   - disable imgui, recording/replay, clipboard, libffi on wasm.
2. A host page `player.html` + JS glue exposing `window.gm8 = { state: 'loading'|'ready'|'running'|'exited'|'failed',
   start(), setVolume(v) }` in the shape of nekoweb's `th08/player.html` (read it: the site copies its canvas
   each frame, sends keys as KeyboardEvents on `#canvas`, needs preserveDrawingBuffer, wraps audio in a gain).
   The game files' base URL is a parameter (local server now, https://games.okieze.com/games/spooky/ later).
3. Test in headless Edge: title/menu draws, start a game, walk into the first rooms (3D), sound plays,
   no panics. Screenshot proof in your scratch folder.
4. Commit on branch `web` here as renkokieze (`git -c user.name=renkokieze -c
   user.email=336744097+renkokieze@users.noreply.github.com commit`, lowercase short messages, no Claude
   attribution). Do not push, do not touch the nekoweb repo.

## Progress
(append dated notes here: what works, what's left, how to build and run)

### 2026-11-27
Steps 1-3 done: SPOOKY.exe runs in headless Edge 158 from splash to menu to the first 3D room
(room 17), with walking, mouse look and sound, and no panics.

Build (Git Bash, emsdk 7.0.1, Rust target wasm32-unknown-emscripten, about 3 min, 2 jobs, no LTO):
`source ../opengmk-test/env.sh && sh web/build.sh` writes web/out/ with gm8emulator.js (189,180 B),
gm8emulator.wasm (3,889,312 B) and player.html (6,751 B), sizes for the default ASSERTIONS=1 no-LTO build.
ASSERTIONS=0 (smaller) and FULL=1 (thin LTO) are untested. env.sh puts emcc on PATH and sets
CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER/CC to emcc.exe.

Manifest: `node web/make-manifest.mjs <game dir> <out>/gm8-manifest.json save_data_main.ini` lists
672 files. The page fetches a file when the game opens it, plus the rest of that folder, 6 at a time.
Paths that aren't in the manifest go to /save (IDBFS, autoPersist), so the game's
save_data_main.ini lands there. Whether it survives a reload is untested.

Run: opengmk-test/server.mjs serves web/out at /, the game folder at /game/ and the manifest. Then
run `node drive.mjs steps-play.json <shots dir>` (headless Edge plus puppeteer-core). Keys to the
game: Space, Space (splashes), E (story), E (start), E (PLAY), S, E (NEW GAME), E (controls),
then room 17.

How it's built:
- JSPI (-sJSPI). Rust calls async JS imports for file fetches and message boxes.
- web/gm8web.lib.js holds the window, input, WebGL2, files and AudioWorklet code.
- ramen's web platform replaces winit/Win32.
- The mixer is pumped from the frame loop.

Upstream bugs fixed (these affect native too):
- RenderState's fog_colour lacked std140 padding. WebGL refused the uniform buffer with "buffer too
  small".
- keyboard_set_map was stored but never applied to key presses.
- display_set_size, action_splash_web and action_highscore_show were unimplemented!() and panicked.
  They are now no-ops; the highscore table is still a TODO.

Measured:
- To room 17: 532 files, 96.5 MB fetched.
- Upfront download is SPOOKY.exe, 180 MB.
- wasm heap 470 MB, plus an estimated ~280 MB of MEMFS file copies (exe plus fetched files).
- Audio context running, pushed equals played (counters only, not heard). Peak 1.3-1.6 > 1, may clip.

Left:
- FPS isn't measured.
- The highscore window isn't implemented.
- show_message/get_string are answered by Module.gm8OnMessage, which defaults to 1 or the default
  text; untested in game.
- Needs JSPI: Chrome/Edge have it, Firefox and Safari may not.
- MEMFS keeps every fetched file in JS memory. It could drop big sounds once they're decoded.
