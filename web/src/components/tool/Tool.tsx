import { useEffect, useState } from 'react';

export default function Tool() {
  const [version, setVersion] = useState('');
  useEffect(() => {
    const worker = new Worker(new URL('../../worker/engine.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (e: MessageEvent<string>) => setVersion(e.data);
    return () => worker.terminate();
  }, []);
  return <p>Engine {version || 'starting'}</p>;
}
