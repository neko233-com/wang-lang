## Context

Each catalog entry maps to an existing Wang test file. Some also have a hand-written main function that runs only a subset of their tests.

## Decisions

- Discover `@Test` through the checked project. Mark selected routines public only on the in-memory test build. Use the normal WBC builder, verifier, loader and exported call path for every case. This leaves source files, published images and their hot-reload surface untouched.
- Reject missing entries and unresolved lowering. Start with a fresh VM per test, run suites serially for process-wide OS state, and report every failure with package and test identity.
- Use the existing checked numeric facts, explicit conversions and shared binary64 normalization. Raw integer storage must preserve bit patterns.

## Risks

The corpus includes file I/O and temporary changes of working directory. Run it in a separate Rust test binary, restore the original directory on failure and use the same stack budget as Wang's test workers.
