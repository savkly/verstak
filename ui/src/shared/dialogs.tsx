import {
  createContext,
  type FormEvent,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Dialog } from "./Dialog";

export interface ConfirmOptions {
  title: string;
  message?: string;
  confirmLabel: string;
  /** Необратимое действие: кнопка красная, фокус на «Отмена». */
  danger?: boolean;
}

export interface PromptOptions {
  title: string;
  label: string;
  initial?: string;
  confirmLabel: string;
}

export interface Dialogs {
  confirm: (options: ConfirmOptions) => Promise<boolean>;
  prompt: (options: PromptOptions) => Promise<string | null>;
}

type Pending =
  | { kind: "confirm"; options: ConfirmOptions; resolve: (ok: boolean) => void }
  | { kind: "prompt"; options: PromptOptions; resolve: (value: string | null) => void };

const DialogContext = createContext<Dialogs | null>(null);

export function useDialogs(): Dialogs {
  const dialogs = useContext(DialogContext);
  if (!dialogs) throw new Error("DialogProvider не подключён");
  return dialogs;
}

export function DialogProvider({ children }: { children: ReactNode }) {
  const [pending, setPending] = useState<Pending | null>(null);

  const confirm = useCallback(
    (options: ConfirmOptions) =>
      new Promise<boolean>((resolve) => setPending({ kind: "confirm", options, resolve })),
    [],
  );
  const prompt = useCallback(
    (options: PromptOptions) =>
      new Promise<string | null>((resolve) => setPending({ kind: "prompt", options, resolve })),
    [],
  );
  const value = useMemo(() => ({ confirm, prompt }), [confirm, prompt]);

  return (
    <DialogContext.Provider value={value}>
      {children}
      {pending?.kind === "confirm" && (
        <ConfirmDialog
          options={pending.options}
          onResult={(ok) => {
            pending.resolve(ok);
            setPending(null);
          }}
        />
      )}
      {pending?.kind === "prompt" && (
        <PromptDialog
          options={pending.options}
          onResult={(text) => {
            pending.resolve(text);
            setPending(null);
          }}
        />
      )}
    </DialogContext.Provider>
  );
}

function ConfirmDialog({
  options,
  onResult,
}: {
  options: ConfirmOptions;
  onResult: (ok: boolean) => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  const ok = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    (options.danger ? cancel : ok).current?.focus();
  }, [options.danger]);

  return (
    <Dialog title={options.title} onClose={() => onResult(false)}>
      {options.message && <p className="dialog-text">{options.message}</p>}
      <div className="dialog-actions">
        <button ref={cancel} type="button" className="btn" onClick={() => onResult(false)}>
          Отмена
        </button>
        <button
          ref={ok}
          type="button"
          className={options.danger ? "btn btn-danger" : "btn btn-primary"}
          onClick={() => onResult(true)}
        >
          {options.confirmLabel}
        </button>
      </div>
    </Dialog>
  );
}

function PromptDialog({
  options,
  onResult,
}: {
  options: PromptOptions;
  onResult: (text: string | null) => void;
}) {
  const [text, setText] = useState(options.initial ?? "");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const trimmed = text.trim();
    if (trimmed) onResult(trimmed);
  };

  return (
    <Dialog title={options.title} onClose={() => onResult(null)}>
      <form onSubmit={submit}>
        <label className="field">
          <span className="field-label">{options.label}</span>
          <input
            ref={input}
            className="input"
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
        </label>
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => onResult(null)}>
            Отмена
          </button>
          <button type="submit" className="btn btn-primary" disabled={!text.trim()}>
            {options.confirmLabel}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
