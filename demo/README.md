# The README's screenshots and demo

The images in `docs/images/` are recorded, not taken by hand, so they can be redone whenever the
output changes:

```sh
brew install vhs ffmpeg   # VHS 2.0 or later
demo/record.sh            # about a minute and a half
```

then look over the result and commit `docs/images/`. Keep the file names: the README links them
at fixed URLs that published versions keep pointing at.

## How it works

[VHS](https://github.com/charmbracelet/vhs) runs a shell in its own terminal, types what a
`.tape` file says, and saves frames as PNGs or a GIF. `record.sh`:

1. builds `pizza` and the `demo_server` example in release mode,
2. starts [`examples/demo_server.rs`](../examples/demo_server.rs), a stand-in Domino's that
   answers with the responses recorded in `tests/fixtures/dominos/` (the five nearest stores, so
   they fit on screen). The recordings are the same every time, work while stores are closed, and
   can't order anything,
3. runs `pizza` with `PIZZA_API_URL` pointing at the stand-in and `PIZZA_CONFIG` at
   [`config.toml`](config.toml), a made-up customer, and clears any other `PIZZA_*` settings,
4. runs [`screenshots.tape`](screenshots.tape) twice, in a dark terminal (Catppuccin Mocha, into
   `docs/images/dark/`) and a light one (Catppuccin Latte, into `docs/images/light/`),
5. runs [`cart.tape`](cart.tape) the same two ways, for `cart.png`, the cart that
   `pizza order` without `--item` opens,
6. runs [`demo.tape`](demo.tape) in the dark terminal for `demo.gif`.

pizza has no colour themes: it draws in the terminal's own colours, so the two sets differ only in
the colour scheme VHS's terminal is given with `Set Theme`.

The stand-in prices every order the same (the recorded one: a large hand-tossed pizza with
pepperoni), so the tapes order that.

VHS's `Screenshot` saves a frame from slightly later, after the next command has started, so every
screenshot is followed by a short `Sleep`.
