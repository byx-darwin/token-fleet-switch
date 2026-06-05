import { Component, type ReactNode } from "react";

interface Props { children: ReactNode; fallback?: ReactNode }
interface State { hasError: boolean; error: Error | null }

export class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false, error: null };
  static getDerivedStateFromError(error: Error): { hasError: boolean; error: Error } { return { hasError: true, error }; }
  override render(): React.ReactNode {
    if (this.state.hasError) {
      return this.props.fallback ?? (
        <div style={{padding:24,color:"#f87171",background:"#1e293b",height:"100vh"}}>
          <h2 style={{fontSize:"1.25rem",marginBottom:12}}>Page Error</h2>
          <pre style={{fontSize:12,color:"#94a3b8",whiteSpace:"pre-wrap"}}>
            {this.state.error?.message ?? "Unknown error"}
          </pre>
        </div>
      );
    }
    return this.props.children;
  }
}
