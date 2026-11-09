import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  ChartFrame,
  ChipFilter,
  DeltaChip,
  DetailDrawer,
  EmptyState,
  KpiTile,
  Legend,
  ProgressRing,
  SegmentBar,
  Skeleton,
  Sparkline,
  TOOLTIP_ID,
  TooltipLayer,
  TooltipRows,
  hideTooltip,
  showTooltip,
  useTooltip,
  type Segment,
} from "../components/Viz";

const WORK: Segment[] = [
  { label: "Done", value: 14, color: "var(--status-done)" },
  { label: "Blocked", value: 2, color: "var(--status-blocked)" },
  { label: "Dropped", value: 0, color: "var(--status-dropped)" },
];

afterEach(() => {
  act(() => hideTooltip());
  vi.unstubAllGlobals();
});

describe("KpiTile", () => {
  it("shows the label, the value, the delta, the now badge and the sparkline", () => {
    const { container } = render(<KpiTile label="Symbols" value={1840} delta={12} deltaLabel="vs M-03" now spark={[1, 2, 4]} />);
    expect(screen.getByText("Symbols")).toBeInTheDocument();
    // Assistive technology reads the final value, not the count.
    expect(container.querySelector(".lt-viz-sr")).toHaveTextContent("1,840");
    expect(screen.getByText("now")).toBeInTheDocument();
    const delta = container.querySelector(".lt-delta")!;
    expect(delta).toHaveClass("lt-delta--good");
    expect(delta).toHaveTextContent("▲ +12 vs M-03");
    expect(container.querySelector(".lt-kpi-spark .lt-spark-line")).toHaveAttribute("d");
  });

  it("shows the hint when there is no delta", () => {
    const { container } = render(<KpiTile label="Saved" value={3} hint="in 7 days" />);
    expect(screen.getByText("in 7 days")).toBeInTheDocument();
    expect(container.querySelector(".lt-delta")).toBeNull();
    expect(container.querySelector(".lt-kpi-spark")).toBeNull();
  });
});

describe("DeltaChip", () => {
  it("gives the direction with an arrow and a sign, and the tone from `good`", () => {
    const { container, rerender } = render(<DeltaChip value={-5} good="down" />);
    const chip = () => container.querySelector(".lt-delta")!;
    expect(chip()).toHaveClass("lt-delta--good");
    expect(chip()).toHaveTextContent("▼ −5");
    rerender(<DeltaChip value={-5} />);
    expect(chip()).toHaveClass("lt-delta--bad");
    rerender(<DeltaChip value={0} />);
    expect(chip()).toHaveClass("lt-delta--flat");
    rerender(<DeltaChip value={9} good="none" />);
    expect(chip()).toHaveClass("lt-delta--flat");
    expect(chip()).toHaveTextContent("▲ +9");
  });
});

describe("Sparkline", () => {
  it("draws a line, an area and the last point", () => {
    const { container } = render(<Sparkline data={[3, 5, 4, 9]} ariaLabel="Notes for each week" />);
    expect(screen.getByRole("img", { name: "Notes for each week" })).toBeInTheDocument();
    expect(container.querySelector(".lt-spark-line")!.getAttribute("d")).toMatch(/^M/);
    expect(container.querySelector(".lt-spark-area")).not.toBeNull();
    expect(container.querySelector(".lt-spark-dot")).not.toBeNull();
  });

  it("is decoration without a label, and draws nothing for less than two points", () => {
    const { container } = render(<Sparkline data={[7]} />);
    const svg = container.querySelector("svg")!;
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg.children).toHaveLength(0);
  });
});

describe("ProgressRing", () => {
  it("draws one arc for a value", () => {
    const { container } = render(
      <ProgressRing value={0.25} ariaLabel="Progress: 25%">
        25%
      </ProgressRing>,
    );
    expect(screen.getByRole("img", { name: "Progress: 25%" })).toBeInTheDocument();
    const arcs = container.querySelectorAll(".lt-ring-arc");
    expect(arcs).toHaveLength(1);
    expect(arcs[0]).toHaveAttribute("stroke-dasharray", "25 75");
    expect(screen.getByText("25%")).toBeInTheDocument();
  });

  it("draws one arc for each segment with a value and names them", () => {
    const { container } = render(<ProgressRing segments={WORK} ariaLabel="Work packages" />);
    expect(screen.getByRole("img", { name: "Work packages: Done 14, Blocked 2" })).toBeInTheDocument();
    expect(container.querySelectorAll(".lt-ring-arc")).toHaveLength(2);
  });
});

describe("SegmentBar", () => {
  it("draws the parts in proportion and the legend", () => {
    const { container } = render(<SegmentBar segments={WORK} legend ariaLabel="Work packages by status" />);
    expect(screen.getByRole("img", { name: "Work packages by status: Done 14, Blocked 2" })).toBeInTheDocument();
    const parts = container.querySelectorAll<HTMLElement>(".lt-segbar-part");
    expect(parts).toHaveLength(2);
    expect(parts[0]!.style.flexGrow).toBe("14");
    expect(container.querySelectorAll(".lt-legend li")).toHaveLength(3);
  });

  it("says that there is no data", () => {
    render(<SegmentBar segments={[]} ariaLabel="Work" />);
    expect(screen.getByRole("img", { name: "Work: no data" })).toBeInTheDocument();
  });
});

describe("ChartFrame", () => {
  it("shows the title, the subtitle, the legend and the chart", () => {
    render(
      <ChartFrame title="Files by language" subtitle="Now" ariaLabel="Bar chart of files" legend={<Legend items={[{ label: "Rust", color: "var(--series-1)" }]} />}>
        <svg data-testid="chart" />
      </ChartFrame>,
    );
    expect(screen.getByRole("figure", { name: "Files by language" })).toBeInTheDocument();
    expect(screen.getByText("Now")).toBeInTheDocument();
    expect(screen.getByText("Rust")).toBeInTheDocument();
    expect(within(screen.getByRole("group", { name: "Bar chart of files" })).getByTestId("chart")).toBeInTheDocument();
  });

  it("shows the loading state, not the chart", () => {
    render(
      <ChartFrame title="Churn" ariaLabel="Churn chart" loading>
        <svg data-testid="chart" />
      </ChartFrame>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Loading: Churn");
    expect(screen.getByRole("figure")).toHaveAttribute("aria-busy", "true");
    expect(screen.queryByTestId("chart")).toBeNull();
  });

  it("shows the empty state with the hint", () => {
    render(
      <ChartFrame title="Churn" ariaLabel="Churn chart" empty emptyTitle="No snapshots yet" emptyHint="Ask the lead to close a milestone.">
        <svg data-testid="chart" />
      </ChartFrame>,
    );
    expect(screen.getByText("No snapshots yet")).toBeInTheDocument();
    expect(screen.getByText("Ask the lead to close a milestone.")).toBeInTheDocument();
    expect(screen.queryByTestId("chart")).toBeNull();
  });

  it("gives the measured size to a chart function", () => {
    let report: ResizeObserverCallback = () => {};
    class FakeObserver {
      constructor(callback: ResizeObserverCallback) {
        report = callback;
      }
      observe() {}
      disconnect() {}
    }
    vi.stubGlobal("ResizeObserver", FakeObserver);
    render(
      <ChartFrame title="Churn" ariaLabel="Churn chart">
        {(size) => <span data-testid="chart">{`${size.width}x${size.height}`}</span>}
      </ChartFrame>,
    );
    // No chart before the first measurement.
    expect(screen.queryByTestId("chart")).toBeNull();
    act(() => report([{ contentRect: { width: 320.4, height: 220 } } as ResizeObserverEntry], {} as ResizeObserver));
    expect(screen.getByTestId("chart")).toHaveTextContent("320x220");
  });
});

describe("ChipFilter", () => {
  function Single() {
    const [value, setValue] = useState("all");
    return (
      <ChipFilter
        label="Status"
        value={value}
        onChange={setValue}
        allLabel="All"
        allCount={16}
        options={[{ value: "done", label: "Done", count: 14 }, "blocked"]}
      />
    );
  }

  it("selects one value and goes back to all on a second click", () => {
    render(<Single />);
    const group = screen.getByRole("group", { name: "Status" });
    const all = within(group).getByRole("button", { name: "All 16" });
    const done = within(group).getByRole("button", { name: "Done 14" });
    expect(all).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(done);
    expect(done).toHaveAttribute("aria-pressed", "true");
    expect(all).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(within(group).getByRole("button", { name: "blocked" }));
    expect(done).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(within(group).getByRole("button", { name: "blocked" }));
    expect(all).toHaveAttribute("aria-pressed", "true");
  });

  it("selects more than one value with `multiple`", () => {
    const onChange = vi.fn();
    const { rerender } = render(<ChipFilter label="Kind" multiple value={["decision"]} onChange={onChange} options={["decision", "gotcha"]} />);
    fireEvent.click(screen.getByRole("button", { name: "gotcha" }));
    expect(onChange).toHaveBeenLastCalledWith(["decision", "gotcha"]);
    rerender(<ChipFilter label="Kind" multiple value={["decision", "gotcha"]} onChange={onChange} options={["decision", "gotcha"]} />);
    expect(screen.getByRole("button", { name: "gotcha" })).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: "decision" }));
    expect(onChange).toHaveBeenLastCalledWith(["gotcha"]);
  });
});

describe("DetailDrawer", () => {
  const tabs = [
    { id: "summary", label: "Summary", content: <p>The summary</p> },
    { id: "evidence", label: "Evidence", content: <p>The evidence</p> },
    { id: "notes", label: "Notes", content: <p>The notes</p> },
  ];

  it("shows one tab panel and moves between tabs with the arrow keys", () => {
    const onTabChange = vi.fn();
    render(<DetailDrawer title="WP-12" ariaLabel="Work package details" tabs={tabs} onTabChange={onTabChange} />);
    expect(screen.getByRole("complementary", { name: "Work package details" })).toBeInTheDocument();
    const summary = screen.getByRole("tab", { name: "Summary" });
    expect(summary).toHaveAttribute("aria-selected", "true");
    expect(summary).toHaveAttribute("tabindex", "0");
    expect(screen.getByRole("tabpanel", { name: "Summary" })).toHaveTextContent("The summary");

    fireEvent.keyDown(summary, { key: "ArrowRight" });
    const evidence = screen.getByRole("tab", { name: "Evidence" });
    expect(evidence).toHaveAttribute("aria-selected", "true");
    expect(evidence).toHaveFocus();
    expect(summary).toHaveAttribute("tabindex", "-1");
    expect(screen.getByRole("tabpanel", { name: "Evidence" })).toHaveTextContent("The evidence");
    expect(onTabChange).toHaveBeenLastCalledWith("evidence");

    fireEvent.keyDown(evidence, { key: "ArrowLeft" });
    fireEvent.keyDown(screen.getByRole("tab", { name: "Summary" }), { key: "ArrowLeft" });
    expect(screen.getByRole("tab", { name: "Notes" })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("tab", { name: "Evidence" }));
    expect(screen.getByRole("tabpanel", { name: "Evidence" })).toBeInTheDocument();
  });

  it("closes on Escape and with the close button", () => {
    const onClose = vi.fn();
    render(
      <DetailDrawer title="WP-12" ariaLabel="Work package details" onClose={onClose}>
        <button type="button">Inside</button>
      </DetailDrawer>,
    );
    fireEvent.keyDown(screen.getByRole("button", { name: "Inside" }), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Close: Work package details" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("renders nothing when it is closed", () => {
    const { container } = render(<DetailDrawer open={false} title="WP-12" ariaLabel="Details" />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("EmptyState and Skeleton", () => {
  it("shows what is missing, how to get it, and the action", () => {
    render(<EmptyState title="No dream runs yet" hint="Ask the lead to run a dream cycle." action={<button type="button">Copy the prompt</button>} />);
    expect(screen.getByText("No dream runs yet")).toBeInTheDocument();
    expect(screen.getByText("Ask the lead to run a dream cycle.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy the prompt" })).toBeInTheDocument();
  });

  it("draws the lines of a text placeholder and is a status only with a label", () => {
    const { container, rerender } = render(<Skeleton lines={3} />);
    expect(container.querySelectorAll(".lt-skel--text")).toHaveLength(3);
    expect(screen.queryByRole("status")).toBeNull();
    rerender(<Skeleton variant="block" label="Loading the roadmap" />);
    expect(screen.getByRole("status")).toHaveTextContent("Loading the roadmap");
    expect(container.querySelectorAll(".lt-skel--block")).toHaveLength(1);
  });
});

describe("Tooltip", () => {
  function Target() {
    const tooltip = useTooltip(<TooltipRows title="Churn" rows={[["Commits", "12"]]} note="Last 90 days" />);
    return (
      <button type="button" {...tooltip}>
        Target
      </button>
    );
  }

  it("opens on keyboard focus, describes the target, and closes on Escape", () => {
    render(
      <>
        <Target />
        <TooltipLayer />
      </>,
    );
    const tooltip = screen.getByRole("tooltip", { hidden: true });
    const target = screen.getByRole("button", { name: "Target" });
    expect(tooltip).toHaveAttribute("id", TOOLTIP_ID);
    expect(tooltip).toHaveAttribute("data-open", "false");
    expect(target).not.toHaveAttribute("aria-describedby");

    act(() => target.focus());
    expect(tooltip).toHaveAttribute("data-open", "true");
    expect(tooltip).toHaveTextContent("Churn");
    expect(tooltip).toHaveTextContent("Commits12");
    expect(tooltip).toHaveTextContent("Last 90 days");
    expect(target).toHaveAttribute("aria-describedby", TOOLTIP_ID);

    fireEvent.keyDown(target, { key: "Escape" });
    expect(tooltip).toHaveAttribute("data-open", "false");
    expect(tooltip).toBeEmptyDOMElement();
    expect(target).not.toHaveAttribute("aria-describedby");
  });

  it("closes when the focus leaves the target", () => {
    render(
      <>
        <Target />
        <TooltipLayer />
      </>,
    );
    const target = screen.getByRole("button", { name: "Target" });
    act(() => target.focus());
    expect(screen.getByRole("tooltip")).toHaveAttribute("data-open", "true");
    act(() => target.blur());
    expect(screen.getByRole("tooltip", { hidden: true })).toHaveAttribute("data-open", "false");
  });

  it("follows the pointer on a part of a segment bar", () => {
    const { container } = render(
      <>
        <SegmentBar segments={WORK} ariaLabel="Work" />
        <TooltipLayer />
      </>,
    );
    const part = container.querySelector(".lt-segbar-part")!;
    fireEvent.pointerMove(part, { clientX: 40, clientY: 30 });
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip).toHaveTextContent("Done");
    expect(tooltip).toHaveTextContent("Share88%");
    fireEvent.pointerLeave(part);
    expect(tooltip).toHaveAttribute("data-open", "false");
  });

  it("opens from chart code and stays inside the window", () => {
    render(<TooltipLayer />);
    act(() => showTooltip("A mark", window.innerWidth + 500, window.innerHeight + 500));
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip).toHaveTextContent("A mark");
    expect(Number.parseFloat(tooltip.style.left)).toBeLessThanOrEqual(window.innerWidth);
    expect(Number.parseFloat(tooltip.style.top)).toBeLessThanOrEqual(window.innerHeight);
  });
});
