# Review: first game sounds (client), 2026-12-09

Reviewer: Sonnet 5.5, medium effort. Reviewed `e8efc1a..52cc04d` (branch `claude/project-thread-7q0vp6`). Brief: `REVIEW-sound.md`.

## Result

No P1. Two P2 findings, both about running behaviour that cannot be checked without Unreal Engine. Five P3 findings. The two claims in the brief hold: `build.sh` passes all 13 checks, and nothing under `sim/` changed. The Unreal C++ was **not compiled** (no Engine in the cloud); it was read for API use only.

## Findings

### P2-1 Procedural sound waves may never end

`UBbAudio::PlaySamples` (`BbAudio.cpp`) makes one `USoundWaveProcedural` for each sound, queues the PCM, sets `Duration` and `bLooping = false`, and spawns it with `bAutoDestroy = true`. `Playing` is cleaned by `IsPlaying()`.

I could not confirm that the Engine ends a procedural wave when its queue is empty. A procedural wave normally keeps asking for data and gets silence; whether a finite `Duration` stops it is a point I could not verify without the Engine source. If it does not stop, every bat, glove, bounce and voice keeps one audio voice and one `UAudioComponent` open. After a few pitches the voice limit (32 by default) is reached and later sounds are dropped or steal older ones. `Playing` would also grow without bound.

Suggested fix: stop each component itself once its length has passed (a `FTimerHandle`, or `Playing` entries with a stop time that `PlayBetween` checks), and cap `Playing` (stop the oldest above about 48). Check on the laptop: log `Playing.Num()` after one full game; it must fall back to near 0 between pitches.

### P2-2 Bounce and wall cues come from guessing on the ball path

`NoteSounds` takes 3 samples of the ball at `SimTickS = 1/60 s` and calls a bounce when the middle one is under 0.3 m, falling faster than 1 m/s, and the next one rises. Reasons for concern:

- A ball falling at 25 m/s drops 0.42 m per tick, so the middle sample is above 0.3 m in about 30% of landings. The next triple then straddles the bounce and may or may not pass the rise test. Some bounces of fly balls will be missed or late by up to 1 tick. (Computed from the thresholds, not measured.)
- A ball that rolls into the wall under 0.3 m high (a common double) matches neither branch: no wall sound.
- The wall branch (`P1.Size() > 60`, direction reversal) also fires on a fielder's deflection beyond 60 m, and never fires for the backstop or foul-ground walls (all under 60 m). The park's wall pieces are exported (`BbWallPiece` in `bb_ffi.h`); the distance to them would be a direct test.

Suggested check (laptop): for 20 saved plays, list the cues next to the ball's height trace and count misses and false cues. A fix that needs no guessing is to export the sim's own ground and wall contacts in the timeline; that is a sim/FFI change and not for this client change.

### P3-1 Surface test repeats the sim's field, and differs from it

`Surface` in `NoteSounds` is a copy of the dirt rule in `bb_physics::ground::Field::dirt_at`, with differences: no 13-ft circles round the bases, no base paths on the first and third sides' outer ends, the home circle is centred at the plate apex (the sim's centre is `HOME_CIRCLE_CENTER_M`), and the outer dirt arc is also applied in foul ground (the sim: fair only). The sound can then say "grass" where the sim bounced on dirt. Export `dirt_at` through the FFI or copy the sim's constants into `BbPark`, and state the source in a comment.

### P3-2 Checks in `sound_tool.cpp`

Independent of the implementation: the sweet-zone and node checks (the numbers are Russell's, 2017, not read back from the code), `same seed → same sound` and the WAV round trip against the original samples. Weak or partly circular: "louder the harder" (amplitude scales with speed by construction), "fast pitch pops 2.5-5 kHz" and "glove quieter than mitt" (the design's own aim, not an outside measure), "bending-mode share, sweet < half" (the aim of the model; it does test that the mode shapes work, so keep it). None is a pure restatement, so no change is required; say in `sound.md` that these check direction only. The hard-coded `/tmp/bb_sound_check.wav` is fine on the laptop; use `std::tmpnam` or a build-dir path if the tool is ever run on Windows.

### P3-3 WAV reader

Safe on truncated and hostile input. I ran 3,000,000 mutated and truncated headers (random bytes, random cut, random `fmt` size) through `ReadWav` under AddressSanitizer and UBSan: no fault; 300,034 were still read as valid. Reading the code agrees: every chunk read is bounded by `Len`, `data` is clipped to what is present, and 8-bit or unknown formats return an empty clip. Limits (not faults): a `data` chunk before `fmt ` is skipped (silent clip), and the harness's own null-pointer warning came from my empty test vector, not the reader. The test `a cut-off WAV reads as no clip` only cuts at 20 bytes; a cut inside the data would be a better test but is not needed.

### P3-4 Cues lost on a long frame

`SoundJumpS = 0.25 s`: a frame longer than 0.25 s (a hitch while shaders compile, or a slow laptop) drops the cues in it, and the bat crack can be lost. Play the cues of a jump up to about 0.5 s if the speed is 1x, and drop only jumps larger than that (a real skip is much larger).

### P3-5 Smaller points

- `C.bFlag = Info.pitch_call == 5` in the contact branch cannot be true (a foul tip has no contact time, line 3099 handles it). Harmless; remove or comment.
- A foul tip makes three sounds: the tick (bat), the mitt, and the umpire's "strike" if the summary says strike. This is right for a real foul tip; keep.
- Bat contact point comes from `SampleDrawn` (the drawn bat). If the drawn bat is retimed for the picture, the place on the bat is the drawn one, not the sim's. Check on the laptop with `BB_SWING` logs that `FromTipM` has the sim's spread.
- Inside/outside: `bInside = (plate_x > 0) == bBatterOnFirstSide`. `+X` is toward first base, and `bLeftBox` is true when the box is at +X (`Out.Spot.X > 0`), so a pitch toward the batter's side is inside. Correct. If there is no batter note it falls back to a right-hand batter; fine.
- Units: sim metres in the lambdas (`Surface`, `P1.Size() > 60`) and Unreal cm in `Catch.At`, `N.At.Z < 30`, `CallNearCm`: consistent. `Mps` is cm per tick divided by 100: correct.

## Unreal API read (not compiled)

Checked by reading, against UE 5 signatures from memory: `SpawnSoundAtLocation` argument order (volume, pitch, start, attenuation, concurrency, autodestroy) matches; `FSoundAttenuationSettings` field names (`AttenuationShapeExtents`, `FalloffDistance`, `DistanceAlgorithm`, `dBAttenuationAtMax`) exist; `USoundWaveProcedural::SetSampleRate` and `QueueAudio` exist; `IFileManager::FindFilesRecursive` argument order is right; `Engine` is in `Build.cs`, so no new module is needed; `TObjectPtr` and `UPROPERTY` use is right; brace-initialised `FCatch`, `FBounce`, `FSlide` do not narrow (float to double, int32 to int). No shadowed local names found in `NoteSounds` (lambda parameters `At`, `T`, `Agent` do not collide with function-scope names; I did not search the whole `Tick`). Not checked: exact signatures in 5.8, and the `-Wshadow` result for the whole file.

## Verification

- `git diff --stat e8efc1a..52cc04d`: 11 files, all under `client/`, `docs/`, `.gitignore` and `observations.md`; none under `sim/`.
- `client/Tools/sound/build.sh`: 13 `ok`, `0 failure(s)`, listening set written.
- `ReadWav` fuzz (3,000,000 cases, ASan+UBSan): no fault.
- Not done: compile in Unreal; any listening; any run of a game; the bounce miss rate (P2-2) and component lifetime (P2-1).

## Resolution

2026-12-09, by the author (commit after 52cc04d on the same branch). Not compiled in Unreal (no engine in the cloud); the laptop build is the next check. No re-review: small fixes, the sound tool's checks still pass.

- **P2-1 fixed.** Each sound is stopped once its length (+0.1 s) has passed, whatever the engine does with an empty procedural queue, and at most 48 play at once (the oldest stops). `Prune` runs every frame. `BB_SOUND_PLAYING play=… playing=…` is logged at each pitch for the laptop check (near 0 expected).
- **P2-2 fixed in part.** Bounce: any turn from falling (faster than 1 m/s) to rising with the ball under 0.6 m, timed where the incoming line meets the ground, so a fast landing between two samples is no longer missed or late. Wall: the ball within 1 m of a wall piece of the park (`BbPark` wall loop: fence, side walls, backstop; not a dugout opening) and under its top, whose run along the ground turns back or loses half its speed; at most one wall sound per 0.3 s. Low rollers and the backstop now sound; a fielder's deflection away from a wall does not. The sim export of its own contacts is noted in docs/sound.md §4 as later work.
- **P3-1 fixed.** The surface test is now a copy of `bb_physics::ground::Field::dirt_at` (its constants and order), with the source named.
- **P3-2:** docs/sound.md now says the other checks test direction only. The temp path stays (the tool runs on Linux).
- **P3-3:** no change (thanks for the fuzzing).
- **P3-4 fixed.** The jump limit is 0.5 s.
- **P3-5:** the impossible foul-tip flag in the contact branch is removed. The drawn bat's contact point (`FromTipM`) is to be checked on the laptop.
