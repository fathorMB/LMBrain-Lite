import "./HistorySearchPanel.css";
import { Icon } from "../Shared/Icon";
import { useEffect, useState, useRef, useMemo } from "react";
import { listen } from "@tauri-apps/api/event";
import { sessionGetTranscript } from "../../lib/commands";
import { stripAnsi } from "../../lib/ansi";

interface HistorySearchPanelProps {
  sessionId: string;
  onClose: () => void;
}

function escapeRegExp(string: string) {
  return string.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function HistorySearchPanel({ sessionId, onClose }: HistorySearchPanelProps) {
  const [rawTranscript, setRawTranscript] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [matchCase, setMatchCase] = useState(false);
  const [loading, setLoading] = useState(true);
  const [selectedLines, setSelectedLines] = useState<Record<number, boolean>>({});
  const [autoscroll, setAutoscroll] = useState(true);
  const [copiedFeedback, setCopiedFeedback] = useState(false);

  const scrollContainerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    let active = true;

    // Fetch complete transcript
    sessionGetTranscript(sessionId)
      .then((data) => {
        if (active) {
          setRawTranscript(data);
          setLoading(false);
        }
      })
      .catch((err) => {
        console.error("Failed to load transcript:", err);
        if (active) setLoading(false);
      });

    // Listen to real-time session outputs
    const unlistenPromise = listen<{ id: string; data: string }>("session-output", (event) => {
      if (event.payload.id === sessionId && active) {
        setRawTranscript((current) => current + event.payload.data);
      }
    });

    return () => {
      active = false;
      unlistenPromise.then((fn) => fn());
    };
  }, [sessionId]);

  const lines = useMemo(() => {
    if (!rawTranscript) return [];
    const cleanText = stripAnsi(rawTranscript);
    // Keep trailing line breaks
    return cleanText.split(/\r?\n/);
  }, [rawTranscript]);

  const filteredLines = useMemo(() => {
    if (!searchQuery.trim()) {
      return lines.map((text, idx) => ({ text, originalIndex: idx }));
    }
    const query = matchCase ? searchQuery : searchQuery.toLowerCase();
    return lines
      .map((text, idx) => ({ text, originalIndex: idx }))
      .filter((item) => {
        const lineText = matchCase ? item.text : item.text.toLowerCase();
        return lineText.includes(query);
      });
  }, [lines, searchQuery, matchCase]);

  // Autoscroll logic
  useEffect(() => {
    if (!autoscroll || !scrollContainerRef.current || searchQuery.trim() !== "") return;
    const container = scrollContainerRef.current;
    container.scrollTop = container.scrollHeight;
  }, [lines.length, autoscroll, searchQuery]);

  const handleScroll = () => {
    const container = scrollContainerRef.current;
    if (!container) return;
    const isAtBottom = container.scrollHeight - container.scrollTop - container.clientHeight < 20;
    setAutoscroll(isAtBottom);
  };

  const handleToggleSelect = (index: number) => {
    setSelectedLines((prev) => ({
      ...prev,
      [index]: !prev[index],
    }));
  };

  const selectedCount = useMemo(() => {
    return Object.values(selectedLines).filter(Boolean).length;
  }, [selectedLines]);

  const handleCopySelected = async () => {
    const selectedTexts = lines
      .map((text, idx) => (selectedLines[idx] ? text : null))
      .filter((t): t is string => t !== null);

    if (selectedTexts.length === 0) return;

    try {
      await navigator.clipboard.writeText(selectedTexts.join("\n"));
      setCopiedFeedback(true);
      setTimeout(() => setCopiedFeedback(false), 2000);
    } catch (err) {
      alert("Failed to copy selected text: " + err);
    }
  };

  const handleClearSelection = () => {
    setSelectedLines({});
  };

  const highlightMatch = (text: string, query: string) => {
    if (!query || !query.trim()) return <span>{text}</span>;
    try {
      const parts = text.split(new RegExp(`(${escapeRegExp(query)})`, matchCase ? "g" : "gi"));
      return (
        <span>
          {parts.map((part, i) =>
            part.toLowerCase() === query.toLowerCase() ? (
              <mark
                key={i}
                className="lt-history-search-panel-1"
              >
                {part}
              </mark>
            ) : (
              part
            )
          )}
        </span>
      );
    } catch {
      return <span>{text}</span>;
    }
  };

  const visibleLimit = 1500;
  const limitedLines = filteredLines.slice(0, visibleLimit);

  return (
    <div
      className="lt-history-search-panel-2"
    >
      {/* Header bar */}
      <div
        className="lt-history-search-panel-3"
      >
        <span className="lt-history-search-panel-4">
          Session Transcript Search
        </span>
        <button
          onClick={onClose}
          className="lt-history-search-panel-5"
        >
          <Icon name="close" size={18} />
        </button>
      </div>

      {/* Control Actions & Search */}
      <div className="lt-history-search-panel-6">
        <input
          type="text"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          placeholder="Search logs..."
          className="lt-history-search-panel-7"
        />

        <div className="lt-history-search-panel-8">
          <label className="lt-history-search-panel-9">
            <input
              type="checkbox"
              checked={matchCase}
              onChange={(e) => setMatchCase(e.target.checked)}
              className="lt-history-search-panel-10"
            />
            Match case
          </label>

          <span className="lt-history-search-panel-11">
            {filteredLines.length} / {lines.length} lines
          </span>
        </div>

        {/* Selection actions bar */}
        {selectedCount > 0 && (
          <div
            className="lt-history-search-panel-12"
          >
            <span className="lt-history-search-panel-13">
              {selectedCount} lines selected
            </span>
            <div className="lt-history-search-panel-14">
              <button
                onClick={handleCopySelected}
                className="lt-history-search-panel-15"
              >
                {copiedFeedback ? "Copied!" : "Copy Selected"}
              </button>
              <button
                onClick={handleClearSelection}
                className="lt-history-search-panel-16"
              >
                Clear
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Log lines area */}
      <div
        ref={scrollContainerRef}
        onScroll={handleScroll}
        className="lt-history-search-panel-17"
      >
        {loading ? (
          <div className="lt-history-search-panel-18">
            Loading transcript...
          </div>
        ) : filteredLines.length === 0 ? (
          <div className="lt-history-search-panel-18">
            No matching lines found.
          </div>
        ) : (
          <div className="lt-history-search-panel-19">
            {limitedLines.map((line) => {
              const isSelected = !!selectedLines[line.originalIndex];
              return (
                <div
                  key={line.originalIndex}
                  role="button"
                  tabIndex={0}
                  onClick={() => handleToggleSelect(line.originalIndex)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      handleToggleSelect(line.originalIndex);
                    }
                  }}
                  className={["lt-history-search-panel-24", (isSelected ? "lt-history-search-panel-20" : "lt-history-search-panel-21"), (isSelected ? "lt-history-search-panel-22" : "lt-history-search-panel-23")].filter(Boolean).join(" ")}
                >
                  {/* Line Number */}
                  <span
                    className="lt-history-search-panel-25"
                  >
                    {line.originalIndex + 1}
                  </span>

                  {/* Text */}
                  <span
                    className="lt-history-search-panel-26"
                  >
                    {highlightMatch(line.text, searchQuery)}
                  </span>
                </div>
              );
            })}

            {filteredLines.length > visibleLimit && (
              <div
                className="lt-history-search-panel-27"
              >
                Showing first {visibleLimit} of {filteredLines.length} matching lines. Narrow down your search query.
              </div>
            )}
          </div>
        )}
      </div>

      {/* Autoscroll Floaty Badge */}
      {!autoscroll && searchQuery.trim() === "" && (
        <button
          type="button"
          onClick={() => {
            setAutoscroll(true);
            if (scrollContainerRef.current) {
              const container = scrollContainerRef.current;
              container.scrollTop = container.scrollHeight;
            }
          }}
          className="lt-history-search-panel-28"
        >
          <Icon name="arrow_downward" size={13} />
          New output available
        </button>
      )}
    </div>
  );
}
