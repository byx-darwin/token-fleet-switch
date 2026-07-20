import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import ProtocolConfigEditor from "./ProtocolConfigEditor";
import type { ProtocolConfig } from "./ProtocolConfigEditor";

const PROTOCOLS = [
  { value: "anthropic_messages", label: "Anthropic Messages" },
  { value: "openai_chat", label: "OpenAI Chat" },
  { value: "openai_responses", label: "OpenAI Responses" },
];

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => {
      const map: Record<string, string> = {
        "channels.rewritePath": "Rewrite Path",
        "channels.rewritePathPlaceholder": "e.g. /v1/messages",
        "channels.rewritePathHint": "Override the request path.",
      };
      return map[key] ?? key;
    },
  }),
}));

describe("ProtocolConfigEditor", () => {
  it("renders all protocol checkboxes", () => {
    render(
      <ProtocolConfigEditor
        value={[]}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    expect(screen.getByText("Anthropic Messages")).toBeTruthy();
    expect(screen.getByText("OpenAI Chat")).toBeTruthy();
    expect(screen.getByText("OpenAI Responses")).toBeTruthy();
  });

  it("shows rewritePath input for checked protocols when showRewritePath is true", () => {
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const input = screen.getByPlaceholderText("/v1/messages");
    expect(input).toBeTruthy();
    expect((input as HTMLInputElement).value).toBe("/v1/messages");
  });

  it("does not show rewritePath inputs when showRewritePath is false", () => {
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    const { container } = render(
      <ProtocolConfigEditor
        value={value}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath={false}
      />,
    );
    const inputs = container.querySelectorAll("input.font-mono");
    expect(inputs.length).toBe(0);
  });

  it("calls onChange with new entry when checkbox is checked", () => {
    const onChange = vi.fn();
    render(
      <ProtocolConfigEditor
        value={[]}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const checkboxes = screen.getAllByRole("checkbox");
    fireEvent.click(checkboxes[1]); // OpenAI Chat
    expect(onChange).toHaveBeenCalledWith([
      { protocol: "openai_chat", rewritePath: "" },
    ]);
  });

  it("calls onChange without entry when checkbox is unchecked", () => {
    const onChange = vi.fn();
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const checkboxes = screen.getAllByRole("checkbox");
    fireEvent.click(checkboxes[0]); // uncheck anthropic
    expect(onChange).toHaveBeenCalledWith([]);
  });

  it("calls onChange with updated rewritePath when input changes", () => {
    const onChange = vi.fn();
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const input = screen.getByPlaceholderText("/v1/messages");
    fireEvent.change(input, { target: { value: "/v1/messages" } });
    expect(onChange).toHaveBeenCalledWith([
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ]);
  });
});
