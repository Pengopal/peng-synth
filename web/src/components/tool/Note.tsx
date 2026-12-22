import { CircleAlert, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

/** Something the person needs to know. An error stops them, a warning doesn't. */
export function Note({ kind, children }: { kind: 'error' | 'warning'; children: ReactNode }) {
  const Icon = kind === 'error' ? CircleAlert : TriangleAlert;
  return (
    <div className={`note note--${kind}`} role={kind === 'error' ? 'alert' : undefined}>
      <Icon aria-hidden size={20} strokeWidth={1.75} />
      <div>{children}</div>
    </div>
  );
}
