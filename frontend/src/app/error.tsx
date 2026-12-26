'use client';

import { useEffect } from 'react';
import { CrashNotice } from '@/components/Shell/CrashNotice';

/** Uma tela falhou: a barra lateral e o estado da gravação, que ficam no layout, continuam. */
export default function PageError({ error, reset }: { error: Error; reset: () => void }) {
  useEffect(() => {
    console.error('Screen failed:', error);
  }, [error]);
  return <CrashNotice title="Esta tela parou de funcionar" onRetry={reset} />;
}
