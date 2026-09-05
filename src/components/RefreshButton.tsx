import "./RefreshButton.css";
import { Icon } from "./Shared/Icon";

interface RefreshButtonProps {
  loading: boolean;
  onClick: () => void | Promise<void>;
}

export function RefreshButton({ loading, onClick }: RefreshButtonProps) {
  return (
    <button
      type="button"
      onClick={() => void onClick()}
      disabled={loading}
      className={`lt-refresh ${loading ? "lt-refresh--busy" : "lt-refresh--idle"}`}
    >
      <Icon name="refresh" size={16}
        className={` ${loading ? "spin-icon" : ""}`}
       />
      Refresh
    </button>
  );
}
