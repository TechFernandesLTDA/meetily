'use client';

import { useEffect } from 'react';
import './globals.css';
import { CrashNotice } from '@/components/Shell/CrashNotice';

/** O layout falhou. Recarregar lê de novo o estado da gravação, que está no Rust. */
export default function GlobalError({ error }: { error: Error }) {
  useEffect(() => {
    console.error('App layout failed:', error);
  }, [error]);
  return (
    <html lang="pt-BR">
      <body className="h-screen bg-background">
        <CrashNotice title="O Meetily parou de responder" retryLabel="Recarregar" onRetry={() => window.location.reload()} />
      </body>
    </html>
  );
}
