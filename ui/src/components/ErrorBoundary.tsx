import { Component, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  error: Error | null;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("Grim Dawn Toolkit render error:", error, info);
  }

  render() {
    if (this.state.error) {
      return (
        <div
          style={{
            minHeight: "100vh",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 24,
            background: "var(--bg)",
            color: "var(--text)",
          }}
        >
          <div className="panel-card" style={{ maxWidth: 520, width: "100%" }}>
            <h2 style={{ margin: "0 0 8px", color: "var(--gold)" }}>
              Something went wrong in the UI
            </h2>
            <p style={{ margin: "0 0 12px", fontSize: 13, color: "var(--text-muted)" }}>
              Grim Dawn Toolkit encountered an unexpected display error. Your save files were not
              modified.
            </p>
            <pre
              style={{
                background: "#0d1016",
                border: "1px solid var(--border)",
                borderRadius: 6,
                padding: 10,
                fontSize: 12,
                whiteSpace: "pre-wrap",
                wordBreak: "break-word",
                margin: "0 0 14px",
                color: "#f28b82",
              }}
            >
              {this.state.error.message || String(this.state.error)}
            </pre>
            <div className="btn-row">
              <button
                type="button"
                className="primary"
                onClick={() => this.setState({ error: null })}
              >
                Try Recovering
              </button>
              <button type="button" onClick={() => window.location.reload()}>
                Reload App
              </button>
            </div>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
