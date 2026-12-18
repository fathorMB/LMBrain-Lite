---
title: Skills
updated: 2026-11-09
---

# Skills

Skills are Markdown procedures for project work that you do again. Examples: how to run the tests, how to release, how to check a migration. The lead agent and its sub-agents read them. The app shows them. Nothing runs them.

Put one `.md` file for each skill directly in this folder. Use `../templates/skill.md`. Each `.md` file in this folder is a skill, except this README. The default `status` in the frontmatter is `active`.

When you use a skill, write its id in the log line, for example `Ran SKILL-001: all tests pass.` The Skills page then shows where the skill was used.

Write skills in ASD-STE100 Simplified Technical English (see `../WRITING.md`).

## Kit skills and project skills

A kit profile can copy skills into this folder. For example, the gamedev profile copies the skills of the engine and `visual-review.md`. These skills have `source: kit` in the frontmatter. The kit owns them.

- A kit migration replaces a kit skill that the project did not change.
- If the project changed a kit skill, the migration preview shows it as a local change. Merge the change with the operator during the migration.
- The project owns each skill without `source: kit`. A migration never changes it.

Do not edit a kit skill to adapt it for the project. Make a project skill with a different name, for example `capture-unity-project.md`. Do not write `source: kit` in a project skill.
