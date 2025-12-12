ghostty-splash
===============

Bring back the Ghostty launch animation from `animation-frames.json`. The file is compiled into the binary, so you can install the tool once and run it anywhere without shipping extra assets.

Install
-------

```bash
# from the repo root
cargo install --path .
```

Run
---

```bash
ghostty-splash [options]
```

Options
-------

- `-l`, `--loop` – repeat until interrupted.
- `-n`, `--count <COUNT>` – number of complete passes (default `1`).
- `--max-frames <N>` – stop after N frames no matter what.
- `-s`, `--speed <X>` – multiply playback speed (e.g. `2.0` or `0.5`).
- `--no-color` – strip the `<c>` tags for monochrome output.

Notes
-----

- Frames are centered with a tiny lean to the right so they feel more balanced.
- Each frame clears the terminal (and scrollback) before drawing the next one, and the screen is cleared again when the app exits.
- The cursor hides during playback and reappears at the end, so the terminal stays tidy.
