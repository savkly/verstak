import type { ReactNode } from "react";
import { useApp } from "../shared/AppContext";
import { plural } from "../shared/dates";
import { Icon, type IconName } from "../shared/icons";
import type { Route } from "../shared/route";
import { SyncFooter } from "../sync/SyncFooter";
import "./sidebar.css";

interface NavItemProps {
  icon: IconName;
  label: string;
  active: boolean;
  onClick: () => void;
  badge?: ReactNode;
}

function NavItem({ icon, label, active, onClick, badge }: NavItemProps) {
  return (
    <button
      type="button"
      className={`nav-item${active ? " nav-item-active" : ""}`}
      aria-current={active ? "page" : undefined}
      onClick={onClick}
    >
      <Icon name={icon} />
      <span className="nav-label">{label}</span>
      {badge}
    </button>
  );
}

function isBoardRoute(route: Route, boardId: number): boolean {
  return (route.name === "board" || route.name === "templates") && route.boardId === boardId;
}

export function Sidebar({ onNewBoard }: { onNewBoard: () => void }) {
  const { route, boards, todayCount, navigate, openPalette } = useApp();

  return (
    <nav className="sidebar" aria-label="Разделы">
      <button type="button" className="sidebar-search" onClick={openPalette}>
        <Icon name="search" size={14} />
        <span>Поиск</span>
        <kbd className="kbd">⌘K</kbd>
      </button>

      <div className="sidebar-group">
        <NavItem
          icon="today"
          label="Сегодня"
          active={route.name === "today"}
          onClick={() => navigate({ name: "today" })}
          badge={
            todayCount ? (
              <span className="nav-count nav-count-alert">
                {todayCount}
                <span className="visually-hidden"> к выполнению</span>
              </span>
            ) : null
          }
        />
        <NavItem
          icon="calendar"
          label="Календарь"
          active={route.name === "calendar"}
          onClick={() => navigate({ name: "calendar" })}
        />
      </div>

      <div className="sidebar-heading">Доски</div>
      <div className="sidebar-group sidebar-boards">
        {boards?.map((board) => {
          return (
            <NavItem
              key={board.id}
              icon="board"
              label={board.name}
              active={isBoardRoute(route, board.id)}
              onClick={() => navigate({ name: "board", boardId: board.id })}
              badge={
                <span className="nav-count">
                  {board.open_tasks}
                  <span className="visually-hidden">
                    {plural(
                      board.open_tasks,
                      " открытая задача",
                      " открытые задачи",
                      " открытых задач",
                    )}
                  </span>
                </span>
              }
            />
          );
        })}
        {boards?.length === 0 && <p className="sidebar-empty">Досок пока нет.</p>}
        <button type="button" className="nav-item nav-item-new" onClick={onNewBoard}>
          <Icon name="plus" />
          <span className="nav-label">Новая доска</span>
        </button>
      </div>

      <SyncFooter />
    </nav>
  );
}
