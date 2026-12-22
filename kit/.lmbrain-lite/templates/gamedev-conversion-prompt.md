# Conversion prompt for a standard game project

You are the Project Lead. Convert the standard kit of this project to the gamedev kit.

Project path: {{PROJECT_PATH}}

The project kit must be version 1.2.0 or later before you start. If it is older, stop and ask the operator to migrate the kit first.

Read `.lmbrain-lite/AGENT.md`, `.lmbrain-lite/WRITING.md` and `.lmbrain-lite/profiles/gamedev/GAMEDEV.md` before you change project material.

1. Check the git state. Work on a clean tree or a dedicated branch.
2. Call `lite_digest`. It gives the profile. Stop if the profile is not `standard`.
3. Read the game material in `knowledge/`, `docs/`, `Artifacts/`, capture scripts, test scenes and custom metrics.
4. Ask the operator which engine the project uses if the repository does not show it.
5. Call `lite_profile_set` with `profile: gamedev` and engine `unity`, `godot`, `unreal` or `custom`. Then read the new engine skills in `.lmbrain-lite/skills/`.
6. Move or summarize game design material in `.lmbrain-lite/knowledge/game-design.md`. Keep links to the source pages.
7. Move or summarize art material in `.lmbrain-lite/look/ART-DIRECTION.md`. Keep links to the source pages.
8. Propose reference pictures for `.lmbrain-lite/look/references/`. Ask the operator to confirm each reference before you copy it.
9. Read the capture scripts. Record their repeatable shots in `.lmbrain-lite/look/shots.json`.
10. Read the labs and test scenes. Record their purpose and launch commands in `.lmbrain-lite/scenes.md`.
11. Read the performance values in custom metrics and tasks. Record their source and limits in `.lmbrain-lite/budgets.json`.
12. Read the private agent memory of this project if the host exposes it. Do not read the memory of another project.
13. Convert game rules from that memory into project skills and classes in `.lmbrain-lite/look/checklist.md`. Write the kind after each class: look, feel or audio.
14. Keep the source of each rule. Do not invent a rule when no source supports it.
15. Do not create a milestone or task without a source. Ask the operator before you propose new work.
16. Give the operator a report of converted material, missing material and material that you did not convert.

Keep existing project material unless the operator asks you to move or delete it. Write all new text in ASD-STE100 Simplified Technical English.
