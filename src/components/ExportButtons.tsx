type Props = {
  disabled: boolean;
  onExportTxt: () => void;
  onExportSrt: () => void;
  onExportVtt: () => void;
  onExportPdf: () => void;
  onExportDocx: () => void;
  exportTxtLabel: string;
  exportSrtLabel: string;
  exportVttLabel: string;
  exportPdfLabel: string;
  exportDocxLabel: string;
};

export function ExportButtons({
  disabled,
  onExportTxt,
  onExportSrt,
  onExportVtt,
  onExportPdf,
  onExportDocx,
  exportTxtLabel,
  exportSrtLabel,
  exportVttLabel,
  exportPdfLabel,
  exportDocxLabel,
}: Props) {
  return (
    <div className="actions">
    <button className="btn" disabled={disabled} onClick={onExportTxt}>
    {exportTxtLabel}
    </button>
    <button className="btn" disabled={disabled} onClick={onExportSrt}>
    {exportSrtLabel}
    </button>
    <button className="btn" disabled={disabled} onClick={onExportVtt}>
    {exportVttLabel}
    </button>
    <button className="btn" disabled={disabled} onClick={onExportDocx}>
    {exportDocxLabel}
    </button>
    <button className="btn btn--primary" disabled={disabled} onClick={onExportPdf}>
    {exportPdfLabel}
    </button>
    </div>
  );
}
