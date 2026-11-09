export interface ChipOption {
  value: string;
  label?: string;
  /** The number of items that this value gives. */
  count?: number;
  /** A CSS colour for a small mark before the label. */
  color?: string;
}

interface ChipFilterBase {
  /** The name of the group, for example `Status`. */
  label: string;
  options: Array<ChipOption | string>;
  /** Keep the label for assistive technology only. */
  hideLabel?: boolean;
  className?: string;
}

export interface ChipFilterSingleProps extends ChipFilterBase {
  multiple?: false;
  value: string;
  onChange: (value: string) => void;
  /** Adds a first chip with the value `all`, as the `allLabel` of `FilterSelect` does. */
  allLabel?: string;
  /** The count of the `all` chip. */
  allCount?: number;
}

export interface ChipFilterMultiProps extends ChipFilterBase {
  multiple: true;
  /** The selected values. An empty list means no filter. */
  value: string[];
  onChange: (value: string[]) => void;
}

export type ChipFilterProps = ChipFilterSingleProps | ChipFilterMultiProps;

/** The value of the chip that removes a single filter. */
export const CHIP_ALL = "all";

/**
 * A group of chips that filters a list. `multiple` lets the operator select
 * more than one value. Each chip can show a count.
 */
export function ChipFilter(props: ChipFilterProps) {
  const { label, hideLabel = false, className } = props;
  const options: ChipOption[] = props.options.map((option) => (typeof option === "string" ? { value: option } : option));
  if (!props.multiple && props.allLabel) {
    options.unshift({ value: CHIP_ALL, label: props.allLabel, count: props.allCount });
  }

  const selected = (value: string) => (props.multiple ? props.value.includes(value) : props.value === value);
  const toggle = (value: string) => {
    if (props.multiple) {
      props.onChange(props.value.includes(value) ? props.value.filter((item) => item !== value) : [...props.value, value]);
    } else if (props.value === value) {
      // A second click removes the filter when there is an `all` chip.
      if (props.allLabel && value !== CHIP_ALL) props.onChange(CHIP_ALL);
    } else {
      props.onChange(value);
    }
  };

  return (
    <div className={["lt-chipf", className].filter(Boolean).join(" ")} role="group" aria-label={label}>
      {!hideLabel && (
        <span className="lt-chipf-label" aria-hidden="true">
          {label}
        </span>
      )}
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          className="lt-chipf-chip"
          aria-pressed={selected(option.value)}
          onClick={() => toggle(option.value)}
        >
          {option.color && <i style={{ background: option.color }} aria-hidden="true" />}
          {option.label ?? option.value}
          {option.count !== undefined && (
            <>
              {" "}
              <span className="lt-chipf-count">{option.count}</span>
            </>
          )}
        </button>
      ))}
    </div>
  );
}
