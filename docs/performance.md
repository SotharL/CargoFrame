# Performance

CargoFrame is meant to sit in the tray for days and cost almost nothing, then feel instant when
the shortcut is pressed. This page lists the budgets, how each one is checked, and what has
actually been measured. It is honest about what has **not** been measured on a real computer yet.

## Budgets

| What | Budget | CI gate |
|------|--------|---------|
| Tray-only process, memory | under 40 MB | anonymous memory ≤ budget +20% (Linux); private bytes reported (Windows) |
| Tray-only process, CPU while idle | about 0% | ≤ 2% over 10 s |
| Shortcut → capture complete (4K screen) | under 150 ms | the picture is ready to show in ≤ 120 ms +20% (release build) |
| Crop of a 4K picture | under 20 ms | ≤ 20 ms +20% |
| Shortcut → usable CargoFrame window | under 250 ms warm, under 700 ms cold | measured on a virtual display, ≤ budget +20% |
| Settings window, cold | under 500 ms | ≤ budget +20% |
| JavaScript each window loads up front | 250 KB gzip | ≤ 250 KB +20% (`scripts/ci/check-budgets.mjs`) |

"+20%" is the margin the plan allows for a noisy machine. Shared CI runners are slower than a
desktop, so the timing steps run with `CARGOFRAME_PERF_SCALE=2`, which doubles every time budget.
That keeps them useful as a tripwire for a real regression (10× slower, a blocking call on the
wrong thread) without failing on a busy runner.

## How each one is enforced

| Check | Where | Runs |
|-------|-------|------|
| JavaScript size per window | `scripts/ci/check-budgets.mjs` | `ci.yml`, UI job, after the build |
| Capture picture and crop timing | `core/capture/tests/perf.rs` (`#[ignore]`, release only) | `ci.yml`, Rust job, Linux and Windows |
| Idle memory and CPU of the tray-only process | `scripts/e2e/linux-idle.sh` | `bundle.yml`, Linux, release binary |
| Window open times (cold, warm, Settings) | `scripts/e2e/linux-open-times.sh` | `bundle.yml`, Linux, release binary |
| Idle memory and CPU on Windows | `installers/windows/smoke-test.ps1` | `bundle.yml`, Windows, installed program (CPU gated, memory reported) |

While running, the program also times itself (`app/src/timing.rs`): from the shortcut to the
capture being ready, to the window being shown, and to the first painted frame. Settings, System,
*Performance* (System) shows the last numbers. Timings are kept in memory and in the log as plain
milliseconds. They contain no window titles, paths or content, and nothing is sent anywhere.

## Memory modes

Settings, System, Windows kept ready decides what a closed window costs.

| Mode | A closed window | Reopening |
|------|-----------------|-----------|
| Low memory | destroyed at once, web view freed | cold start |
| Balanced (default) | hidden for 5 minutes, then destroyed | instant within 5 minutes, cold after |
| Always warm | hidden and kept | instant |

The tray-only process never holds a web view, whatever the mode.

## Measured so far

Measured on the cloud build machine (Linux, virtual display `xvfb`, software rendering, release
build), last re-run on 7 Nov 2026 after the feedback round. These are the numbers the gates were set against.
The settings window's script grew from 52 to 94 KB with the video pages, the guides and the Discord form; both windows stay far under the 250 KB budget.

| Measurement | Result |
|-------------|--------|
| 4K screenshot to PNG, fast setting | 96 ms (11.7 MB for a screenshot-like picture) |
| Crop 1920×1080 out of 4K | 1.7 ms |
| Shortcut → capture ready (small window) | 3 ms |
| CargoFrame window usable, cold | 736 ms |
| CargoFrame window usable, warm (Balanced, reopened) | 36 ms |
| Settings window open, cold | 686 ms |
| Tray-only process, anonymous memory | 19.7 MB |
| Tray-only process, resident set / proportional set | 100 MB / 79 MB |
| Tray-only process, CPU over the idle window | 0.13% |
| JavaScript up front, CargoFrame window | 52 KB gzip |
| JavaScript up front, Settings window | 94 KB gzip |

## What these numbers do not prove

- **Memory.** The resident set looks large because the process maps the Mesa software renderer
  (an LLVM library) and WebKit's shared libraries as soon as the toolkit opens a display. Those
  pages are shared with other programs and are not CargoFrame's own cost, which is why the
  Linux gate measures anonymous memory and reports the other two. On a real desktop with a GPU
  driver the picture will differ. **The 40 MB budget still has to be confirmed on a reference
  machine**, on Windows 11 and on one GNOME and one KDE desktop.
- **Cold open times.** 736 ms and 684 ms are slightly over the 700 ms and 500 ms budgets on a
  virtual display with software rendering, which is why CI uses a scale of 2. A real GPU should
  be faster, but that is an expectation, not a measurement.
- **Windows.** Capture, window and idle timings on Windows 11 have only the smoke test behind
  them. Nothing was timed on a real Windows desktop.
- **Dragging blocks at 60 fps** in the layout editor was not measured. It was checked by eye in
  a browser, with no animations in the way.
- **A very large capture** (several 4K displays at once) was not timed. Only one display or one
  window is captured at a time.

## While recording

Recording is the one time CargoFrame does real work for long, so the defaults keep what it costs the program being
recorded low (0.7.0):

| Part | Default | Why |
|------|---------|-----|
| Screen copy (Windows) | Desktop Duplication (`ddagrab`) for the main screen; GDI only for another screen, a desktop of several screens, or when Duplication fails | GDI copies the screen through the processor and makes the program being recorded wait for it |
| Encoder | A hardware encoder (NVENC, Quick Sync, AMF; VAAPI on Linux) when it encodes a test picture; x264 `ultrafast` otherwise | Leaves the processor to the program being recorded |
| Conversion | One, to the format the encoder takes (NV12 for hardware, yuv420p for x264), after scaling to 1080 lines | Each conversion of a large picture costs a part of a core |
| Priority | ffmpeg below normal (Windows), `nice 5` (Linux) | A busy PC drops a frame of the clip rather than slowing the program |
| Wayland | GStreamer scales the shared screen to the clip's height before handing it over | A quarter of the bytes cross the local connection and ffmpeg |
| Start | What ffmpeg can do is asked once per ffmpeg file, and learnt in the background after start when a shortcut records | Four runs of ffmpeg and the encoder test are not paid at each press |

Measured on the cloud machine with ffmpeg on a virtual 2560×1440 screen at 30 frames a second (two cores): copying
the screen 0.1 of a core, scaling and converting 0.4, x264 ultrafast at 1080 lines about 0.4, superfast 1.2, veryfast
3.2. The cost on a real Windows PC, with Desktop Duplication and a hardware encoder, is still to be measured.

**Following a window (0.7.1).** With *follow the window* on, the outline round the window was taken down and drawn
again ten times a second while the window moved, and the screens were asked for each time; the recording was of the
whole desktop. Now the screens are read every five seconds, the outline is hidden while the window moves and drawn
again once it has been still for 250 ms, and only the screen the window is on is recorded (then cut to the window),
which on two 1440p screens halves what is copied and converted.

**Several screens (0.7.2).** A recording is kept to about the main screen's pixels (720p to 4K; 1440p when not
known), at most 3840 × 2160, never enlarged, scaled once with the bilinear filter (`recorder::fit_filter`). Ten
seconds of a busy 5760 × 1080 picture (three 1080p screens), 30 frames a second, x264 ultrafast, on the cloud
machine:

| | Processor time | Kept up (10 s) | Peak memory | Clip |
|---|---|---|---|---|
| One core, before (5760 × 1080) | 18 s | no: 19 s to record 10 | 171 MB | 353 MB |
| One core, after (3324 × 622) | 6 s | yes | 113 MB | 15 MB |
| Two cores, before | 19 s | barely: 10.8 s | 235 MB | 353 MB |
| Two cores, after | 6 s | yes | 140 MB | 15 MB |

The picture is noise over a moving pattern, the worst case: a real desktop costs less, and its clip is smaller.

**Shortcuts of any keys (0.7.1).** A shortcut the system can take costs nothing while waiting. Only when one cannot
(more than one key besides the modifiers, a number-pad or media key…) does CargoFrame read the keys' state, every
25 ms on a thread of its own (`GetAsyncKeyState` or the X keymap: a few microseconds each); the thread stops when no
such shortcut is left.

## If a gate fails

1. Read the failing line: each gate prints the measured time next to its budget.
2. Run the same script on your own computer. If it passes there with `CARGOFRAME_PERF_SCALE=1`,
   the runner was just slow: re-run before changing anything.
3. If it fails everywhere, the change is the cause. Do not raise a budget to make a build pass;
   change the plan first (`docs/decisions.md`) so the new number is a decision, not drift.

## Second 7 November round

Nothing here is on the always-on path. The Windows sound capture runs only while a recording runs, on its own thread,
in a small buffer (a fifth of a second), and sends the samples to ffmpeg over a local connection. Formatting is a pass
over the text when a share is built (it scans a bounded stretch around each mark, so a long note stays fast). The
data-page sizes are read when the page opens. The size budgets and the real capture run in the same gate as before
(`scripts/dev/check.sh all`). The recording's cost with sound on a real Windows PC is not yet measured.

## Measuring a recording on a real machine

What a recording costs depends on the graphics card, the screens and ffmpeg's build, so it is measured on the machine
itself. The quickest check is *Settings › Recording › Try a 5-second recording*: it uses the recorder the product
uses, says whether it worked and keeps the clip. To compare captures and encoders with numbers:

- **Windows:** `powershell -ExecutionPolicy Bypass -File scripts\windows\s9-video.ps1` records 10 s with `gdigrab`
  and `ddagrab` and each encoder it finds, and writes `s9-video.log`. Watch Task Manager (GPU, "Video Encode") during
  each run: the script does not read GPU load.
- **Linux, X11:** `scripts/e2e/s9-video-linux.sh` does the same with `x11grab` and writes `s9-video-linux.log`.
  Without a display it records a virtual one, which only proves the script.
- **Linux, Wayland:** `x11grab` cannot see Wayland windows. Record with the desktop's own recorder or OBS at the same
  size and read CPU and memory from `top`.

| Measure | Target |
|---------|--------|
| CPU while recording 1080p30, best encoder | under 10% of the machine |
| CPU while recording 1080p30, software x264 | under 25% of the machine |
| Peak memory of ffmpeg | under 300 MB |
| Clip size for 10 s of a busy screen | under 25 MB (Discord's limit) |
| Dropped or duplicated frames | under 2% |
| Start of recording to first frame | under 500 ms |
| Stop to window open | under 1 s |
| CargoFrame while not recording | unchanged (about 0%) |

