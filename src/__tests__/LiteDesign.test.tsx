import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Icon } from "../components/Shared/Icon";
import html from "../../index.html?raw";

const sources = import.meta.glob<string>("../**/*.{tsx,ts,css}", { query: "?raw", import: "default", eager: true });

describe("Lite design contract", () => {
  it("keeps font icons and compatibility palette aliases out of source", () => {
    const forbidden = [
      ["material", "symbols", "outlined"].join("-"),
      ...["bg-primary", "bg-secondary", "bg-tertiary", "bg-hover", "bg-active", "border-primary", "border-secondary", "border-hover", "text-primary", "text-secondary", "text-tertiary", "text-muted", "accent-primary", "accent-light", "accent-gradient", "red-light"].map((name) => "--" + name),
    ];
    for (const [path, content] of Object.entries(sources)) {
      for (const token of forbidden) expect(content, `${path} must not use ${token}`).not.toContain(token);
    }
    expect(html).not.toContain(["Material", "Symbols"].join("+"));
  });
  it("keeps colour literals out of component stylesheets", () => {
    // Replacing the palette aliases was not enough: raw hex survived and kept
    // parts of the UI on the standard app's purple-tinted greys. Colour belongs
    // to the tokens in global.css, which is the only place it may be written.
    for (const [path, content] of Object.entries(sources)) {
      if (!path.endsWith(".css") || path.includes("styles/global.css")) continue;
      const literals = content.match(/#[0-9a-fA-F]{3,8}/g) ?? [];
      expect(literals, `${path} must use tokens, not colour literals`).toEqual([]);
    }
  });
  it.each(["download", "close", "refresh", "shield", "content_copy", "open_in_new", "visibility", "visibility_off", "article", "html", "key", "call_merge", "check_circle", "error", "hourglass_bottom", "hourglass_top", "cancel", "skip_next", "remove", "history", "pending", "help", "link", "design_services", "folder_special", "edit_document", "schema", "logo", "maximize", "restore"])("renders %s locally without a font or fallback glyph", (name) => {
    const { container } = render(<Icon name={name} />);
    const icon = container.querySelector("svg")!;
    expect(icon).toHaveAttribute("data-icon", name);
    expect(icon).toHaveAttribute("aria-hidden", "true");
    expect(icon.querySelector("path, rect, circle")).not.toBeNull();
    expect(icon.innerHTML).not.toContain("M12 3 21 8v8l-9 5-9-5V8z");
    expect(icon.textContent).toBe("");
  });
});
