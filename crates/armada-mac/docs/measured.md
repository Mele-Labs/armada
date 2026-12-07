# Native Voyage fixture measurements

**Keep the static Cargo workspace.** A warm touch of the real Voyage page rebuilt the runnable app in 1.23 s. With 370k lines of generated GPUI views, the earlier static workspace took 2.249 s for a leaf edit and 3.242 s for a kit edit. The clearest runtime limit on the finished fixture is the 100-portrait view. Both motion settings exceed the 16.67 ms budget for 60 Hz.

## Finished page on the Mac

Apple M5 Pro, 48 GiB, macOS 27.0.1, rustc 1.98.1. Native debug executable unless marked release. Times below use milliseconds unless marked otherwise.

| Concern | Before or control | Finished page | How measured |
| --- | --- | --- | --- |
| Warm one-file rebuild | Owner’s earlier 10,900-line build 27.8 s | Static workspace 1.230 s. Turning off Voyage debug info took 1.285 s | Touch dashboard/mod.rs, build runnable executable, median of three after warm-up per profile. Historical baseline used a different revision. |
| Developer disk | Earlier target 3.1 GB, debug executable 118 MB | Target 4.32 GiB, debug executable 130.27 MB | Allocated target from du, executable length in decimal MB. Target includes incremental history. |
| Installed app | Earlier bundle 117 MB, profile unspecified | Release 31.51 MiB, stripped release 24.90 MiB | Allocated signed .app with identical resources before and after strip -x. |
| Source lookup | 1,000-ID fixture median 14.14 ms | 67.12 ms for two operations on the real tree | Hold Option, read voyage-signal-state, exact rg search then read matching line. Stopwatch covers search and file read. The overlay also supplies the path and line directly. |
| Observability | See 50-Voyage control below | Activity displays frame interval, estimated missed 60 Hz refreshes, process RSS and six recent events. Typing produced 121 log entries including open. | Read the process-specific armada-voyage-PID.log in the native temporary directory. Activity shows the full path. Misses are estimates from callback intervals. |
| Editable blocks | 2,000-block and 200-open-page controls below | Typing p50 2.131, p95 2.368 | 120 injected keys in a focused native block through draw submission. Return inserts, slash opens the menu, drag handles reorder. |
| Overview launch and idle memory | Fresh process with warm filesystem caches | 219.99 to first draw, 126.63 MiB resident after startup | Parent process launch to first native draw marker, then ps RSS. One launch, no reboot. |
| Thread | Idle overview 126.63 MiB | 2,000 messages 124.86 MiB before scroll, 125.16 MiB after. Scroll p50 4.143, p95 4.529 | Loaded Conversation and sent 120 scroll events. Overview and Conversation have different contents. See paired size controls below. |
| 6 visible portraits | Still p50/p95 3.271/3.729, CPU 17.1% | Working animated 3.105/3.821, CPU 16.1% | Full crew view, 120 paced draws per mode |
| 30 visible portraits | Still 6.661/7.273, CPU 26.9% | Working animated 6.796/14.370, CPU 31.2% | Same workload |
| 100 visible portraits | Still 34.820/41.343, CPU 35.4% | Working animated 19.053/31.359, CPU 51.7% | Both modes exceed the 60 Hz budget at the median |

The portrait sample repeats the fixture crew roles. Only working roles animate. CPU is process CPU time divided by elapsed time, where one busy core is 100%. Each sample waits 16 ms between draws. Draw submission excludes presentation and the timer wait. The still and animated rows each describe one run. Their difference at 100 portraits does not establish that animation makes rendering faster.

Build with `cargo build --manifest-path crates/armada-mac/Cargo.toml --target-dir crates/armada-mac/target`. Run the resulting debug/armada-mac with ARMADA_MAC_CAPTURE and ARMADA_MAC_PNG set to the state and output path. For the measured workloads set ARMADA_MAC_SAMPLE_FRAMES=1 and choose voyage-typing, voyage-scroll or voyage-avatars. Set ARMADA_MAC_MESSAGES for thread size, ARMADA_MAC_AVATARS for portrait count, and ARMADA_MAC_MOTION=idle for still portraits. The benchmark writes JSON log envelopes to stderr. Read `msg` for the launch and sample markers and `fields.median_us` and `fields.p95_us` for the completed sample.

Native captures show the [overview](pictures/voyage.png), [conversation](pictures/voyage-chat.png), [editable page](pictures/voyage-document.png), [activity](pictures/voyage-events.png) and [source locations](pictures/voyage-parts.png).

The production layout is a Cargo workspace. The binary composes the Voyage page and the shell. Voyage uses the model and shared kit. The shell takes a page factory, so it does not depend on Voyage. The kit and shell have independent dependencies. A single-crate build is the control.

| Concern and workload | Measured size | Build or runtime measurement | Disk or resident memory | Classic-size estimate and curve |
| --- | --- | --- | --- | --- |
| Unmodified app at fe7bd77c17 | 6,646 lines | 57.15 s clean · — leaf · — kit | 4.00 GiB target · 113.06 MiB executable | One colour-parser implementation edit took 1.21 s. Neither page nor shared kit existed in this checkout. |
| Parser control · Single crate | 11,048 lines | 55.74 s clean · 1.34 s leaf · 1.28 s kit | 4.03 GiB target · 113.78 MiB executable | See measured 370k point |
| Parser control · Eight page crates, static | 11,031 lines | 58.65 s clean · 1.51 s leaf · 1.47 s kit | 3.73 GiB target · 114.25 MiB executable | See measured 370k point |
| Parser control · Eight page crates, platform dylib | 11,032 lines | 92.84 s clean · 1.73 s leaf · 1.42 s kit | 4.42 GiB target · 57.10 MiB executable | See measured 370k point |
| Parser control · Single crate | 100,043 lines | 93.94 s clean · 4.74 s leaf · 3.50 s kit | 4.18 GiB target · 127.56 MiB executable | See measured 370k point |
| Parser control · Eight page crates, static | 100,026 lines | 56.89 s clean · 3.29 s leaf · 4.21 s kit | 4.14 GiB target · 127.93 MiB executable | See measured 370k point |
| Parser control · Eight page crates, platform dylib | 100,027 lines | 79.48 s clean · 1.76 s leaf · 1.76 s kit | 4.32 GiB target · 70.77 MiB executable | See measured 370k point |
| Parser control · Single crate | 370,088 lines | 72.39 s clean · 6.13 s leaf · 5.78 s kit | 5.60 GiB target · 169.41 MiB executable | Measured at target size |
| Parser control · Eight page crates, static | 370,071 lines | 55.44 s clean · 2.01 s leaf · 3.01 s kit | 5.50 GiB target · 169.08 MiB executable | Measured at target size |
| Parser control · Eight page crates, platform dylib | 370,072 lines | 55.06 s clean · 1.82 s leaf · 2.68 s kit | 5.66 GiB target · 111.90 MiB executable | Measured at target size |
| GPUI views · Single crate | 12,118 lines | 38.27 s clean · 1.35 s leaf · 1.33 s kit | 4.14 GiB target · 122.36 MiB executable | See measured 370k point |
| GPUI views · Eight page crates, static | 12,101 lines | 31.52 s clean · 1.47 s leaf · 1.55 s kit | 3.89 GiB target · 122.67 MiB executable | See measured 370k point |
| GPUI views · Eight page crates, platform dylib | 12,102 lines | 43.38 s clean · 1.43 s leaf · 1.59 s kit | 4.39 GiB target · 63.67 MiB executable | See measured 370k point |
| GPUI views · Single crate | 100,129 lines | 47.45 s clean · 2.44 s leaf · 2.51 s kit | 4.68 GiB target · 154.85 MiB executable | See measured 370k point |
| GPUI views · Eight page crates, static | 100,112 lines | 45.01 s clean · 1.83 s leaf · 2.22 s kit | 4.68 GiB target · 154.87 MiB executable | See measured 370k point |
| GPUI views · Eight page crates, platform dylib | 100,113 lines | 47.63 s clean · 1.71 s leaf · 2.12 s kit | 4.85 GiB target · 95.85 MiB executable | See measured 370k point |
| GPUI views · Single crate | 370,004 lines | 76.92 s clean · 6.88 s leaf · 7.27 s kit | 7.32 GiB target · 254.19 MiB executable | Measured at target size |
| GPUI views · Eight page crates, static | 369,987 lines | 58.50 s clean · 2.25 s leaf · 3.24 s kit | 7.22 GiB target · 251.84 MiB executable | Measured at target size |
| GPUI views · Eight page crates, platform dylib | 369,988 lines | 56.85 s clean · 2.18 s leaf · 3.06 s kit | 7.39 GiB target · 193.19 MiB executable | Measured at target size |
| Find code from part ID | 30 → 1,000 IDs | Search and open, median 13.98 → 14.14 ms, p95 16.74 → 19.01 ms. In-memory lookup averaged 94 → 215 ns. | — | At 1,000 IDs use 14.14 ms median and 19.01 ms p95. Assume linear scan cost in source bytes plus fixed process startup, logarithmic ordered-map lookup. |
| Scroll the Voyage thread | 5 messages | 1.09 ms median · 1.42 ms p95 | 74.0 MiB RSS | At 20k use the measured endpoint. Assume linear retained message bytes and viewport-limited draw work. |
| Scroll the Voyage thread | 2000 messages | 2.88 ms median · 3.79 ms p95 | 76.5 MiB RSS | At 20k use the measured endpoint. Assume linear retained message bytes and viewport-limited draw work. |
| Scroll the Voyage thread | 20000 messages | 2.90 ms median · 3.69 ms p95 | 83.8 MiB RSS | At 20k use the measured endpoint. Assume linear retained message bytes and viewport-limited draw work. |
| Event counters only | 1 Voyages | 0.14 ms median · 0.23 ms p95 | 68.3 MiB RSS | Control for the matching event rate. |
| Voyage overlay and log | 1 Voyages | 0.42 ms median · 0.63 ms p95 | 71.3 MiB RSS | At 50 live Voyages use the 50-Voyage point. Assume linear cost per delivered event and displayed counter. |
| Event counters only | 50 Voyages | 0.12 ms median · 0.17 ms p95 | 68.4 MiB RSS | Control for the matching event rate. |
| Voyage overlay and log | 50 Voyages | 2.72 ms median · 3.14 ms p95 | 72.4 MiB RSS | At 50 live Voyages use the 50-Voyage point. Assume linear cost per delivered event and displayed counter. |
| Draw shared animated crew portraits | 6 per window × 1 windows | 0.24 ms median · 0.34 ms p95 | 70.2 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Draw shared animated crew portraits | 30 per window × 1 windows | 0.50 ms median · 0.79 ms p95 | 70.4 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Draw shared animated crew portraits | 100 per window × 1 windows | 1.20 ms median · 2.03 ms p95 | 70.8 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Draw shared animated crew portraits | 6 per window × 3 windows | 0.39 ms median · 0.47 ms p95 | 73.8 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Draw shared animated crew portraits | 30 per window × 3 windows | 0.97 ms median · 1.16 ms p95 | 73.9 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Draw shared animated crew portraits | 100 per window × 3 windows | 2.95 ms median · 4.28 ms p95 | 74.7 MiB RSS | At 100 per window across three windows use the measured endpoint. Assume linear draw cost in visible instances, with shared images. |
| Switch page in the open-page tree | 20 blocks/page × 1 open pages | 0.97 ms median · 1.32 ms p95 | 72.0 MiB RSS | At 200 open pages use the measured endpoint. Assume linear memory in all retained blocks and viewport-limited drawing. |
| Switch page in the open-page tree | 2000 blocks/page × 1 open pages | 1.47 ms median · 2.01 ms p95 | 72.9 MiB RSS | At 200 open pages use the measured endpoint. Assume linear memory in all retained blocks and viewport-limited drawing. |
| Switch page in the open-page tree | 2000 blocks/page × 200 open pages | 3.34 ms median · 4.47 ms p95 | 101.4 MiB RSS | At 200 open pages use the measured endpoint. Assume linear memory in all retained blocks and viewport-limited drawing. |

The parser payload consists of reachable copies of the app’s colour parser, with its tests removed. The harness builds the GPUI executable from an empty target directory, changes an implementation constant in one page, then changes an implementation predicate in the shared kit. Each timing includes Cargo startup and linking. The target measurement uses allocated filesystem blocks after both edits. The executable measurement uses file length. Source counts include blank lines and comments in app and generated Rust source and exclude dependencies and the build script.

At 11k lines the static modular leaf edit rebuilt one page and the consuming app. The kit edit rebuilt the kit, all eight pages and the consuming app. These are individual timings on a shared Mac. The small differences in elapsed time at this size do not establish a speed advantage.

## Runtime conditions and limits

The runtime probe used GPUI 0.3.11 on an Apple M5 Pro with 48 GiB of RAM, macOS 27.0.1 and Rust 1.98.1. Each workload started in a fresh dev-profile process. Five warm-up cycles preceded 60 timed cycles separated by a 16 ms timer. Times include submitting state changes and forcing a GPUI window draw and clear for every window. They exclude the timer, compositor presentation and time between frames. RSS is process resident size after the sequence. Native window creation, fonts, allocator and renderer contribute to the roughly 70 MiB floor. The reported p95 describes the 60 draws within one process.

The source lookup used 100 exact-ID searches with warm filesystem caches, ten part declarations per file, and included opening the reported file and verifying the source line. The separate ordered-map lookup used one million successful probes. These measure mechanical lookup after the ID is known. Human discovery time was outside the experiment.

The observability fixture advanced each Voyage once per cycle, wrote one real app log line per event to a regular file, and drew one counter per Voyage. At 50 Voyages the median increment over counters alone was 2.60 ms per batch. At 120 Hz that consumes 31% of one frame budget before other UI work. Real event arrival bursts and slow log consumers can make it worse. The page fixture retained distinct text for every block and used two virtual lists for the tree and active page. At 400,000 retained blocks its RSS reached 101.4 MiB. The thread used the Voyage kit’s variable-height list with distinct 150-byte-class messages and scrolled 17 indices per cycle. Total RSS rose about 7.3 MiB between 2k and 20k. The avatar runs reused three GIF assets across all visible instances. With 300 visible portraits, the combined sequential draw p95 was 4.28 ms. Unique portraits, larger textures and actual presentation intervals need separate measurements.

Classic-size runtime figures in the table are conditional on the owner’s specified loads. They are direct endpoint observations in a native fixture. The 370k source experiment measured compilation separately. Adding cold code to a binary has no defensible 34× multiplier for scrolling or lookup. Full app contention, event transport, and simultaneous peak loads across all five workloads were outside the runtime fixture.

## What the build measurements support

**Keep the modular workspace with static linking as the default.** At 370k parser lines the static workspace saved 4.13 seconds on the page edit and 2.77 seconds on the kit edit relative to the single crate. Adding a platform dylib to the workspace saved a further 0.19 and 0.32 seconds respectively. Its roughly 56 MiB smaller executable excludes the separately loaded libraries. Its target occupied more disk. The cold runs varied enough that fitting a linear trend would give spurious precision. The table uses a direct observation at the requested source size.

A second experiment used the small split app itself. A shell dylib reduced its one-page edit from 2.422 to 2.110 seconds. The kit edit rose from 1.912 to 2.361 seconds. The app experiment grouped the shell into the dylib. The generated workload grouped the platform. These measure different linking boundaries. The parent Job also reported a 27.8-second real-app edit. Its source change, target state and compiler trace are unavailable here. At 370k generated GPUI lines the static workspace met the ten-second leaf-edit goal at 2.249 s, versus 6.877 s in one crate. The dev dylib saved 69 ms on the leaf edit and 180 ms on the kit edit in this single run. Each generated view implements Render with fourteen nested child divs and click closures. The leaf edit changes a label and the kit edit changes a shared predicate. The harness retains a page factory for each view. These edits do not reproduce the independently reported 27.8-second case.

## Rust and GPUI performance decisions

### Follow the edit through the dependency graph

A page implementation should depend on a small model and the kit. The binary supplies a page factory to the shell. The shell can then link a different page without importing its types. In the eight-page control, Cargo rebuilt a single page and the consumer for a leaf edit. A private kit implementation change reached all eight consumers. A stable public signature improves compatibility, but Cargo can still schedule dependent units after an implementation edit. Keep rapidly changing page policy out of the shared kit.

Read Cargo’s timing graph from the final executable back through the units that blocked it. A long serial unit on that path is a better candidate for splitting than a large crate already compiling in parallel. Record both total wall time and the names of rebuilt units. A warm no-op build establishes the cost of invoking Cargo. A clean target measures dependency compilation and build scripts. An edited runnable executable includes code generation and linking. Each answers a different engineering question. [Cargo build timings](https://doc.rust-lang.org/cargo/reference/timings.html)

### Compile the UI shapes that developers actually edit

Rust generates machine code for concrete uses of generic functions. A closure at each event-handler site has its own type. Repeated widget builders, listeners, and generic helpers can therefore produce more compiler work than repeated arithmetic or parsing with the same line count. Type-checking, monomorphization, LLVM and final linking have different remedies. A useful experiment moves repeated row construction into one concrete helper and measures the same build and frame workload before and after. Erasing a type with GPUI’s AnyElement at a component boundary can limit the public type surface. Erasing every child adds indirection and needs a runtime measurement of its own. [Rust compiler guide](https://rustc-dev-guide.rust-lang.org/backend/monomorph.html)

For comparable numbers, keep the toolchain, target triple, enabled features, linker, build profile and generated source fixed. Alternate the two edits several times. Report the median, spread and any contention with other builds. Include an edit in a commonly used kit function as well as one in a leaf view. Increasing only the number of independent pages does little to simulate a single exceptionally large page or a change to a heavily used generic signature.

### Pay separately for development, distribution and observability

Use the existing incremental dev profile and line-table debug information as the starting point. Keep the dynamic variant in its own target directory so flipping flags does not invalidate the static cache. Compare release configurations against launch latency, scrolling and distributed bytes. Thin LTO, fewer codegen units and a different optimization level can change both runtime and link time. Compare installed bytes including dylibs and symbols, plus the allocated development target after a fixed sequence of edits. A smaller executable alone cannot establish a smaller installation. [Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)

Inspect duplicate versions and enabled features on the critical path. The app currently enables GPUI test support in its normal graph. Check which capture or fixture entry points require it before moving it. Watch the font and token build inputs explicitly so an unrelated page edit does not regenerate embedded assets. Reusing a target with different flags, feature sets or generated inputs can invalidate an otherwise warm build. [Cargo dependency inspection](https://doc.rust-lang.org/stable/cargo/commands/cargo-tree.html) · [Build-script change detection](https://doc.rust-lang.org/cargo/reference/build-scripts.html) · [Cargo rebuild FAQ](https://doc.rust-lang.org/cargo/faq.html)

### Keep work proportional to the visible region

The Voyage conversation has wrapped messages, so a variable-height GPUI list owns its scroll state across renders. Its callback builds visible rows plus overdraw. A uniform list fits tables with a genuinely fixed row height. A wrapped paragraph or large accessibility text can break that assumption and distort scroll position. Retain message identities when appending, and measure a jump to the middle of a long thread as well as sequential scrolling. Metadata and message bodies still consume memory for the full thread even when only a few rows are drawn. [GPUI list implementation](https://docs.rs/crate/gpui-pre/0.3.11/source/src/elements/list.rs) · [Uniform list implementation](https://docs.rs/crate/gpui-pre/0.3.11/source/src/elements/uniform_list.rs)

Two thousand blocks on one page and 200 open pages exercise different costs. Keep the document model and selection for inactive pages. Measure whether hiding a window actually stops layout, image animation, observers and event processing. For code lookup, record both resolution from a known part ID and discovery of the source location from a displayed element. A string-map microbenchmark measures only the former. Check navigability after a part is renamed or removed.

### Bound animation, event delivery and logging

Share portrait image handles across rows and windows. Decode active animations once where the renderer permits and use still images for idle crew. Encoded bytes, decoded frame buffers and per-window GPU resources have different lifetimes. For example, twenty full 64 × 64 RGBA frames occupy about 320 KiB before texture alignment. One hundred distinct portraits of that shape would occupy about 31 MiB even with tiny compressed assets. Count distinct assets, visible instances and windows separately.

For 50 Voyages, record the event rate per Voyage, payload size and burst pattern. Coalesce invalidation by affected view and frame. Bound the overlay history, batch log writes off the frame path if a trace shows contention, and expose dropped or delayed events. Measure event-to-display latency alongside CPU and queue depth. Otherwise an apparent improvement could come from withholding updates. The Customise branch formats each event and writes a line to stderr synchronously, making the destination’s speed part of the experiment.

### Measure presented frames and memory independently

At 60 Hz, a frame has 16.67 ms. At 120 Hz, it has 8.33 ms. A cheap Render callback measures only part of that budget. Layout, text shaping, GPU submission and compositor scheduling can each introduce a missed presentation. Capture median and p95/p99 frame intervals during a fixed scroll, count missed refreshes and repeat after turning animation off. Zed found presentation irregularities even when its renderer finished well inside the budget. [Zed’s Metal pipeline investigation](https://zed.dev/blog/120fps)

For memory, compare a settled empty window with the same window after loading and scrolling the fixture. Record process footprint, peak during load, retained memory after closing and whether the fixture owns distinct strings or repeatedly references static text. A fixture with identical borrowed message bodies understates a real 20,000-message conversation. Keep the viewport, display refresh rate and image cache state with the result. Project by messages, blocks, live event rate and visible avatar instances. A 34-fold increase in source lines alone specifies none of those workloads.
