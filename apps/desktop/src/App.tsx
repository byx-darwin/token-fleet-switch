import { lazy, Suspense } from "react";
import { Routes, Route, Navigate } from "react-router-dom";
import { ErrorBoundary } from "./ErrorBoundary";
import { Sidebar } from "./components/Sidebar";
import { Header } from "./components/Header";
import { ToastProvider } from "./components/Toast";

const Dashboard = lazy(() => import("./pages/Dashboard"));
const ChannelPage = lazy(() => import("./pages/ChannelPage"));
const CostPage = lazy(() => import("./pages/CostPage"));
const AgentConfigPage = lazy(() => import("./pages/AgentConfigPage"));
const SessionPage = lazy(() => import("./pages/SessionPage"));
const SettingsPage = lazy(() => import("./pages/SettingsPage"));

function Loading(): React.JSX.Element {
  return <div className="p-6 text-slate-400">Loading...</div>;
}

export default function App(): React.JSX.Element {
  return (
    <ToastProvider>
      <div className="flex h-screen overflow-hidden">
        <Sidebar />
        <div className="flex flex-1 flex-col">
          <Header />
          <main className="flex-1 overflow-auto">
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
    </ToastProvider>
  );
}
