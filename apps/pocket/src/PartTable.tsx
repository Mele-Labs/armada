// A table part: a header band over hairline rows, each cell in a fixed column. It informs and never asks, and scrolls
// sideways inside its own box where the screen is narrower than its columns, so the page does not.

export function PartTable({
  columns,
  rows,
}: {
  columns: readonly string[];
  rows: readonly (readonly string[])[];
}) {
  return (
    <div className="pk-table" role="group" aria-label="Table rows" tabIndex={0}>
      <table className="pk-table__grid">
        <colgroup>
          {columns.map((name, at) => (
            <col key={`${String(at)} ${name}`} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((name, at) => (
              <th key={`${String(at)} ${name}`} scope="col">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, at) => (
            <tr key={`${String(at)} ${row.join(" ")}`}>
              {columns.map((name, cell) => (
                <td key={`${String(cell)} ${name}`}>{row[cell] ?? ""}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
