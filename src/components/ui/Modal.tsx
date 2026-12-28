import * as Dialog from "@radix-ui/react-dialog";
import type { ReactNode } from "react";

/**
 * Shared dialog shell: traps focus, closes on Escape and returns focus afterwards.
 * It renders outside the glass panels, so it always covers the whole window.
 */
export function Modal({ label, onClose, children }: { label: string; onClose: () => void; children: ReactNode }) {
  return (
    <Dialog.Root open onOpenChange={(open) => { if (!open) onClose(); }}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[60] bg-black/55" />
        <Dialog.Content
          aria-describedby={undefined}
          // a stray click outside must not throw away a half-filled form
          onInteractOutside={(e) => e.preventDefault()}
          className="fixed inset-0 z-[61] flex overflow-y-auto p-4 outline-none"
        >
          <Dialog.Title className="sr-only">{label}</Dialog.Title>
          <div className="m-auto flex w-full justify-center">{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
