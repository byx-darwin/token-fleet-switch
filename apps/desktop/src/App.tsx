import { lazy, Suspense } from "react";
import { Routes, Route, NavLink, Navigate } from "react-router-dom";
import { LayoutDashboard, Route as RouteIcon, DollarSign, Bot, MessageSquareText, Activity, Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import { ErrorBoundary } from "./ErrorBoundary";

const Dashboard = lazy(() => import("./pages/Dashboard"));
const ChannelPage = lazy(() => import("./pages/ChannelPage"));
const CostPage = lazy(() => import("./pages/CostPage"));
const AgentConfigPage = lazy(() => import("./pages/AgentConfigPage"));
const SessionPage = lazy(() => import("./pages/SessionPage"));
const SettingsPage = lazy(() => import("./pages/SettingsPage"));

function Loading() { return <div style={{padding:24,color:"#94a3b8"}}>Loading...</div>; }

function Sidebar() {
  const { t } = useTranslation();
  const items = [
    { to: "/dashboard", icon: LayoutDashboard, label: t("nav.dashboard") },
    { to: "/channels", icon: RouteIcon, label: t("nav.channels") },
    { to: "/cost", icon: DollarSign, label: t("nav.cost") },
    { to: "/agents", icon: Bot, label: t("nav.agents") },
    { to: "/sessions", icon: MessageSquareText, label: t("nav.sessions") },
  ];
  return (
    <aside style={{width:224,borderRight:"1px solid #1e293b",background:"#0f172a",display:"flex",flexDirection:"column"}}>
      <div style={{padding:"12px 16px",borderBottom:"1px solid #1e293b",display:"flex",alignItems:"center",gap:8}}>
        <Activity size={20} color="#38bdf8" />
        <span style={{color:"white",fontWeight:600}}>{t("app.title")}</span>
      </div>
      <nav style={{padding:8}}>
        {items.map(({ to, icon: Icon, label }) => (
          <NavLink key={to} to={to} style={({isActive}) => ({
            display:"flex",alignItems:"center",gap:12,padding:"8px 12px",borderRadius:8,marginBottom:2,
            textDecoration:"none",fontSize:14,
            background:isActive?"rgba(56,189,248,0.1)":"transparent",
            color:isActive?"#38bdf8":"#94a3b8"
          })}>
            <Icon size={16} />{label}
          </NavLink>
        ))}
      </nav>
      <div style={{marginTop:"auto",borderTop:"1px solid #1e293b",padding:"8px 16px",display:"flex",alignItems:"center",justifyContent:"space-between"}}>
        <p style={{fontSize:12,color:"#64748b"}}>{t("app.version")}</p>
        <NavLink to="/settings" style={({isActive}) => ({
          display:"flex",alignItems:"center",justifyContent:"center",
          width:32,height:32,borderRadius:8,
          background:isActive?"rgba(56,189,248,0.1)":"transparent",
          color:isActive?"#38bdf8":"#64748b"
        })} title={t("nav.settings")}>
          <Settings size={16} />
        </NavLink>
      </div>
    </aside>
  );
}

function Header() {
  const { t, i18n } = useTranslation();
  const toggleLang = () => {
    const next = i18n.language === "en" ? "zh" : "en";
    i18n.changeLanguage(next);
  };
  return (
    <header style={{height:56,borderBottom:"1px solid #1e293b",display:"flex",alignItems:"center",padding:"0 24px",background:"rgba(15,23,42,0.5)"}}>
      <span style={{color:"#cbd5e1",fontSize:14}}>{t("app.subtitle")}</span>
      <div style={{marginLeft:"auto",display:"flex",alignItems:"center",gap:12}}>
        <button onClick={toggleLang} style={{
          background:"rgba(30,41,59,0.6)",border:"1px solid #334155",borderRadius:6,
          color:"#94a3b8",fontSize:12,padding:"4px 10px",cursor:"pointer"
        }}>
          {i18n.language === "en" ? "中文" : "English"}
        </button>
        <div style={{display:"flex",alignItems:"center",gap:6,background:"rgba(30,41,59,0.6)",borderRadius:999,padding:"4px 12px"}}>
          <span style={{width:8,height:8,borderRadius:"50%",background:"#10b981",display:"inline-block"}} />
          <span style={{color:"#94a3b8",fontSize:12}}>{t("app.healthy")}</span>
        </div>
      </div>
    </header>
  );
}

export default function App() {
  return (
    <div style={{display:"flex",height:"100vh",overflow:"hidden"}}>
      <Sidebar />
      <div style={{flex:1,display:"flex",flexDirection:"column"}}>
        <Header />
        <main style={{flex:1,overflow:"auto"}}>
          <ErrorBoundary>
            <Suspense fallback={<Loading />}>
              <Routes>
                <Route path="/" element={<Navigate to="/dashboard" replace />} />
                <Route path="/dashboard" element={<Dashboard />} />
                <Route path="/channels" element={<ChannelPage />} />
                <Route path="/cost" element={<CostPage />} />
                <Route path="/agents" element={<AgentConfigPage />} />
                <Route path="/sessions" element={<SessionPage />} />
                <Route path="/settings" element={<SettingsPage />} />
              </Routes>
            </Suspense>
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
}
