# Asset records

`manifest.json` has one entry for each asset in `assets`. Change the entries only with `lite_asset_set`. The tool validates each entry and writes a log line.

| Field | Content |
| --- | --- |
| `id` | The stable id: lower-case letters, digits, `_`, `.` and `-`. |
| `name` | The name that the Assets page shows. |
| `class` | An asset class of `triangles_by_asset_class` in `budgets.json`. |
| `source` | `generator`, `store`, `procedural` or `operator`. |
| `generator` | The generator, store or script, for example `meshy`. |
| `prompt` | The generator prompt. The Assets page can copy it. |
| `preview` | A picture of the asset, relative to the workspace root. |
| `path` | The asset file, relative to the workspace root. |
| `triangles` | The triangle count. The page compares it with the budget of the class. |
| `licence` | The licence. The page marks an asset without a licence. |
| `cost` | Generator credits, or the price of a store asset. |
| `status` | `proposed`, `generated`, `imported`, `in-review`, `approved` or `rejected`. |
| `note` | The last note of the operator or the agent. |

The agent sets an asset to `in-review` when it is ready. Only the operator approves or rejects an asset in review, on the Assets page. The operator note goes to the log as an `asset-review` line.
