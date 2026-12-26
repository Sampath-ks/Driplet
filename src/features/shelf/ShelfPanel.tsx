import { ipc } from "@/lib/ipc";
import { formatBytes } from "@/lib/format";
import { CloseIcon, FileIcon, FolderIcon } from "@/lib/icons";
import { useLive } from "@/state/live";

export function ShelfPanel() {
  const items = useLive((s) => s.shelf);
  const set = useLive((s) => s.set);

  if (items.length === 0) {
    return <p className="empty">Drop files on the island to hold them here while you find the right folder.</p>;
  }

  return (
    <div className="list-panel">
      <div className="chips">
        <span className="muted">{items.length} on the shelf</span>
        <button className="chip" onClick={() => ipc.shelf.clear().then(() => set({ shelf: [] }))}>
          Clear
        </button>
        {/* TODO(send-to-phone): "Send to phone" opens a QR code for these files. */}
      </div>
      <ul className="rows">
        {items.map((item) => (
          <li key={item.path} className="row" title={item.path}>
            <span className="row-icon">{item.isDir ? <FolderIcon size={16} /> : <FileIcon size={16} />}</span>
            <span className="row-main">{item.name}</span>
            {!item.isDir && <span className="muted tabular">{formatBytes(item.sizeBytes)}</span>}
            <button
              className="icon-btn"
              aria-label="Remove from shelf"
              onClick={() => ipc.shelf.remove(item.path).then((shelf) => set({ shelf }))}
            >
              <CloseIcon />
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
