import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { closeWindow } from "../lib/windowClose";

describe("closeWindow", () => {
  it("has the Tauri capability required by the explicit close path", () => {
    const capabilities = JSON.parse(
      readFileSync(
        resolve(process.cwd(), "src-tauri/capabilities/default.json"),
        "utf8",
      ),
    ) as { permissions: string[] };

    expect(capabilities.permissions).toContain("core:window:allow-destroy");
  });

  it("stops the file watcher, then destroys the window, with no confirmation", async () => {
    const order: string[] = [];
    const stopWatcher = vi.fn(async () => {
      order.push("stopWatcher");
    });
    const destroy = vi.fn(async () => {
      order.push("destroy");
    });

    await closeWindow({ stopWatcher, destroy });

    expect(order).toEqual(["stopWatcher", "destroy"]);
  });

  it("still destroys the window when the watcher does not stop", async () => {
    const stopWatcher = vi.fn().mockRejectedValue(new Error("no watcher"));
    const destroy = vi.fn().mockResolvedValue(undefined);

    await closeWindow({ stopWatcher, destroy });

    expect(destroy).toHaveBeenCalledTimes(1);
  });
});
