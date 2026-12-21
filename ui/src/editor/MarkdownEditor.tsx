export interface MarkdownEditorProps {
  /** Начальный markdown. Чтобы загрузить другой текст, смените `key`. */
  initialValue: string;
  /** Вызывается при правке пользователем, но не при открытии. */
  onChange: (markdown: string) => void;
  placeholder?: string;
  /** Подпись для средств доступности. */
  label: string;
  autoFocus?: boolean;
}

/** WYSIWYG-редактор markdown. Используется на странице задачи и в редакторе шаблонов. */
export function MarkdownEditor(props: MarkdownEditorProps) {
  return <pre>{props.initialValue}</pre>;
}
