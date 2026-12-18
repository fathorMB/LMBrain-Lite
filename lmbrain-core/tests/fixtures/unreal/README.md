# Unreal dead-code reproduction (#83)

`Source/Fixture/FixtureActor.h` and `FixtureActor.cpp` make a small Unreal Engine actor. `Fixture.uproject` marks the folder as an Unreal project. The fixture does not compile without the engine, and the tests do not compile it.

The fixture was indexed in an isolated temporary directory with tokensave 7.16.0 (`tokensave init <directory> --no-git-hook --cpu-usage low`). The index has these properties:

- The definitions in the `.cpp` file have the visibility `public`, thus the dead-code query does not select them.
- The declarations in the header have the visibility of their section. A `protected` or `private` declaration without a caller is a dead candidate.
- The index has no node for the `UFUNCTION` macro and no call edge from Blueprints, delegates or replication.
- The index has no edge from the engine to a virtual function that a class overrides, for example `BeginPlay`.

The snapshot reads the headers and finds the declarations after each `UFUNCTION` macro. It also keeps each function with `override` in its signature. Thus `HandleOverlap`, `OnRep_Angle` and `BeginPlay` are not dead. `Unused` and `Helper` stay dead.

The filter matches a definition `AClass::Name(` by the name of a reflected function, without a check of the class. It does not read Blueprint assets. A function without `UFUNCTION` that only a Blueprint calls through a C++ wrapper can still show as dead.

Set `LMBRAIN_UNREAL_FIXTURE_INDEX` to the indexed fixture directory and run `cargo test -p lmbrain-core unreal_real_index_when_available -- --ignored` to check a real index.
