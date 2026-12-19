# Bootstrap prompt for a game project

Use this prompt after the repository and the operator confirm that the project is a game. Read `.lmbrain-lite/AGENT.md`, `.lmbrain-lite/WRITING.md` and `.lmbrain-lite/profiles/gamedev/GAMEDEV.md` first.

1. Ask the operator for the game premise, player experience, visual target, engine and reference machine. Ask for reference pictures for `.lmbrain-lite/look/references/`.
2. Call `lite_profile_set` with `profile: gamedev` and engine `unity`, `godot`, `unreal` or `custom`. The tool adds missing profile files and does not replace project material. Then read the new engine skills in `.lmbrain-lite/skills/`.
3. Write the confirmed decisions in `.lmbrain-lite/knowledge/game-design.md` and the visual target in `.lmbrain-lite/look/ART-DIRECTION.md`. Mark proposals that need an operator decision.
4. Write the first shot list in `.lmbrain-lite/look/shots.json`. Include the camera poses, fixed resolution and deterministic seed for repeatable captures.
5. Write the test scene and launch command in `.lmbrain-lite/scenes.md`. Write the reference machine and performance limits in `.lmbrain-lite/budgets.json`.
6. Propose M-01 as the game harness. Give it tasks for the launch command, scripted capture of every shot, a state dump and deterministic seeds. Include the spatial checks and engine hygiene. Do not propose a feature before this harness works.
7. Do not start M-01. Ask the operator to approve it and report missing references or decisions.

Write all text in ASD-STE100 Simplified Technical English. Use the language of the last operator message in the conversation.
