# How the film was made

[`rattleview.mp4`](../media/rattleview.mp4) follows one small app from `rk new` to its proof, and then shows what else the kit does.

**What is real:** the windows, the code, and what `rk` says. The bug is one that `rk prove` refused, and the second answer is for the corrected app. **What isn't:** the time. Building and proving take seconds to half a minute, and the film leaves the waiting out. The backdrop, the pointer, the panels around the code, the piece of menu bar and the text were drawn. The weather is what the server said on 30 December 2026.

The music is *The Reaping Song* (the folk version), from 2:02 to its end. The song itself isn't in this repository.

1. **[`tea/`](tea) is the app,** with the bug still in it: `rk prove docs/film/tea` refuses it. The film also uses it corrected, with `saturating_sub(1)`, and with the first none, one, two and three parts of its `view`.
2. **The pictures** need a copy of the kit that has each window draw itself into a file after each step, at two pixels a point. `cNNNN.png` are from `rk check`, and `sNNNN.png` from `rk shake FOLDER 70 3`. There is a folder for each: `stage0` to `stage3`, `tea`, and the ten examples. `sketch`, `water` and `weather` had other checks for it, which draw a landscape, drink for a week and ask for three cities. `tea/log` has the place of the button that is clicked. `vale/gNNNN.png` are from a game that was played.
3. **`make.sh SHOTS BEATS SONG OUT`** draws the frames with `film.swift`, and has `ffmpeg` put them together with the song. `BEATS` is a file with the time of each beat, a line each. It takes some minutes.
