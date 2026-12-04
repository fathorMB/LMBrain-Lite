# Unity dead-code reproduction (#65)

`Fixture.cs` was indexed in an isolated temporary directory with tokensave 7.16.0 (`tokensave init <directory> --no-git-hook --cpu-usage low`). The report that prompted this issue used kit 1.0.1 and snapshot commit `a8ff268`; it was not rebuilt against Soundcheck for this reproduction.

The index has no incoming edges for the three Unity messages, `Unused`, or `Ordinary.Awake`. The snapshot must distinguish the Unity parent class from the ordinary one. The index has `annotates` edges from `RuntimeInitializeOnLoadMethod` and `MenuItem` to their methods; the earlier snapshot query did not recognize these attributes. The snapshot can filter those cases locally.

The index has no incoming `uses` or `calls` edge for `Callback` despite the `Action action = Callback` method-group assignment. This is an upstream tokensave indexing gap; this fixture does not establish whether other delegate forms are affected. The snapshot cannot safely infer this reference from the graph alone. `Setup` itself has no callers and is also a dead candidate.

The regression in `quality.rs` models the relevant indexed nodes and edges. Filtering currently recognizes direct `MonoBehaviour` and `ScriptableObject` bases, not indirect inheritance, aliases, every Unity message, or all framework-specific attributes. It excludes static methods but does not validate callback parameters or return types. Names of custom attributes or base classes that coincide with Unity names can be mistaken for Unity APIs.

Set `LMBRAIN_UNITY_FIXTURE_INDEX` to the indexed fixture directory and run `cargo test -p lmbrain-core unity_real_index_when_available -- --ignored` to check a real index.
