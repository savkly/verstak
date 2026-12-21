import type { KeyboardCoordinateGetter } from "@dnd-kit/core";
import { sortableKeyboardCoordinates } from "@dnd-kit/sortable";

/**
 * Стрелки влево и вправо переносят карточку в соседнюю колонку, вверх и вниз — между карточками.
 * Стандартный `sortableKeyboardCoordinates` выбирает ближайшую карточку по углам и из-за этого
 * иногда остаётся в той же колонке.
 */
export const boardKeyboardCoordinates: KeyboardCoordinateGetter = (event, args) => {
  if (event.code !== "ArrowLeft" && event.code !== "ArrowRight") {
    return sortableKeyboardCoordinates(event, args);
  }
  event.preventDefault();
  const { active, collisionRect, droppableRects, droppableContainers } = args.context;
  if (!active || !collisionRect) return undefined;

  const lanes = droppableContainers
    .getEnabled()
    .filter((container) => String(container.id).startsWith("column:"))
    .flatMap((container) => {
      const rect = droppableRects.get(container.id);
      return rect ? [rect] : [];
    })
    .sort((a, b) => a.left - b.left);

  const center = collisionRect.left + collisionRect.width / 2;
  const currentIndex = lanes.findIndex((lane) => center >= lane.left && center <= lane.right);
  const target = lanes[currentIndex + (event.code === "ArrowRight" ? 1 : -1)];
  if (currentIndex < 0 || !target) return undefined;

  return {
    x: target.left,
    y: Math.min(
      Math.max(collisionRect.top, target.top),
      Math.max(target.top, target.bottom - collisionRect.height),
    ),
  };
};
