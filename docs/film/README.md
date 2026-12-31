# How the video was made

[`rattleview.mp4`](../media/rattleview.mp4) follows one small app from `rk new` to its proof, then shows what else the kit can do.

The windows, the code and the output from `rk` are all real. `rk prove` really did reject the bug, and the second result is for the fixed app. Building and proving take anywhere from a few seconds to half a minute, and we cut that waiting. The backdrop, the pointer, the panels around the code, the strip of menu bar and the captions were drawn for the video. The weather is what the server returned on December 30, 2026.

The music is *The Reaping Song* (the folk version), from 2:02 to the end. The song itself isn't in this repository.

1. [`tea/`](tea) is the app with its bug still in place, so `rk prove docs/film/tea` rejects it. In the video it starts at 0:00, where the bug would strike a second after the app opens. The copy here starts at 2:00, so it runs for two minutes first. The video also uses a version fixed with `saturating_sub(1)`, and four versions with the first zero, one, two and three parts of its `view`.
2. The pictures come from a modified copy of the kit in which each window draws itself to a file after every step, at two pixels per point. `cNNNN.png` files are from `rk check`, and `sNNNN.png` files are from `rk shake FOLDER 70 3`. Each has its own folder: `stage0` to `stage3`, `tea`, and the ten examples. `sketch`, `water` and `weather` used special checks that draw a landscape, log a week of drinking water, and look up three cities. `tea/log` has the position of the button that gets clicked. `vale/gNNNN.png` files are from a real game.
3. `make.sh SHOTS BEATS SONG OUT` draws the frames with `film.swift` and has `ffmpeg` combine them with the song. `BEATS` is a file with the time of each beat, one per line. This takes a few minutes.
