import { Icon } from "../Shared/Icon";
interface ModalCloseButtonProps {
  label: string;
  onClick: () => void;
}

export function ModalCloseButton({ label, onClick }: ModalCloseButtonProps) {
  return (
    <button type="button" className="modal-close-button" aria-label={label} onClick={onClick}>
      <Icon name="close" />
    </button>
  );
}
