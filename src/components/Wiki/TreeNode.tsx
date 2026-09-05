import "./TreeNode.css";
import { Icon } from "../Shared/Icon";
import { useState } from "react";
import type { WikiNode } from "../../types";

export interface TreeNodeProps {
  node: WikiNode;
  onSelect: (node: WikiNode) => void;
  depth: number;
}

export function TreeNode({ node, onSelect, depth }: TreeNodeProps) {
  const isFile = node.kind === "file";
  const [expanded, setExpanded] = useState(depth === 0);
  const icon = isFile
    ? "article"
    : node.kind === "knowledge"
      ? "folder_open"
      : "folder";

  const handleToggle = (e: React.MouseEvent) => {
    if (isFile) {
      onSelect(node);
    } else {
      e.stopPropagation();
      setExpanded(!expanded);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (isFile && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      onSelect(node);
    } else if (!isFile && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      setExpanded(!expanded);
    }
  };

  return (
    <div>
      <div
        role="button"
        tabIndex={0}
        aria-expanded={isFile ? undefined : expanded}
        onClick={handleToggle}
        onKeyDown={handleKeyDown}
        className={["lt-tree-node-3", (isFile ? "lt-tree-node-1" : "lt-tree-node-2")].filter(Boolean).join(" ")} style={{ padding: `6px 8px 6px ${16 + depth * 20}px` }}
      >
        {/* Chevron for folders */}
        {!isFile && (
          <Icon name={expanded ? "expand_more" : "chevron_right"} size={16}
            className="lt-tree-node-4"
           />
        )}
        {/* Spacer for files to align them with folders having chevrons */}
        {isFile && <div className="lt-tree-node-5"  />}
        <Icon name={icon} size={isFile ? 15 : 17}
          className={[(isFile ? "lt-tree-node-6" : "lt-tree-node-7")].filter(Boolean).join(" ")}
         />
        <span className="lt-tree-node-8">{node.name}</span>
        {node.count !== null && node.count !== undefined && !isFile && (
          <span
            className="lt-tree-node-9"
          >
            {node.count}
          </span>
        )}
      </div>
      {expanded &&
        node.children.map((child, i) => (
          <TreeNode key={i} node={child} onSelect={onSelect} depth={depth + 1} />
        ))}
    </div>
  );
}
