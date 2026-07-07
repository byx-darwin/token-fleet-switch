import { lazy, Suspense, useState, useEffect } from "react";
import { Routes, Route, Navigate } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Toaster } from "sonner";
import { ErrorBoundary } from "./ErrorBoundary";
import { Sidebar } from "./components/Sidebar";
import { Header } from "./components/Header";
import { ToastProvider } from "./components/Toast";
import UpdateBanner from "./components/UpdateBanner";
import UpdateDialog from "./components/UpdateDialog";
import { checkAppUpdate, getSetting, setSetting, skipUpdateVersion, installAppUpdate } from "./invoke";

const Dashboard = lazy(() => import("./pages/Dashboard"));
const ChannelPage = lazy(() => import("./pages/ChannelPage"));
const CostPage = lazy(() => import("./pages/CostPage"));
const AgentConfigPage = lazy(() => import("./pages/AgentConfigPage"));
const SessionPage = lazy(() => import("./pages/SessionPage"));
const SettingsPage = lazy(() => import("./pages/SettingsPage"));

function Loading(): React.JSX.Element {
  return <div className="p-6 text-slate-400">Loading...</div>;
}

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { staleTime: 30_000, retry: 1 },
  },
});

export default function App(): React.JSX.Element {
  const [showBanner, setShowBanner] = useState(false);
  const [showDialog, setShowDialog] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<{
    currentVersion: string;
    latestVersion: string;
    releaseNotes: string;
  } | null>(null);

  useEffect(() => {
    void (async () => {
      // Check 24h cooldown
      const lastCheck = await getSetting("update.last_check_time");
      if (lastCheck) {
        const last = new Date(lastCheck);
        const now = new Date();
        if (now.getTime() - last.getTime() < 24 * 60 * 60 * 1000) {
          return; // Within 24h, skip
        }
      }

      // Check for skipped version
      const skipped = await getSetting("update.skipped_version");

      try {
        const result = await checkAppUpdate();
        // Record check time
        await setSetting("update.last_check_time", new Date().toISOString());

        if (result.available && result.latestVersion !== skipped) {
          setUpdateInfo({
            currentVersion: result.currentVersion,
            latestVersion: result.latestVersion,
            releaseNotes: result.releaseNotes ?? "",
          });
          setShowBanner(true);
        }
      } catch {
        // Silently handle check failure
      }
    })();
  }, []);

  return (
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
      <Toaster richColors theme="dark" />
      {showBanner && updateInfo && (
        <UpdateBanner
          version={updateInfo.latestVersion}
          onViewDetails={() => { setShowBanner(false); setShowDialog(true); }}
          onDismiss={() => setShowBanner(false)}
        />
      )}
      {showDialog && updateInfo && (
        <UpdateDialog
          currentVersion={updateInfo.currentVersion}
          latestVersion={updateInfo.latestVersion}
          releaseNotes={updateInfo.releaseNotes}
          onInstall={async () => {
            await installAppUpdate();
          }}
          onSkip={async () => {
            await skipUpdateVersion(updateInfo.latestVersion);
            setShowDialog(false);
          }}
          onClose={() => setShowDialog(false)}
        />
      )}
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
    </QueryClientProvider>
  );
}
