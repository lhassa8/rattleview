# How the film was made

[`vale.mp4`](../media/vale.mp4) shows the real window of [`examples/vale`](../../examples/vale), photographed after each step of a game that was planned to the song. The backdrop, the pointer, the sparks and the text were drawn around it. The game runs faster than it does for a player.

The music is *The Reaping Song* (the folk version), from 2:02 to its end. The song itself isn't in this repository.

1. **`plan.py BEATS CHECKS PLAN`** says what to click when. `BEATS` is a file with the time of each beat, a line each. `CHECKS` becomes the `checks.rt` of a copy of `vale`, and `PLAN` has the times.
2. **Photograph the window.** This needs a copy of the kit whose `Driver::steps` calls `screencapture -x -o -lWINDOW` after each step, as `0000.png` and on, and writes where each click was to `places.txt`: the step's number, x and y, in points from the window's top left.
3. **`make.sh SHOTS PLAN SONG OUT`** draws the frames, with `film.swift` and the vale's own `scene.swift`, and has `ffmpeg` put them together. It takes about three minutes.

The pictures in the game are drawn by [`examples/vale/art`](../../examples/vale/art), which says how at its top.
