import { useState } from 'react';
import type { Bar, Chart as Data } from '../../worker/generated/peng_synth';

const percent = (rows: number, total: number) => {
  const share = (rows / total) * 100;
  return share > 0 && share < 1 ? 'under 1%' : `${Math.round(share)}%`;
};

/** How one column of the invented rows is spread out. */
export function Chart({ data, total }: { data: Data; total: number }) {
  if (!data.bars.length) return <p className="hint">Every value is missing.</p>;
  return data.ordered ? <Histogram data={data} total={total} /> : <Categories data={data} total={total} />;
}

function Categories({ data: { bars, notShown }, total }: { data: Data; total: number }) {
  const most = Math.max(...bars.map((b) => b.rows));
  return (
    <div>
      <ul className="bars" role="list">
        {bars.map((b) => (
          <li key={b.label}>
            <span className="bars__label" title={b.label}>{b.label}</span>
            <span className="bars__track" aria-hidden><span style={{ width: `${(b.rows / most) * 100}%` }} /></span>
            <span className="bars__share">{percent(b.rows, total)}</span>
          </li>
        ))}
      </ul>
      {notShown > 0 && <p className="hint">And {notShown} more {notShown === 1 ? 'value' : 'values'}.</p>}
    </div>
  );
}

function Histogram({ data: { column, bars, low, high, missing }, total }: { data: Data; total: number }) {
  const [over, setOver] = useState<Bar | null>(null);
  const tallest = bars.reduce((a, b) => (b.rows > a.rows ? b : a));
  const missed = missing > 0 ? ` ${percent(missing, total)} are missing.` : '';
  return (
    <div>
      <p className="hist__reading" aria-hidden>
        {over ? `${over.label}: ${over.rows.toLocaleString('en')} rows` : `Most common: ${tallest.label}`}
      </p>
      <div
        className="hist"
        role="img"
        aria-label={`${column} runs from ${low} to ${high}. Most common: ${tallest.label}.${missed}`}
        onPointerLeave={() => setOver(null)}
      >
        {bars.map((b) => (
          <span key={b.label} className="hist__slot" onPointerEnter={() => setOver(b)} onPointerDown={() => setOver(b)}>
            <span style={{ height: `${(b.rows / tallest.rows) * 100}%` }} />
          </span>
        ))}
      </div>
      <p className="hist__ends" aria-hidden>
        <span>{low}</span>
        <span>{high}</span>
      </p>
      {missed && <p className="hint">{missed.trim()}</p>}
    </div>
  );
}
