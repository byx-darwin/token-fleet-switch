import { NavLink } from "react-router-dom";
import { LayoutDashboard, Route as RouteIcon, DollarSign, Bot, MessageSquareText, Activity, Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import InviteEntry from "./InviteEntry";

export function Sidebar(): React.JSX.Element {
  const { t } = useTranslation();
  const items = [
    { to: "/dashboard", icon: LayoutDashboard, label: t("nav.dashboard") },
    { to: "/channels", icon: RouteIcon, label: t("nav.channels") },
    { to: "/agents", icon: Bot, label: t("nav.agents") },
    { to: "/cost", icon: DollarSign, label: t("nav.cost") },
    { to: "/sessions", icon: MessageSquareText, label: t("nav.sessions") },
  ];

  return (
    <aside className="flex w-56 flex-col border-r border-border bg-card">
      {/* Brand */}
      <div className="flex items-center gap-2 border-b border-border px-4 py-3">
        <Activity size={20} color="#38bdf8" />
        <span className="font-semibold text-foreground">{t("app.title")}</span>
      </div>

      {/* Navigation */}
      <nav className="p-2">
        {items.map(({ to, icon: Icon, label }) => (
          <NavLink
            key={to}
            to={to}
            className={({ isActive }) =>
              `mb-0.5 flex items-center gap-3 rounded-lg px-3 py-2 text-sm no-underline transition-colors ${
                isActive
                  ? "bg-brand-400/10 text-brand-400"
                  : "text-muted-foreground hover:bg-accent/40 hover:text-foreground"
              }`
            }
          >
            <Icon size={16} />
            {label}
          </NavLink>
        ))}
      </nav>

      {/* Footer */}
      <div className="mt-auto border-t border-border">
        <InviteEntry variant="sidebar" />
        <div className="flex items-center justify-between px-4 py-2">
        <p className="text-xs text-muted-foreground">{t("app.version")}</p>
        <NavLink
          to="/settings"
          className={({ isActive }) =>
            `flex items-center justify-center rounded-lg p-1.5 transition-colors ${
              isActive ? "bg-brand-400/10 text-brand-400" : "text-muted-foreground hover:text-foreground"
            }`
          }
          title={t("nav.settings")}
        >
          <Settings size={16} />
        </NavLink>
      </div>
      </div>
    </aside>
  );
}
