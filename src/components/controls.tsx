import { type ReactNode, useEffect, useRef } from "react";
import { useLanguage } from "../LanguageContext";
import { Icon } from "./Icon";

type SwitchProps = {
  checked: boolean;
  onChange: () => void;
  label: string;
  title?: string;
  disabled?: boolean;
};

/** Przełącznik z podpisem obok; kliknięcie podpisu też działa. */
export function Switch({ checked, onChange, label, title, disabled }: SwitchProps) {
  return (
    <button type="button" className="switch" role="switch" aria-checked={checked} title={title} disabled={disabled} onClick={onChange}>
      <span className="switch__track"><span className="switch__thumb" /></span>
      <span>{label}</span>
    </button>
  );
}

type SegmentedProps<T extends string> = {
  label: string;
  value: T;
  options: { value: T; label: ReactNode; ariaLabel?: string }[];
  onChange: (value: T) => void;
  disabled?: boolean;
  className?: string;
};

/** Wybór jednej z kilku opcji. */
export function Segmented<T extends string>({ label, value, options, onChange, disabled, className }: SegmentedProps<T>) {
  return (
    <div className={`segmented${className ? ` ${className}` : ""}`} role="group" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          aria-pressed={o.value === value}
          aria-label={o.ariaLabel}
          disabled={disabled}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Komunikat z ikoną: informacja, ostrzeżenie albo błąd. */
export function Notice({ kind = "info", children, action }: { kind?: "info" | "warn" | "error"; children: ReactNode; action?: ReactNode }) {
  return (
    <div className={`notice notice--${kind}`} role={kind === "error" ? "alert" : "status"}>
      <Icon name={kind === "info" ? "info" : "warn"} />
      <div className="notice__text">{children}</div>
      {action}
    </div>
  );
}

type ModalProps = {
  title: string;
  onClose: () => void;
  /** Praca w toku: okna nie można teraz zamknąć. */
  busy?: boolean;
  wide?: boolean;
  children: ReactNode;
};

/** Okno na środku. Natywny `dialog` sam pilnuje fokusu i klawisza Escape. */
export function Modal({ title, onClose, busy = false, wide, children }: ModalProps) {
  const { t } = useLanguage();
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={wide ? "modal modal--wide" : "modal"}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onClose();
      }}
      // Drugie Escape zamyka okno mimo preventDefault: w trakcie pracy otwieramy je od nowa.
      onClose={() => {
        if (!ref.current?.isConnected || ref.current.open) return;
        if (busy) ref.current.showModal();
        else onClose();
      }}
    >
      <div className="modal__header">
        <h2 className="modal__title">{title}</h2>
        <button type="button" className="btn" onClick={onClose} disabled={busy}>{t("modelsClose")}</button>
      </div>
      {children}
    </dialog>
  );
}
