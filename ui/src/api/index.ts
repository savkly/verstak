import { isTauri } from "@tauri-apps/api/core";
import type { Api } from "./client";
import { createMockApi } from "./mock";
import { tauriApi } from "./tauri";
import type { ApiError } from "./types";

export type { Api } from "./client";
export * from "./types";

/** В приложении — настоящие данные, в браузере — демонстрационные. */
export const api: Api = isTauri() ? tauriApi : createMockApi();

/** Приводит отклонённое значение к `ApiError`. */
export function toApiError(error: unknown): ApiError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as ApiError;
  }
  return { kind: "internal", message: error instanceof Error ? error.message : String(error) };
}
