import { useEffect, useRef, useState } from "react";
import { useWorkspace } from "../hooks/useWorkspace";
import { getWikiPage, searchContent } from "../lib/commands";
import type { SearchResult } from "../lib/commands";
import type { AppView } from "../types";
import { Icon } from "./Shared/Icon";
import { NAV_ITEMS } from "./Layout/navItems";

export function CommandPalette() {
  const { state, navigateTo, closeCmdk, triggerLeaveWorkspace, setWikiPage } = useWorkspace();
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
        style={{ position: "fixed", inset: 0, background: "rgba(6,9,12,.6)", backdropFilter: "blur(4px)", zIndex: 50, border: "none", cursor: "default" }}
      />
      {/* eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions */}
      <div
        onClick={(e) => e.stopPropagation()}
        className="lt-modal-box"
        style={{ position: "fixed", top: "14vh", left: "50%", transform: "translateX(-50%)", width: 580, maxWidth: "92vw", padding: 0, overflow: "hidden", zIndex: 51 }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 11, padding: "14px 17px", borderBottom: "1px solid var(--line)" }}>
          <Icon name="search" size={16} style={{ color: "var(--dim)" }} />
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
            style={{ flex: 1, fontSize: 13.5, color: "var(--text)", background: "transparent", border: "none", outline: "none", fontFamily: "inherit" }}
          />
          <kbd className="lt-mono lt-dim" style={{ fontSize: 10.5, border: "1px solid var(--line-2)", borderRadius: 4, padding: "0 5px" }}>
            ESC
          </kbd>
        </div>

        {query.length < 2 && (
          <div style={{ padding: 8 }}>
            <div className="lt-eyebrow" style={{ padding: "8px 10px 4px", margin: 0 }}>
              Navigate
            </div>
            {NAV_ITEMS.map((item) => (
              <button type="button" key={item.key} className="lt-nb" style={{ padding: "8px 11px", fontSize: 13 }} onClick={() => go(item.key)}>
                <Icon name={item.icon} size={15} style={{ color: "var(--cyan)" }} />
                <span style={{ flex: 1, color: "var(--text)" }}>{item.label}</span>
              </button>
            ))}
            <div className="lt-eyebrow" style={{ padding: "12px 10px 4px", margin: 0 }}>
              Actions
            </div>
            <button type="button" className="lt-nb" style={{ padding: "8px 11px", fontSize: 13 }} onClick={() => go("settings")}>
              <Icon name="settings" size={15} />
              <span style={{ flex: 1, color: "var(--text)" }}>Settings</span>
            </button>
            <button
              type="button"
              className="lt-nb"
              style={{ padding: "8px 11px", fontSize: 13 }}
              onClick={() => {
                triggerLeaveWorkspace();
                closeCmdk();
              }}
            >
              <Icon name="leave" size={15} />
              <span style={{ flex: 1, color: "var(--text)" }}>Leave workspace…</span>
            </button>
          </div>
        )}

        {query.length >= 2 && (
          <div style={{ padding: 8, maxHeight: 320, overflowY: "auto" }}>
            {searching && <div className="lt-empty" style={{ textAlign: "center" }}>Searching…</div>}
            {!searching && results.length === 0 && <div className="lt-empty" style={{ textAlign: "center" }}>No results found.</div>}
            {results.map((r) => (
              <button type="button" key={r.path} className="lt-nb" style={{ flexDirection: "column", alignItems: "flex-start", gap: 3, padding: "8px 11px" }} onClick={() => void openResult(r)}>
                <span className="lt-id">{r.path}</span>
                <span className="lt-muted" style={{ fontSize: 12, lineHeight: 1.4 }}>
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
