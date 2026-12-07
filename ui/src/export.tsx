import { useState } from "react";
import { Copy, Download } from "lucide-react";
import { api, backendAvailable, errorMessage } from "./api";
import { useToast } from "./toast";

const FORMATS = [
  { id: "json", label: "JSON", extension: "json" },
  { id: "csv", label: "CSV", extension: "csv" },
  { id: "markdown", label: "Markdown", extension: "md" },
] as const;

type ExportWhat = "snapshot" | "findings" | "time-lapse";
type ExportFormatId = (typeof FORMATS)[number]["id"];

/** Copy or save one report as JSON, CSV or Markdown. */
export function ExportButtons({ repositoryId, what }: { repositoryId: number; what: ExportWhat }) {
  const [format, setFormat] = useState<ExportFormatId>("json");
  const [busy, setBusy] = useState(false);
  const toast = useToast();

  if (!backendAvailable) return null;

  async function copy() {
    setBusy(true);
    try {
      const content = await api.exportReport(repositoryId, what, format, null);
      await navigator.clipboard.writeText(content);
      toast.push({ title: "Report copied", message: `${what} as ${format}`, tone: "success" });
    } catch (cause) {
      toast.push({ title: "Export failed", message: errorMessage(cause), tone: "danger" });
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    setBusy(true);
    try {
      const directory = await api.chooseDirectory();
      if (!directory) return;
      const extension = FORMATS.find((entry) => entry.id === format)?.extension ?? format;
      const stamp = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      const path = `${directory}\\codecursor-${what}-${stamp}.${extension}`;
      await api.exportReport(repositoryId, what, format, path);
      toast.push({ title: "Report saved", message: path, tone: "success" });
    } catch (cause) {
      toast.push({ title: "Export failed", message: errorMessage(cause), tone: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex items-center gap-1.5">
      <select
        className="input h-7 w-24 py-0 text-[11.5px]"
        aria-label="Export format"
        value={format}
        onChange={(event) => setFormat(event.target.value as ExportFormatId)}
      >
        {FORMATS.map((entry) => (
          <option key={entry.id} value={entry.id}>
            {entry.label}
          </option>
        ))}
      </select>
      <button type="button" className="btn h-7 px-2 text-[11.5px]" onClick={() => void copy()} disabled={busy}>
        <Copy className="h-3 w-3" /> Copy
      </button>
      <button type="button" className="btn h-7 px-2 text-[11.5px]" onClick={() => void save()} disabled={busy}>
        <Download className="h-3 w-3" /> Save
      </button>
    </div>
  );
}
