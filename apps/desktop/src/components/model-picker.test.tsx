import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import ModelPicker from "./model-picker";

const providers = [
  { id: "p1", name: "Anthropic" },
  { id: "p2", name: "OpenAI" },
];

const models = [
  { id: "m1", providerId: "p1", clientName: "claude-sonnet" },
  { id: "m2", providerId: "p1", clientName: "claude-opus" },
  { id: "m3", providerId: "p2", clientName: "gpt-4o" },
  { id: "m4", providerId: "p2", clientName: "gpt-4o-mini" },
];

describe("ModelPicker", () => {
  it("renders trigger button with placeholder when no value", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
        placeholder="选择模型"
      />,
    );
    expect(screen.getByText("选择模型")).toBeTruthy();
  });

  it("shows selected value on trigger in mode='id'", () => {
    render(
      <ModelPicker
        value="m1"
        onChange={vi.fn()}
        providers={providers}
        models={models}
        mode="id"
      />,
    );
    expect(screen.getByText("claude-sonnet")).toBeTruthy();
  });

  it("shows selected value on trigger in mode='name'", () => {
    render(
      <ModelPicker
        value="gpt-4o"
        onChange={vi.fn()}
        providers={providers}
        models={models}
        mode="name"
      />,
    );
    expect(screen.getByText("gpt-4o")).toBeTruthy();
  });

  it("opens panel on click and shows providers", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    expect(screen.getByText("OpenAI")).toBeTruthy();
  });

  it("shows models for selected provider", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Hover over Anthropic to select it
    const anthropicBtn = screen.getByText("Anthropic").closest("button");
    if (anthropicBtn) fireEvent.mouseEnter(anthropicBtn);
    expect(screen.getByText("claude-sonnet")).toBeTruthy();
    expect(screen.getByText("claude-opus")).toBeTruthy();
  });

  it("mode='id' fires onChange with model id", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        mode="id"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    const anthropicBtn = screen.getByText("Anthropic").closest("button");
    if (anthropicBtn) fireEvent.mouseEnter(anthropicBtn);
    // Find the claude-sonnet button in the right panel (not the trigger)
    const allSonnet = screen.getAllByText("claude-sonnet");
    // The last one should be in the dropdown panel
    const modelBtn = allSonnet[allSonnet.length - 1].closest("button");
    if (modelBtn) fireEvent.click(modelBtn);
    expect(onChange).toHaveBeenCalledWith("m1");
  });

  it("mode='name' fires onChange with model clientName", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        mode="name"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    const openaiBtn = screen.getByText("OpenAI").closest("button");
    if (openaiBtn) fireEvent.mouseEnter(openaiBtn);
    // Find gpt-4o button (exact match, not gpt-4o-mini)
    const allGpt = screen.getAllByText("gpt-4o");
    const exactMatch = allGpt.find(
      (el) => el.closest("button")?.textContent?.trim() === "gpt-4o",
    );
    if (exactMatch) {
      const btn = exactMatch.closest("button");
      if (btn) fireEvent.click(btn);
    }
    expect(onChange).toHaveBeenCalledWith("gpt-4o");
  });

  it("filters by availableModels in mode='id'", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
        availableModels={["m3"]}
        mode="id"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Only OpenAI should appear (has m3)
    expect(screen.getByText("OpenAI")).toBeTruthy();
    // Anthropic should NOT appear (no available models)
    expect(screen.queryByText("Anthropic")).toBeNull();
  });

  it("filters by availableModels in mode='name'", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
        availableModels={["claude-sonnet"]}
        mode="name"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    expect(screen.queryByText("OpenAI")).toBeNull();
  });

  it("shows empty state when no models available", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={[]}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Both left and right panels show empty state
    const emptyStates = screen.getAllByText("无可用模型");
    expect(emptyStates.length).toBeGreaterThanOrEqual(1);
  });

  it("closes panel on outside click", () => {
    render(
      <div>
        <ModelPicker
          value=""
          onChange={vi.fn()}
          providers={providers}
          models={models}
        />
        <div data-testid="outside">Outside</div>
      </div>,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    fireEvent.mouseDown(screen.getByTestId("outside"));
    expect(screen.queryByText("Anthropic")).toBeNull();
  });

  it("shows count badge next to provider name", () => {
    render(
      <ModelPicker
        value=""
        onChange={vi.fn()}
        providers={providers}
        models={models}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Anthropic has 2 models
    const anthropicBtn = screen.getByText("Anthropic").closest("button");
    expect(anthropicBtn?.textContent).toContain("2");
    // OpenAI has 2 models
    const openaiBtn = screen.getByText("OpenAI").closest("button");
    expect(openaiBtn?.textContent).toContain("2");
  });
});
