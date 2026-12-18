import "./CommandPalette.css";
import { useEffect, useRef, useState } from "react";
import { useWorkspace } from "../hooks/useWorkspace";
import { getWikiPage, searchContent } from "../lib/commands";
import type { SearchResult } from "../lib/commands";
import type { AppView } from "../types";
import { Icon } from "./Shared/Icon";
import { visibleNavItems } from "./Layout/navItems";

export function CommandPalette() {
  const { state, navigateTo, closeCmdk, goToPicker, setWikiPage } = useWorkspace();
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    if (query.length < 2) return;
    let cancelled = false;
    const timer = setTimeout(async () => {
      setSearching(true);
      try {
        const res = await searchContent(query);
        if (!cancelled) setResults(res);
      } catch {
        if (!cancelled) setResults([]);
      } finally {
        if (!cancelled) setSearching(false);
      }
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query]);

  const openResult = async (result: SearchResult) => {
    const fullPath = state.currentWorkspace ? `${state.currentWorkspace.path}/.lmbrain-lite/${result.path}` : result.path;
    try {
      const page = await getWikiPage(fullPath);
      setWikiPage(page);
      navigateTo("wiki");
    } catch (err) {
      console.error("Failed to open search result:", err);
    }
  };

  const go = (view: AppView) => navigateTo(view);

  return (
    <>
      <button
        type="button"
        aria-label="Close palette"
        onClick={closeCmdk}
        className="lt-command-palette-1"
      />
      {/* eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions */}
      <div
        onClick={(e) => e.stopPropagation()}
        className={["lt-modal-box", "lt-command-palette-2"].filter(Boolean).join(" ")}

      >
        <div className="lt-command-palette-3">
          <Icon name="search" size={16} className="lt-command-palette-4"  />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") closeCmdk();
            }}
            placeholder="Search the brain…"
            aria-label="Search the brain"
            className="lt-command-palette-5"
          />
          <kbd className={["lt-mono lt-dim", "lt-command-palette-6"].filter(Boolean).join(" ")} >
            ESC
          </kbd>
        </div>

        {query.length < 2 && (
          <div className="lt-command-palette-7">
            <div className={["lt-eyebrow", "lt-command-palette-8"].filter(Boolean).join(" ")} >
              Navigate
            </div>
            {visibleNavItems(state.currentWorkspace?.profile).map((item) => (
              <button type="button" key={item.key} className={["lt-nb", "lt-command-palette-9"].filter(Boolean).join(" ")}  onClick={() => go(item.key)}>
                <Icon name={item.icon} size={15} className="lt-command-palette-10"  />
                <span className="lt-command-palette-11">{item.label}</span>
              </button>
            ))}
            <div className={["lt-eyebrow", "lt-command-palette-12"].filter(Boolean).join(" ")} >
              Actions
            </div>
            <button type="button" className={["lt-nb", "lt-command-palette-9"].filter(Boolean).join(" ")}  onClick={() => go("settings")}>
              <Icon name="settings" size={15} />
              <span className="lt-command-palette-11">Settings</span>
            </button>
            <button
              type="button"
              className={["lt-nb", "lt-command-palette-9"].filter(Boolean).join(" ")}

              onClick={() => {
                void goToPicker();
                closeCmdk();
              }}
            >
              <Icon name="leave" size={15} />
              <span className="lt-command-palette-11">Leave workspace</span>
            </button>
          </div>
        )}

        {query.length >= 2 && (
          <div className="lt-command-palette-13">
            {searching && <div className={["lt-empty", "lt-command-palette-14"].filter(Boolean).join(" ")} >Searching…</div>}
            {!searching && results.length === 0 && <div className={["lt-empty", "lt-command-palette-14"].filter(Boolean).join(" ")} >No results found.</div>}
            {results.map((r) => (
              <button type="button" key={r.path} className={["lt-nb", "lt-command-palette-15"].filter(Boolean).join(" ")}  onClick={() => void openResult(r)}>
                <span className="lt-id">{r.path}</span>
                <span className={["lt-muted", "lt-command-palette-16"].filter(Boolean).join(" ")} >
                  {r.snippet}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
