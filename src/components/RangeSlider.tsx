import { Slider } from "@/components/ui/slider";

interface RangeSliderProps {
  id: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit?: string;
  precision?: number;
  onChange: (next: number) => void;
}

export function RangeSlider({
  id,
  label,
  value,
  min,
  max,
  step,
  unit = "",
  precision = 2,
  onChange,
}: RangeSliderProps) {
  const formatted = `${value.toFixed(precision)}${unit}`;

  return (
    <div className="slider-row">
      <div className="slider-meta">
        <label htmlFor={id}>{label}</label>
        <span className="mono">{formatted}</span>
      </div>
      <Slider
        id={id}
        min={min}
        max={max}
        step={step}
        value={[value]}
        aria-label={label}
        aria-valuetext={formatted}
        onValueChange={(vals) => {
          if (typeof vals[0] === "number" && Number.isFinite(vals[0])) {
            onChange(vals[0]);
          }
        }}
      />
    </div>
  );
}
