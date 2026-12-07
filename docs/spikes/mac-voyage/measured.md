# Mac Voyage measurements

The production layout is a Cargo workspace. The binary composes the Voyage page and the shell. Voyage uses the model and shared kit. The shell takes a page factory, so it does not depend on Voyage. The kit and shell have independent dependencies. A single-crate build is the control.

| Concern and workload | Source lines | Clean build | Leaf edit | Kit edit | Allocated target | Executable | Classic-size estimate and assumption |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Unmodified app at fe7bd77c17 | 6,646 | 57.15 s | — | — | 4.00 GiB | 113.06 MiB | One colour-parser implementation edit took 1.21 s. Neither page nor shared kit existed in this checkout. |
| Single crate, matched synthetic payload | 11,048 | 55.74 s | 1.34 s | 1.28 s | 4.03 GiB | 113.78 MiB | 370k run pending |
| Eight page crates and shared kit, static link, matched synthetic payload | 11,031 | 58.65 s | 1.51 s | 1.47 s | 3.73 GiB | 114.25 MiB | 370k run pending |

The generated payload consists of reachable copies of the app’s colour parser, with its tests removed. The harness builds the GPUI executable from an empty target directory, changes an implementation constant in one page, then changes an implementation predicate in the shared kit. Each timing includes Cargo startup and linking. The target measurement uses allocated filesystem blocks after both edits. The executable measurement uses file length. Source counts include blank lines and comments in app and generated Rust source and exclude dependencies and the build script.

At 11k lines the static modular leaf edit rebuilt one page and the consuming app. The kit edit rebuilt the kit, all eight pages and the consuming app. These are individual timings on a shared Mac. The small differences in elapsed time at this size do not establish a speed advantage.
