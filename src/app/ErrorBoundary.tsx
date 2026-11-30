import { Component, type ReactNode } from "react";
import { t } from "../lib/i18n";

export class ErrorBoundary extends Component<{ children: ReactNode; label?: string }, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 p-6 text-center text-data">
        <span className="text-short">{t("{label} ist abgestürzt.", { label: this.props.label ?? t("Dieser Bereich") })}</span>
        <span className="max-w-lg break-words text-muted">{this.state.error.message}</span>
        <button className="rounded-control border border-strong px-3 py-1 text-primary hover:bg-hover" onClick={() => this.setState({ error: null })}>
          {t("Neu laden")}
        </button>
      </div>
    );
  }
}
