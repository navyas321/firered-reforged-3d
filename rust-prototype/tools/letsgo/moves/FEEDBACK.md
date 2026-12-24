# The screen's feedback: how it is to be drawn (src/feedback.rs, values in made_move.rs)

Brilliant Diamond's moves alone use it. The reader gives two steps (FORM.md): `feedback_on` (on or off) and `feedback` (over `at` to `to`: weight,
zoom, turn, bright, contrast, saturation, hue, way). What `way` (0 to 9) picks, the unit of `hue`, and whether a `feedback` step glides to its values
or sets them at once are not known. Read here: it glides, as the screen's colour does; `turn` is in degrees; `way` does nothing.

## What is kept
The last composed picture of the 3D scene: an image of the scene image's own size and form (`display.rs`, `SceneTarget`). Two of them, used in turn,
because a pass cannot read the image it writes. Made when a look with feedback starts, released when it ends: a move without the steps makes nothing.

## When it is drawn
After the scene's camera has drawn its frame and before the picture is shown under the HUD, so the text box and the health boxes leave no trail.

    new = mix(this frame, colour(last kept, at zoom and turn about the middle), weight)

`new` is shown and is what is kept for the next frame. On the first frame of a run there is no last picture: it is this frame's. Outside the kept
picture's edge (a zoom under 1, a turn) the sample is clamped to the edge.

The values are the game's per frame of 30 a second. A frame of `dt` seconds takes `weight^(30 dt)`, `zoom^(30 dt)`, `turn * 30 dt`, and the colour's
changes the same way (`value^(30 dt)`), so a trail is as long at any frame rate.

## What it costs at 1920 x 1080 (a reckoning from the buffer's size, not measured)
| | |
|---|---|
| one picture, 4 bytes a pixel | 8,294,400 bytes |
| the two kept pictures, while a look uses them | 16,588,800 bytes of video memory |
| one pass a frame: two pictures read, one written | about 24.9 MB moved, about 1.5 GB a second at 60 frames |
| pixel work | one full-window pass of two samples and a few multiplies, as the mosaic's is one sample |

With the game drawing at another size, all of it goes with the number of pixels.

## The shader
A UI material drawn by a second camera into the kept image, in the shader check. Not warmed: the first two pictures of a run take
nothing of the last one, so a pipeline still building shows no dark frame.

## The game's unit tests (each to be seen failing first)
1. The values at a frame, from a made-up move: nothing before `feedback_on` 1; on with no `feedback` step yet: weight 0; a step over frames 5 to 8 is
   half way at 6.5; after `feedback_on` 0: nothing, and a later on starts from no weight.
2. Frame rate: two frames of 1/60 s leave the same weight, zoom and turn as one of 1/30 s.
3. Neutral values (zoom 1, turn 0, bright, contrast and saturation 1, hue 0) change nothing in the kept picture's colour or place.
4. A move with no such step asks for no pass and no picture, in every frame of its look.
5. The first frame of a run takes this frame as the last one: nothing of an earlier move shows.
6. The look ends (or is skipped): the pass and both pictures are gone.
