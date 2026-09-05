import "./ArtifactListView.css";
import { type ReactNode } from "react";
import { CardGrid, EmptyState, PageHeader, PageShell } from "./PageLayout";

export interface ArtifactListViewProps<T> {
  title: string;
  description?: string;
  headerActions?: ReactNode;
  summary?: ReactNode;
  filterBar?: ReactNode;
  items: T[];
  totalCount: number;
  loading?: boolean;
  loadingMessage?: string;
  error?: string | null;
  emptyAllMessage?: ReactNode;
  emptyFilteredMessage?: ReactNode;
  minColumnWidth?: number;
  renderItem?: (item: T, index: number) => ReactNode;
  children?: ReactNode;
}

export function ArtifactListView<T>({
  title,
  description,
  headerActions,
  summary,
  filterBar,
  items,
  totalCount,
  loading = false,
  loadingMessage = "Loading…",
  error = null,
  emptyAllMessage = "No items recorded yet.",
  emptyFilteredMessage = "No items match these filters.",
  minColumnWidth,
  renderItem,
  children,
}: ArtifactListViewProps<T>) {
  return (
    <PageShell archetype="dense">
      <PageHeader
        title={title}
        description={description}
        actions={headerActions}
      />

      {error && (
        <div
          role="alert"
          className="lt-artifact-list-view-1"
        >
          {error}
        </div>
      )}

      {loading && (
        <p
          role="status"
          className="lt-artifact-list-view-2"
        >
          {loadingMessage}
        </p>
      )}

      {summary}

      {filterBar}

      {totalCount === 0 && !loading && (
        typeof emptyAllMessage === "string" ? (
          <EmptyState>{emptyAllMessage}</EmptyState>
        ) : (
          emptyAllMessage
        )
      )}

      {totalCount > 0 && items.length === 0 && !loading && (
        <EmptyState>{emptyFilteredMessage}</EmptyState>
      )}

      {items.length > 0 && (
        renderItem ? (
          <CardGrid minColumnWidth={minColumnWidth}>
            {items.map((item, index) => renderItem(item, index))}
          </CardGrid>
        ) : (
          children
        )
      )}
    </PageShell>
  );
}
