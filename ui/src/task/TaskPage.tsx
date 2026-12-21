import type { BoardId, TaskId } from "../api";

export interface TaskPageProps {
  taskId: TaskId;
  /** Вернуться на доску; несохранённое уже отправлено. */
  onBack: (boardId: BoardId | null) => void;
}

/** Страница задачи: заголовок и редактор на всю область. */
export function TaskPage(props: TaskPageProps) {
  return <p>Задача {props.taskId}</p>;
}
