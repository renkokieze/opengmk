# web port

gm8emulator built for the browser (wasm32-unknown-emscripten). It runs a GameMaker 8.0 game from its
own .exe. Made for Spooky's House of Jump Scares, nothing else was tried.

## build

Needs stable Rust with the wasm32-unknown-emscripten target and emsdk with emcc on PATH.
On Windows cargo has to be told where emcc is too:

    export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER=<emsdk>/upstream/emscripten/emcc.exe
    export CC_wasm32_unknown_emscripten=<emsdk>/upstream/emscripten/emcc.exe
    export CXX_wasm32_unknown_emscripten=<emsdk>/upstream/emscripten/em++.exe
    export AR_wasm32_unknown_emscripten=<emsdk>/upstream/emscripten/emar.exe

then

    sh web/build.sh

It writes web/out (gm8emulator.js, gm8emulator.wasm, player.html), about 3 minutes with 2 jobs.
FULL=1 (thin LTO) and ASSERTIONS=0 are untested.

## run

    node web/make-manifest.mjs <game dir> <game dir>/gm8-manifest.json save_data_main.ini

Serve web/out and the game folder, then open player.html?base=<url of the game folder>.
The top of player.html has the rest.

## how

- JSPI (-sJSPI): Rust calls async JS imports for file fetches, sleeping and message boxes.
- web/gm8web.lib.js is the window, input, WebGL 2, files and the AudioWorklet.
- web/ramen and web/udon are copies of the two git dependencies. ramen got a web platform, udon
  builds without its output backends there (the mixer is pumped from the frame loop).
- A file is fetched when the game opens it, then the rest of its folder, 6 at a time.
- What the game writes goes to /save (IndexedDB), so its save file ends up there.

## fixed on the way (native too)

- fog_colour in RenderState had no std140 padding, WebGL refused the uniform buffer
- keyboard_set_map was stored but never applied to key presses
- display_set_size, action_splash_web and action_highscore_show were unimplemented!() and panicked,
  they do nothing now

## left

- the highscore window
- show_message and get_string, not tried in a game
- Firefox and Safari may lack JSPI
- every fetched file stays in memory, big sounds could go once decoded
- sound can pass 1.0 when a few loud ones play together (soft knee for now)
