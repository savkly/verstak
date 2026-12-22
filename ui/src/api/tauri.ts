import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Api } from "./client";

const closeGuards = new Set<() => Promise<boolean>>();
let closeGuardInstalled = false;

/**
 * Подписка на закрытие одна на всё окно: каждый подписчик Tauri закрывает окно сам, если не
 * возразил, и при нескольких подписках согласие одного перебило бы отказ другого.
 */
function installCloseGuard() {
  if (closeGuardInstalled) return;
  closeGuardInstalled = true;
  getCurrentWindow()
    .onCloseRequested(async (event) => {
      for (const guard of closeGuards) {
        // Ошибка обработчика не должна закрыть окно вместе с несохранённым текстом.
        if (!(await guard().catch(() => false))) {
          event.preventDefault();
          return;
        }
      }
    })
    .catch((error: unknown) => {
      closeGuardInstalled = false;
      console.error(error);
    });
}

export const tauriApi: Api = {
  boards: () => invoke("boards"),
  createBoard: (name, columns) => invoke("create_board", { name, columns }),
  renameBoard: (id, name) => invoke("rename_board", { id, name }),
  deleteBoard: (id) => invoke("delete_board", { id }),
  boardView: (id) => invoke("board_view", { id }),

  createColumn: (boardId, column) => invoke("create_column", { boardId, column }),
  updateColumn: (id, patch) => invoke("update_column", { id, patch }),
  moveColumn: (id, index) => invoke("move_column", { id, index }),
  deleteColumn: (id) => invoke("delete_column", { id }),

  createTask: (columnId, title, template) => invoke("create_task", { columnId, title, template }),
  task: (id) => invoke("task", { id }),
  updateTask: (id, patch, baseRevision) => invoke("update_task", { id, patch, baseRevision }),
  moveTask: (id, columnId, index) => invoke("move_task", { id, columnId, index }),
  deleteTask: (id) => invoke("delete_task", { id }),
  search: (query) => invoke("search", { query }),

  setItemDone: (id, done) => invoke("set_item_done", { id, done }),
  agenda: (days) => invoke("agenda", { days }),
  parseDue: (text) => invoke("parse_due", { text }),

  templates: (boardId) => invoke("templates", { boardId }),
  createTemplate: (template) => invoke("create_template", { template }),
  updateTemplate: (id, patch) => invoke("update_template", { id, patch }),
  deleteTemplate: (id) => invoke("delete_template", { id }),

  events: (days) => invoke("events", { days }),
  createTaskFromEvent: (columnId, event, template) =>
    invoke("create_task_from_event", { columnId, event, template }),

  syncStatus: () => invoke("sync_status"),
  setSyncEnabled: (enabled) => invoke("set_sync_enabled", { enabled }),
  syncNow: () => invoke("sync_now"),

  openExternal: (url) => invoke("open_external", { url }),

  onStoreChanged: (handler) => {
    const subscription = listen("store-changed", handler);
    return () => {
      subscription.then((unlisten) => unlisten()).catch(console.error);
    };
  },

  onCloseRequested: (handler) => {
    closeGuards.add(handler);
    installCloseGuard();
    return () => {
      closeGuards.delete(handler);
    };
  },
};
