import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { useWorkspace } from "../../hooks/useWorkspace";
import { buildTakeoverPrompt } from "../../lib/takeoverPrompt";
import "./kitMigration.css";

/**
 * After the mechanical take-over of an LMBrain standard project (#23), the
 * semantic pass is the agent's. This card offers the prompt for it while
 * the Lite roadmap is still empty; once milestones exist, the conversion
 * happened and the card goes away. `.lmbrain/` stays as an archive.
 */
export function TakeoverCard() {
  const { state, showToast } = useWorkspace();
  const workspace = state.currentWorkspace;
  const inventory = workspace?.standard_project ?? null;
  const milestones = state.roadmap?.milestones?.length ?? state.pulseData?.milestones?.length ?? 0;
  if (!workspace || !inventory || milestones > 0) return null;

  const copyPrompt = async () => {
    const prompt = buildTakeoverPrompt({ projectPath: workspace.path, inventory });
    try {
      await navigator.clipboard.writeText(prompt);
      showToast("Take-over prompt copied. Paste it into the lead agent in your terminal.");
    } catch {
      showToast("Could not copy to the clipboard.");
    }
  };

  const leftBehind = inventory.left_behind.map((family) => `${family.family} (${family.count})`).join(", ");

  return (
    <Card accent>
      <Eyebrow>Taken over from LMBrain standard</Eyebrow>
      <p className="lt-kitmig-summary">
        The kit is in place and <code>.lmbrain/</code> stays untouched as an archive. The roadmap is empty on purpose: the agent converts{" "}
        {inventory.milestones.length} standard milestone{inventory.milestones.length === 1 ? "" : "s"} and {inventory.specs_total} spec
        {inventory.specs_total === 1 ? "" : "s"} into Lite milestones and tasks through the <code>lite_*</code> tools, so every one of them is validated and logged.
        {leftBehind ? (
          <>
            {" "}
            Not carried, by design: <span className="lt-kitmig-warn">{leftBehind}</span>.
          </>
        ) : null}
      </p>
      <div className="lt-kitmig-actions">
        <button type="button" className="lt-btn lt-btn--primary" onClick={() => void copyPrompt()}>
          <Icon name="content_copy" size={13} />
          Copy take-over prompt
        </button>
      </div>
    </Card>
  );
}
