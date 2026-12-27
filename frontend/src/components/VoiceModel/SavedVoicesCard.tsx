'use client';

import { useEffect, useState } from 'react';
import { Trash2 } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { SettingsCard } from '@/components/LiveAssist/SettingsCard';
import { safeInvoke } from '@/lib/tauriSafe';

/** A voz é um dado biométrico: quem salvou precisa poder ver e apagar. */
export function SavedVoicesCard() {
  const [voices, setVoices] = useState<string[] | null>(null);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void safeInvoke<string[]>('saved_voices_list').then((result) => {
      if (result.ok) setVoices(result.value);
    });
  }, []);

  if (!voices) return null;

  const erase = async (name: string | null) => {
    setBusy(true);
    const result = await safeInvoke<string[]>('saved_voices_delete', { name });
    setBusy(false);
    setAsking(false);
    if (!result.ok) {
      toast.error(result.error || 'Não foi possível apagar a voz');
      return;
    }
    setVoices(result.value);
    toast.success(name ? `Voz de ${name} apagada` : 'Vozes salvas apagadas');
  };

  return (
    <SettingsCard
      title="Vozes salvas"
      description="Servem para reconhecer quem fala nas próximas reuniões. Ficam só neste computador. Apagar uma voz não muda as reuniões já gravadas."
    >
      {voices.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nenhuma voz salva. Ao dar nome a uma voz numa reunião, ela aparece aqui.</p>
      ) : (
        <>
          <ul className="max-h-64 divide-y divide-border overflow-y-auto rounded-md border">
            {voices.map((name) => (
              <li key={name} className="flex items-center justify-between gap-3 px-3 py-1.5 text-sm">
                <span className="min-w-0 truncate">{name}</span>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  aria-label={`Apagar a voz de ${name}`}
                  onClick={() => erase(name)}
                >
                  <Trash2 /> Apagar
                </Button>
              </li>
            ))}
          </ul>
          <div className="flex flex-wrap items-center gap-2">
            {asking ? (
              <>
                <span className="text-sm">Apagar as {voices.length} vozes? Não dá para desfazer.</span>
                <Button type="button" variant="destructive" size="sm" disabled={busy} onClick={() => erase(null)}>
                  Apagar todas
                </Button>
                <Button type="button" variant="ghost" size="sm" onClick={() => setAsking(false)}>
                  Manter
                </Button>
              </>
            ) : (
              <Button type="button" variant="outline" size="sm" disabled={busy} onClick={() => setAsking(true)}>
                Apagar todas
              </Button>
            )}
          </div>
        </>
      )}
    </SettingsCard>
  );
}
