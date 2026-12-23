import { useBackend } from "../api";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { Problem } from "./Rows";
import { useAction } from "../lib/useAction";

const BUTTON_WIDTH = 96;

interface ForgetDialogProps {
  device: { id: string; name: string };
  onClose: () => void;
  onForgotten: () => void;
}

export function ForgetDialog({ device, onClose, onForgotten }: ForgetDialogProps) {
  const backend = useBackend();
  const { problem, run } = useAction();
  const forget = async () => {
    if (await run(() => backend.forgetDevice(device.id))) onForgotten();
  };
  return (
    <Dialog
      size="small"
      title={`Forget ${device.name}?`}
      text="It leaves your saved devices. To connect again you need its ID or address."
      onCancel={onClose}
      buttons={
        <>
          <Button width={BUTTON_WIDTH} onClick={onClose}>
            Cancel
          </Button>
          <Button kind="danger" width={BUTTON_WIDTH} onClick={() => void forget()}>
            Forget
          </Button>
        </>
      }
    >
      <Problem text={problem} />
    </Dialog>
  );
}
