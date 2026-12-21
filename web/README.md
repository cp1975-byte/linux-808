# LINUX-808 for the phone

`docs/app` is the web app; GitHub Pages serves it from the `docs` folder. It runs the plug-in's own engine
(`src/engine.rs`, `src/synth.rs`, `src/trig.rs`), compiled here to WebAssembly.

- After a change in the engine run `web/build.sh`, which writes `docs/app/l808.wasm`.
- Raise `VERSION` in `docs/app/sw.js` with every release, or installed copies keep the old files.
- To try it on a computer: `python3 -m http.server -d docs`, then open <http://localhost:8000/app/>.

Rhythms are saved on the phone only. Exported `.l808bank` files open in the plug-in (BANK → Import…) and back.
The typeface is Rokkitt, SIL Open Font License (`docs/app/rokkitt-LICENSE.txt`).
