let closeCurrent: (() => void) | null = null;

/** Lets the close shortcuts reach whichever dialog is open. Returns a way to undo it. */
export function registerModal(close: () => void): () => void {
  closeCurrent = close;
  return () => {
    if (closeCurrent === close) closeCurrent = null;
  };
}

export const closeModal = () => closeCurrent?.();
