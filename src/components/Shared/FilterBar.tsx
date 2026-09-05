import "./FilterBar.css";
import { type CSSProperties, type ReactNode } from "react";

export interface FilterBarProps {
  children: ReactNode;
  ariaLabel?: string;
  style?: CSSProperties;
}

export function FilterBar({ children, ariaLabel = "Filters", style }: FilterBarProps) {
  return (
    <section
      aria-label={ariaLabel}
      className="lt-filter-bar-1" style={{ ...style }}
    >
      {children}
    </section>
  );
}

export interface FilterSelectProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: Array<{ value: string; label: string } | string>;
  ariaLabel?: string;
  allLabel?: string;
  style?: CSSProperties;
  className?: string;
}

export function FilterSelect({
  label,
  value,
  onChange,
  options,
  ariaLabel,
  allLabel,
  style,
  className = "app-select",
}: FilterSelectProps) {
  return (
    <label
      className="lt-filter-bar-2" style={{ ...style }}
    >
      {label}
      <select
        className={[className, "lt-filter-bar-3"].filter(Boolean).join(" ")}
        aria-label={ariaLabel || label}
        value={value}
        onChange={(e) => onChange(e.target.value)}

      >
        {allLabel && <option value="all">{allLabel}</option>}
        {options.map((opt) => {
          const val = typeof opt === "string" ? opt : opt.value;
          const lbl = typeof opt === "string" ? opt : opt.label;
          return (
            <option key={val} value={val}>
              {lbl}
            </option>
          );
        })}
      </select>
    </label>
  );
}

export interface FilterSearchInputProps {
  label?: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  ariaLabel?: string;
  style?: CSSProperties;
}

export function FilterSearchInput({
  label = "Search",
  value,
  onChange,
  placeholder = "Filter items…",
  ariaLabel,
  style,
}: FilterSearchInputProps) {
  return (
    <label
      className="lt-filter-bar-4" style={{ ...style }}
    >
      {label}
      <input
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        aria-label={ariaLabel || label}
        className="lt-filter-bar-5"
      />
    </label>
  );
}
