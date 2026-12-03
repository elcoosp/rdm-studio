import { useId, useMemo, useRef, useState } from "react"
import { motion } from "motion/react"
import { Slider as SliderPrimitive } from "@base-ui/react/slider"

import { cn } from "../lib/cn"

export type SliderDetentsProps = {
  value: number
  onValueChange: (value: number) => void
  detents?: number[]
  magnetRadius?: number
  min?: number
  max?: number
  step?: number
  label?: string
  className?: string
  formatValue?: (value: number) => string
}

export function SliderDetents({
  value,
  onValueChange,
  detents = [0, 0.25, 0.5, 0.75, 1],
  magnetRadius = 0.018,
  min = 0,
  max = 1,
  step = 0.01,
  label,
  className,
  formatValue,
}: SliderDetentsProps): React.ReactElement {
  const id = useId()
  const trackRef = useRef<HTMLSpanElement>(null)
  const [activeDetent, setActiveDetent] = useState<number | null>(null)
  const lastHaptic = useRef(0)

  const snaps = useMemo(
    () => detents.filter((d) => d >= min && d <= max),
    [detents, min, max],
  )

  const magnetize = (raw: number): number => {
    let best: number | null = null
    for (const detent of snaps) {
      if (Math.abs(raw - detent) <= magnetRadius) {
        best = detent
        break
      }
    }
    setActiveDetent(best)
    if (best !== null) {
      const now = performance.now()
      if (now - lastHaptic.current > 60) {
        lastHaptic.current = now
        navigator.vibrate?.(8)
      }
      return best
    }
    return raw
  }

  const emit = (raw: number) => {
    onValueChange(magnetize(raw))
  }

  const nearestDetent = (v: number): number => {
    let best = v
    let bestDist = Number.POSITIVE_INFINITY
    for (const detent of snaps) {
      const dist = Math.abs(detent - v)
      if (dist < bestDist) {
        bestDist = dist
        best = detent
      }
    }
    return best
  }

  const percent = ((value - min) / (max - min)) * 100

  return (
    <div className={cn("flex w-full items-center gap-2.5", className)}>
      <SliderPrimitive.Root
        aria-label={label}
        value={value}
        min={min}
        max={max}
        step={step}
        onValueChange={(next) => {
          if (typeof next === "number") emit(next)
        }}
        className="group flex min-w-0 flex-1 items-center"
      >
        <SliderPrimitive.Control
          className="flex h-6 w-full cursor-pointer touch-none items-center"
          aria-labelledby={id}
        >
          <span
            ref={trackRef}
            className="relative h-[3px] w-full rounded-full bg-border-subtle/80 transition-colors group-hover:bg-border-subtle"
          >
            <SliderPrimitive.Indicator className="h-full rounded-full bg-accent" />
            {snaps.map((detent) => {
              const left = ((detent - min) / (max - min)) * 100
              const isSnapped =
                activeDetent === detent || Math.abs(value - detent) < 1e-6
              const isPassed = detent <= value + 1e-6
              return (
                <motion.span
                  key={detent}
                  aria-hidden
                  onClick={(e) => {
                    e.stopPropagation()
                    setActiveDetent(detent)
                    onValueChange(detent)
                  }}
                  className={cn(
                    "absolute top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full transition-colors",
                    isSnapped
                      ? "bg-accent"
                      : isPassed
                        ? "bg-accent/65"
                        : "bg-ink-muted/45 hover:bg-accent/70",
                  )}
                  style={{ left: left + "%" }}
                  animate={{
                    height: isSnapped ? 11 : 7,
                    width: isSnapped ? 2.5 : 1.5,
                  }}
                  transition={{
                    type: "spring",
                    stiffness: 540,
                    damping: 34,
                    mass: 0.4,
                  }}
                />
              )
            })}
            <SliderPrimitive.Thumb
              aria-label={label}
              aria-labelledby={id}
              getAriaLabel={() => label ?? ""}
              className="flex size-4 cursor-grab items-center justify-center rounded-full border-2 border-accent bg-panel shadow-[0_1px_3px_rgba(15,23,42,0.22),0_0_0_1px_rgba(29,78,216,0.12)] transition-[transform,box-shadow] hover:ring-4 hover:ring-accent/15 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-accent/25 active:scale-110 active:cursor-grabbing"
              onKeyDown={(event) => {
                const detent = nearestDetent(value)
                const index = snaps.indexOf(detent)
                if (
                  event.key === "ArrowRight" &&
                  index >= 0 &&
                  index < snaps.length - 1
                ) {
                  event.preventDefault()
                  onValueChange(snaps[index + 1] ?? value)
                }
                if (event.key === "ArrowLeft" && index > 0) {
                  event.preventDefault()
                  onValueChange(snaps[index - 1] ?? value)
                }
              }}
            >
              <span aria-hidden className="size-1.5 rounded-full bg-accent" />
            </SliderPrimitive.Thumb>
          </span>
        </SliderPrimitive.Control>
      </SliderPrimitive.Root>
      <span
        id={id}
        className="font-data w-14 shrink-0 rounded border border-hairline bg-panel px-1.5 py-0.5 text-right text-[11px] font-medium text-ink-primary [font-variant-numeric:tabular-nums]"
      >
        {formatValue !== undefined
          ? formatValue(value)
          : percent.toFixed(0) + " %"}
      </span>
    </div>
  )
}
