# Rust dead-code reproduction (#66)

Index a copy of this directory in a temporary location with tokensave 7.16.0:

```text
tokensave init <fixture-copy> --no-git-hook --cpu-usage low
```

The `qualified_call` and `imported_call` functions call the free functions of the corresponding names. `unused_target` is imported but never called. In the 7.16.0 index, both call edges instead target the same-named `World` methods; the free functions and `unused_target` have no incoming call or use edges, and `ambiguous_calls` is empty. Without the same-named methods, both calls resolve to their free functions. Thus the index cannot distinguish the two called functions from the unused control, and the snapshot reports all three as dead. Suppressing candidates by name would also hide unrelated unused functions.

For comparison, PXL commit `a3cc482` was exported to a separate temporary directory and indexed with tokensave 7.16.0. Its `gas_amount` free function has no incoming call/use edge; the calls from `explosion`, `gas_region`, and other sites instead target the same-named `World::gas_amount` method. `Body::advance` and `LightMode::next` have incoming call edges at this revision. The original report used kit 1.0.1; this comparison uses the current LMBrain Lite query and a fresh 7.16.0 index, not the original snapshot index.

Upstream follow-up: resolve Rust free-function calls to the module/import target even when an inherent method shares the name, and add cases for qualified calls, grouped imports, and an unused control. Set `LMBRAIN_RUST_DEAD_FIXTURE_INDEX` to the indexed copy and run `cargo test -p lmbrain-core rust_dead_real_index_when_available -- --ignored` to check the snapshot's actual result.
