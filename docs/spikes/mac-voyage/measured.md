# Mac Voyage measurements

The production layout is a Cargo workspace. The binary composes the Voyage page and the shell. Voyage uses the model and shared kit. The shell takes a page factory, so it does not depend on Voyage. The kit and shell have independent dependencies. A single-crate build is the control.

| Concern and workload | Source lines | Clean build | Leaf edit | Kit edit | Allocated target | Executable | Classic-size estimate and assumption |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Unmodified app at fe7bd77c17 | 6,646 | 57.15 s | — | — | 4.00 GiB | 113.06 MiB | One colour-parser implementation edit took 1.21 s. Neither page nor shared kit existed in this checkout. |
| Parser control · Single crate | 11,048 | 55.74 s | 1.34 s | 1.28 s | 4.03 GiB | 113.78 MiB | See measured 370k point |
| Parser control · Eight page crates, static | 11,031 | 58.65 s | 1.51 s | 1.47 s | 3.73 GiB | 114.25 MiB | See measured 370k point |
| Parser control · Eight page crates, platform dylib | 11,032 | 92.84 s | 1.73 s | 1.42 s | 4.42 GiB | 57.10 MiB | See measured 370k point |
| Parser control · Single crate | 100,043 | 93.94 s | 4.74 s | 3.50 s | 4.18 GiB | 127.56 MiB | See measured 370k point |
| Parser control · Eight page crates, static | 100,026 | 56.89 s | 3.29 s | 4.21 s | 4.14 GiB | 127.93 MiB | See measured 370k point |
| Parser control · Eight page crates, platform dylib | 100,027 | 79.48 s | 1.76 s | 1.76 s | 4.32 GiB | 70.77 MiB | See measured 370k point |
| Parser control · Single crate | 370,088 | 72.39 s | 6.13 s | 5.78 s | 5.60 GiB | 169.41 MiB | Measured at target size |
| Parser control · Eight page crates, static | 370,071 | 55.44 s | 2.01 s | 3.01 s | 5.50 GiB | 169.08 MiB | Measured at target size |
| Parser control · Eight page crates, platform dylib | 370,072 | 55.06 s | 1.82 s | 2.68 s | 5.66 GiB | 111.90 MiB | Measured at target size |

The generated payload consists of reachable copies of the app’s colour parser, with its tests removed. The harness builds the GPUI executable from an empty target directory, changes an implementation constant in one page, then changes an implementation predicate in the shared kit. Each timing includes Cargo startup and linking. The target measurement uses allocated filesystem blocks after both edits. The executable measurement uses file length. Source counts include blank lines and comments in app and generated Rust source and exclude dependencies and the build script.

At 11k lines the static modular leaf edit rebuilt one page and the consuming app. The kit edit rebuilt the kit, all eight pages and the consuming app. These are individual timings on a shared Mac. The small differences in elapsed time at this size do not establish a speed advantage.

## What the build measurements support

**Keep the modular workspace with static linking as the default.** At 370k parser lines the static workspace saved 4.13 seconds on the page edit and 2.77 seconds on the kit edit relative to the single crate. Adding a platform dylib to the workspace saved a further 0.19 and 0.32 seconds respectively. Its roughly 56 MiB smaller executable excludes the separately loaded libraries. Its target occupied more disk. The cold runs varied enough that fitting a linear trend would give spurious precision. The table uses a direct observation at the requested source size.

A second experiment used the small split app itself. A shell dylib reduced its one-page edit from 2.422 to 2.110 seconds. The kit edit rose from 1.912 to 2.361 seconds. The app experiment grouped the shell into the dylib. The generated workload grouped the platform. These measure different linking boundaries. The parent Job also reported a 27.8-second real-app edit. Its source change, target state and compiler trace are unavailable here. The ten-second goal needs confirmation with representative GPUI views.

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

For 50 Voyages, record the event rate per Voyage, payload size and burst pattern. Coalesce invalidation by affected view and frame. Bound the overlay history, batch log writes off the frame path if a trace shows contention, and expose dropped or delayed events. Measure event-to-display latency alongside CPU and queue depth. Otherwise an apparent improvement could come from withholding updates. The existing log path serializes each envelope and writes to locked stderr synchronously, making the destination’s speed part of the experiment.

### Measure presented frames and memory independently

At 60 Hz, a frame has 16.67 ms. At 120 Hz, it has 8.33 ms. A cheap Render callback measures only part of that budget. Layout, text shaping, GPU submission and compositor scheduling can each introduce a missed presentation. Capture median and p95/p99 frame intervals during a fixed scroll, count missed refreshes and repeat after turning animation off. Zed found presentation irregularities even when its renderer finished well inside the budget. [Zed’s Metal pipeline investigation](https://zed.dev/blog/120fps)

For memory, compare a settled empty window with the same window after loading and scrolling the fixture. Record process footprint, peak during load, retained memory after closing and whether the fixture owns distinct strings or repeatedly references static text. A fixture with identical borrowed message bodies understates a real 20,000-message conversation. Keep the viewport, display refresh rate and image cache state with the result. Project by messages, blocks, live event rate and visible avatar instances. A 34-fold increase in source lines alone specifies none of those workloads.
