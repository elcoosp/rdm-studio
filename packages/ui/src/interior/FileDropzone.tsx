import {
  useId,
  useRef,
  useState,
  type ChangeEvent,
  type DragEvent,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
} from "react";

import { cn } from "../lib/cn";

/**
 * Accessible file dropzone (DESIGN.md §7): a `role="button"` drag-and-drop
 * surface backed by a hidden `<input type="file">`, with keyboard `Enter` /
 * `Space` activation, drag-over highlight, an extension badge, and a compact
 * button variant. Replaces the duplicated drop areas in `CadImportDialog`,
 * `NoteExportPanel`, `FeedbackModal`, `ProjectGalleryModal`,
 * `DynamicsLensModal`, and `ShareSnapshotModal`.
 */
export interface FileDropzoneProps {
  /** `accept` forwarded to the hidden `<input type="file">`. */
  accept?: string;
  /** Allow multiple files (default `false`). */
  multiple?: boolean;
  /** Fired with the first selected / dropped file. */
  onFile: (file: File) => void;
  /** Primary label, e.g. `Glissez un fichier .dxf`. */
  label: ReactNode;
  /** Optional secondary hint rendered under the label (full variant only). */
  hint?: ReactNode;
  /** Extension badge rendered top-right (e.g. `.dxf`, `.csv`). */
  extension?: string;
  /** `"full"` drop area (default) or `"compact"` button variant. */
  variant?: "full" | "compact";
  testId?: string;
  className?: string;
  disabled?: boolean;
}

export function FileDropzone({
  accept,
  multiple = false,
  onFile,
  label,
  hint,
  extension,
  variant = "full",
  testId,
  className,
  disabled = false,
}: FileDropzoneProps): ReactElement {
  const inputRef = useRef<HTMLInputElement>(null);
  const [dragOver, setDragOver] = useState(false);
  const labelId = useId();

  const open = () => {
    if (!disabled) inputRef.current?.click();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    if (event.key === "Enter" || event.key === " " || event.key === "Spacebar") {
      event.preventDefault();
      open();
    }
  };

  const handleDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragOver(false);
    if (disabled) return;
    const file = event.dataTransfer.files?.[0];
    if (file) onFile(file);
  };

  const handleChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (file) onFile(file);
    event.target.value = "";
  };

  return (
    // Wrapper keeps the hidden `<input type="file">` OUTSIDE the role="button"
    // surface: an interactive control nested inside a role="button" element
    // trips axe-core `nested-interactive` (button-in-button semantics).
    <div className={cn("relative", className)}>
      <div
        role="button"
        tabIndex={disabled ? -1 : 0}
        aria-disabled={disabled || undefined}
        aria-labelledby={labelId}
        data-testid={testId}
        onClick={open}
        onKeyDown={handleKeyDown}
        onDragOver={(event) => {
          event.preventDefault();
          if (!disabled) setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onDrop={handleDrop}
        className={cn(
          "relative cursor-pointer rounded-sm border border-dashed border-hairline bg-panel transition-colors",
          "hover:border-border-subtle hover:bg-panel-subtle",
          "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent-ring focus-visible:ring-offset-2",
          dragOver && "border-accent bg-accent-tint/50",
          disabled && "pointer-events-none opacity-40",
          variant === "full"
            ? "flex flex-col items-center justify-center gap-1 px-3 py-6 text-center"
            : "inline-flex items-center gap-2 px-3 py-1.5",
        )}
      >
        <span
          id={labelId}
          className={
            variant === "full"
              ? "text-[12px] font-medium text-ink-secondary"
              : "text-[12px] font-semibold text-ink-primary"
          }
        >
          {label}
        </span>
        {hint !== undefined && variant === "full" ? (
          <span className="text-[11px] text-ink-muted">{hint}</span>
        ) : null}
        {extension !== undefined && extension !== "" ? (
          <span className="font-data absolute right-2 top-2 rounded-xs border border-hairline bg-panel-subtle px-1 py-0.5 text-[10px] text-ink-muted">
            {extension}
          </span>
        ) : null}
      </div>
      <input
        ref={inputRef}
        type="file"
        accept={accept}
        aria-label={typeof label === "string" ? label : undefined}
        multiple={multiple}
        onChange={handleChange}
        disabled={disabled}
        tabIndex={-1}
        className="hidden"
      />
    </div>
  );
}
