type SwitchProps = {
  checked: boolean;
  label: string;
  onChange: (value: boolean) => void;
};

export function IosSwitch({ checked, label, onChange }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`ios-switch ${checked ? "is-on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="ios-switch-knob" />
    </button>
  );
}

type SegmentProps<T extends string> = {
  value: T;
  options: { id: T; label: string }[];
  ariaLabel: string;
  onChange: (value: T) => void;
};

export function Segmented<T extends string>({
  value,
  options,
  ariaLabel,
  onChange,
}: SegmentProps<T>) {
  return (
    <div className="ios-segment" role="tablist" aria-label={ariaLabel}>
      {options.map((option) => (
        <button
          key={option.id}
          type="button"
          role="tab"
          aria-selected={option.id === value}
          className={option.id === value ? "is-active" : ""}
          onClick={() => onChange(option.id)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

type SliderProps = {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  accent: string;
  track?: string;
  onChange: (value: number) => void;
};

export function IosSlider({
  label,
  value,
  min,
  max,
  step,
  display,
  accent,
  track,
  onChange,
}: SliderProps) {
  const span = max - min || 1;
  const pct = `${Math.min(100, Math.max(0, ((value - min) / span) * 100))}%`;
  return (
    <label className="ios-slider">
      <span className="flex items-center justify-between gap-3">
        <span className="text-[15px] font-medium tracking-[-0.01em]">{label}</span>
        <span className="ios-badge">{display}</span>
      </span>
      <input
        className={`ios-range ${track ? "has-track" : ""}`}
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-valuetext={display}
        style={{
          ["--accent" as string]: accent,
          ["--pct" as string]: pct,
          ["--track-fill" as string]: track ?? "",
        }}
        onChange={(event) => onChange(Number(event.target.value))}
      />
    </label>
  );
}
