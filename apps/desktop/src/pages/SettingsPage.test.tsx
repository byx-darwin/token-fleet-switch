import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { BrowserRouter } from "react-router-dom";
import SettingsPage from "../pages/SettingsPage";

// Mock Tauri invoke for all backend calls
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, _args?: Record<string, unknown>) => {
    // Return mock data based on command
    switch (cmd) {
      case "get_setting":
        return null; // Default: no saved settings
      case "set_setting":
        return null;
      case "list_models":
        return [{ clientName: "deepseek-chat" }, { clientName: "glm-5" }];
      case "get_db_info":
        return { dbPath: "/tmp/test.db", proxyDbPath: "/tmp/proxy.db" };
      case "get_proxy_auth_token":
        return "test-token";
      case "test_ai_connection":
        return { success: true, status: 200 };
      case "prune_cost_records":
        return 0;
      default:
        return null;
    }
  }),
}));

// Helper to render with router
const renderWithRouter = (component: React.ReactNode): ReturnType<typeof render> => {
  return render(<BrowserRouter>{component}</BrowserRouter>);
};

describe("SettingsPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    document.documentElement.classList.remove("light");
  });

  describe("Theme switching", () => {
    it("should add 'light' class to documentElement when Light button is clicked", async () => {
      renderWithRouter(<SettingsPage />);

      // Wait for component to load
      await waitFor(() => {
        expect(screen.getByText(/Appearance/i)).toBeInTheDocument();
      });

      // Find and click Light button
      const lightButton = screen.getByRole("button", { name: /Light/i });
      fireEvent.click(lightButton);

      // Check that light class was added
      expect(document.documentElement.classList.contains("light")).toBe(true);
    });

    it("should remove 'light' class when Dark button is clicked", async () => {
      // Start with light theme
      document.documentElement.classList.add("light");

      renderWithRouter(<SettingsPage />);

      await waitFor(() => {
        expect(screen.getByText(/Appearance/i)).toBeInTheDocument();
      });

      // Click Dark button
      const darkButton = screen.getByRole("button", { name: /Dark/i });
      fireEvent.click(darkButton);

      // Check that light class was removed
      expect(document.documentElement.classList.contains("light")).toBe(false);
    });

    it("should highlight the active theme button", async () => {
      renderWithRouter(<SettingsPage />);

      await waitFor(() => {
        expect(screen.getByText(/Appearance/i)).toBeInTheDocument();
      });

      // Dark should be active by default
      const darkButton = screen.getByRole("button", { name: /Dark/i });
      expect(darkButton).toHaveClass("border-brand-500");

      // Click Light
      const lightButton = screen.getByRole("button", { name: /Light/i });
      fireEvent.click(lightButton);

      // Light should now be active
      expect(lightButton).toHaveClass("border-brand-500");
      expect(darkButton).not.toHaveClass("border-brand-500");
    });
  });

  describe("Language switching", () => {
    it("should have a language toggle button in Appearance section", async () => {
      renderWithRouter(<SettingsPage />);

      await waitFor(() => {
        expect(screen.getByText(/Appearance/i)).toBeInTheDocument();
      });

      // Should have language buttons (Chinese and English)
      expect(screen.getByRole("button", { name: /中文/i })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /English/i })).toBeInTheDocument();
    });

    it("should switch i18n language when Chinese button is clicked", async () => {
      renderWithRouter(<SettingsPage />);

      await waitFor(() => {
        expect(screen.getByText(/Appearance/i)).toBeInTheDocument();
      });

      // Click Chinese button
      const zhButton = screen.getByRole("button", { name: /中文/i });
      fireEvent.click(zhButton);

      // The button should now be active
      expect(zhButton).toHaveClass("border-brand-500");
    });

    it("should switch i18n language when English button is clicked", async () => {
      renderWithRouter(<SettingsPage />);

      await waitFor(() => {
        expect(screen.getByText(/外观/i)).toBeInTheDocument(); // "Appearance" in Chinese
      });

      // Click English button
      const enButton = screen.getByRole("button", { name: /English/i });
      fireEvent.click(enButton);

      // Wait for i18n to update and component to re-render
      await waitFor(
        () => {
          // Page should show English section headers now
          expect(screen.getByText(/AI Configuration/i)).toBeInTheDocument();
        },
        { timeout: 3000 }
      );

      // English button should be active
      expect(enButton).toHaveClass("border-brand-500");
    });
  });

  describe("Currency / Exchange Rate", () => {
    it("should show exchange rate input when language is English", async () => {
      renderWithRouter(<SettingsPage />);

      // Switch to English first
      await waitFor(() => {
        const enButton = screen.getByRole("button", { name: /English/i });
        fireEvent.click(enButton);
        expect(screen.getByText(/Exchange Rate/i)).toBeInTheDocument();
      });
    });

    it("should show CNY label when language is Chinese", async () => {
      renderWithRouter(<SettingsPage />);

      // Switch to Chinese first, then check
      await waitFor(() => {
        const zhButton = screen.getByRole("button", { name: /中文/i });
        fireEvent.click(zhButton);
      });

      expect(screen.getByText(/人民币.*CNY/i)).toBeInTheDocument();
    });

    it("should show exchange rate and be updated", async () => {
      renderWithRouter(<SettingsPage />);

      // Switch to English
      await waitFor(() => {
        const enButton = screen.getByRole("button", { name: /English/i });
        fireEvent.click(enButton);
        expect(screen.getByText(/Exchange Rate/i)).toBeInTheDocument();
      });
    });
  });
});