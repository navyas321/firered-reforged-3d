# PAUSE-CHECKPOINT: stretch 5 builder (#427, work/stretch-5)

State at pause (owner is gaming; nothing of mine is to run):
- PR #427 draft, base next/0.17.0, tip pushed 4bab4b1d (merge of next/0.17.0). Local commits after it, NOT pushed:
  "Story smoke: note what a battle waits on every 1200 frames" (diagnostic only).
- Chain results: smoke walked LT. SURGE, Vermilion tree again, Route 9, Rock Tunnel (loss retrained by battles), Lavender,
  Route 8, Underground Path, Celadon, EEVEE (roof room). Furthest beat: "A second Pokemon: EEVEE from the roof room".
- Open stop: Celadon Game Corner Rocket grunt (trainer 357): foe fainted, "Foe RATICATE fainted!" line stays, battle never ends
  (about 57000 frames). Unknown if game or smoke fault. A diagnostic leg (task bx8f15qoo, 420 s from
  s5-run\story\start\story-state-eevee.json) was started and was killed or not finished: its result may be missing.
- To resume: powershell -File s5-run\go5.ps1 (rebuild first with s5-run\exe.ps1 if the exe is gone), read the "in battle:" notes
  in the run's story-smoke-errors.log, find why the battle waits, fix as a rule with one test, then go on with the chain from
  the last state (s5-run\story\next.json / legs\leg5\story-state-06.json, After "A second Pokemon: EEVEE from the roof room").
- Left after that: Game Corner, Rocket Hideout, Pokemon Tower, FUJI, POKe FLUTE, the two SNORLAX, Routes 12-15, Fuchsia, KOGA.
  Safari beats wait on work/safari-cycling. Part B of design\STRETCH-5-gaps.md and the PR comment need the final result.
- Rules kept: rule 18 (no owner install as assets), no time estimates, one PC job at a time, FR3D_HEAVY_SLOTS=2.
