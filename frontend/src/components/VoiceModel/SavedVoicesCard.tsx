'use client';

import { useCallback, useEffect, useState } from 'react';
import { Trash2 } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { SettingsCard } from '@/components/LiveAssist/SettingsCard';
import { safeInvoke } from '@/lib/tauriSafe';

/** A voz é um dado biométrico: quem salvou precisa poder ver e apagar. */
export function SavedVoicesCard() {
  const [voices, setVoices] = useState<string[] | null>(null);
  const [failed, setFailed] = useState(false);
  /** O que espera confirmação: uma voz pelo nome, ou todas. */
  const [asking, setAsking] = useState<{ name: string | null } | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const result = await safeInvoke<string[]>('saved_voices_list');
    setFailed(!result.ok);
    if (result.ok) setVoices(result.value);
  }, []);

  useEffect(() => { void load(); }, [load]);

  if (failed) {
    return (
      <SettingsCard title="Vozes salvas" description="Não foi possível ler as vozes salvas neste computador.">
        <div>
          <Button type="button" variant="outline" size="sm" onClick={() => void load()}>Tentar de novo</Button>
        </div>
      </SettingsCard>
    );
  }
  if (!voices) return null;

  const erase = async (name: string | null) => {
    setBusy(true);
    const result = await safeInvoke<string[]>('saved_voices_delete', { name });
    setBusy(false);
    setAsking(null);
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
                  onClick={() => setAsking({ name })}
                >
                  <Trash2 /> Apagar
                </Button>
              </li>
            ))}
          </ul>
          <div className="flex flex-wrap items-center gap-2">
            {asking ? (
              <>
                <span className="text-sm" role="status">
                  {asking.name ? `Apagar a voz de ${asking.name}?` : `Apagar as ${voices.length} vozes?`} Não dá para desfazer.
                </span>
                <Button type="button" variant="destructive" size="sm" disabled={busy} onClick={() => erase(asking.name)}>
                  Sim, apagar
                </Button>
                <Button type="button" variant="ghost" size="sm" onClick={() => setAsking(null)}>
                  Manter
                </Button>
              </>
            ) : (
              <Button type="button" variant="outline" size="sm" disabled={busy} onClick={() => setAsking({ name: null })}>
                Apagar todas
              </Button>
            )}
          </div>
        </>
      )}
    </SettingsCard>
  );
}
