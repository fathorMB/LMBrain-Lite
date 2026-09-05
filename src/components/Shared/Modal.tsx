import "./Modal.css";
import { type CSSProperties, type ReactNode } from "react";
import { useDialog, type UseDialogOptions } from "../../hooks/useDialog";
import { ModalCloseButton } from "../Layout/ModalCloseButton";

export interface ModalProps extends UseDialogOptions {
  children: ReactNode;
  title?: ReactNode;
  subtitle?: ReactNode;
  ariaLabel?: string;
  ariaLabelledBy?: string;
  maxWidth?: number | string;
  showCloseButton?: boolean;
  closeButtonLabel?: string;
  headerActions?: ReactNode;
  className?: string;
  style?: CSSProperties;
  backdropStyle?: CSSProperties;
}

export function Modal({
  isOpen = true,
  onClose,
  initialFocusRef,
  closeOnEscape = true,
  title,
  subtitle,
  ariaLabel,
  ariaLabelledBy,
  maxWidth = "min(680px, 95vw)",
  showCloseButton = true,
  closeButtonLabel = "Close modal",
  headerActions,
  className,
  style,
  backdropStyle,
  children,
}: ModalProps) {
  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({
    isOpen,
    onClose,
    initialFocusRef,
    closeOnEscape,
  });

  if (!isOpen) return null;

  const titleId = title ? "modal-dialog-title" : undefined;
  const effectiveLabelledBy = ariaLabelledBy || (ariaLabel ? undefined : titleId);

  return (
    <div
      role="presentation"
      onKeyDown={handleKeyDown}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && onClose) {
          onClose();
        }
      }}
      className="lt-modal-1" style={{ ...backdropStyle }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={ariaLabel}
        aria-labelledby={effectiveLabelledBy}
        tabIndex={-1}
        className={[className, "lt-modal-2"].filter(Boolean).join(" ")}
        style={{ width: typeof maxWidth === "number" ? `${maxWidth}px` : maxWidth, ...style }}
      >
        {(title || showCloseButton || headerActions) && (
          <div
            className="lt-modal-3"
          >
            <div className="lt-modal-4">
              {title && (
                typeof title === "string" ? (
                  <h2
                    id={titleId}
                    className="lt-modal-5"
                  >
                    {title}
                  </h2>
                ) : (
                  <div id={titleId}>{title}</div>
                )
              )}
              {subtitle && (
                <div
                  className="lt-modal-6"
                >
                  {subtitle}
                </div>
              )}
            </div>

            <div className="lt-modal-7">
              {headerActions}
              {showCloseButton && onClose && (
                <ModalCloseButton label={closeButtonLabel} onClick={onClose} />
              )}
            </div>
          </div>
        )}

        <div
          className={["lt-modal-9", ((title || showCloseButton || headerActions) ? "lt-modal-8" : "")].filter(Boolean).join(" ")}
        >
          {children}
        </div>
      </div>
    </div>
  );
}
