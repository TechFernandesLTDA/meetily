'use client';

import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { CheckCircle2, KeyRound, RefreshCw, Sparkles } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { errorText } from '@/lib/errorText';
import {
  AI_COMPANY,
  MEETILY_PLUS_MODEL,
  MEETILY_PLUS_PROVIDER,
  type PlusStatus,
  usageLine,
  usagePercent,
} from '@/lib/meetilyPlus';

interface MeetilyPlusCardProps {
  currentProvider?: string;
  /** Passa os resumos para a nuvem. A chave fica no Rust e não chega a esta tela. */
  onActivate: (model: string) => Promise<void> | void;
  onKeyChange?: (hasKey: boolean) => void;
}

export function MeetilyPlusCard({ currentProvider, onActivate, onKeyChange }: MeetilyPlusCardProps) {
  const [status, setStatus] = useState<PlusStatus | null>(null);
  const [keyInput, setKeyInput] = useState('');
  const [busy, setBusy] = useState<'trial' | 'key' | 'refresh' | 'remove' | null>(null);
  const active = currentProvider === MEETILY_PLUS_PROVIDER;

  const show = useCallback(
    (next: PlusStatus) => {
      setStatus(next);
      onKeyChange?.(next.hasKey);
    },
    [onKeyChange],
  );

  useEffect(() => {
    let current = true;
    invoke<PlusStatus>('meetily_plus_status')
      .then((next) => current && show(next))
      .catch((error) => console.error('Meetily Plus status failed:', error));
    return () => {
      current = false;
    };
  }, [show]);

  const run = async (kind: NonNullable<typeof busy>, work: () => Promise<void>) => {
    setBusy(kind);
    try {
      await work();
    } catch (error) {
      toast.error(errorText(error));
    } finally {
      setBusy(null);
    }
  };

  const startTrial = () =>
    run('trial', async () => {
      show(await invoke<PlusStatus>('meetily_plus_start_trial'));
      await onActivate(MEETILY_PLUS_MODEL);
      toast.success('Teste grátis do Meetily Plus ativado.');
    });

  const saveKey = () =>
    run('key', async () => {
      show(await invoke<PlusStatus>('meetily_plus_use_key', { key: keyInput }));
      setKeyInput('');
      await onActivate(MEETILY_PLUS_MODEL);
      toast.success('Chave do Meetily Plus ativada.');
    });

  const refresh = () => run('refresh', async () => show(await invoke<PlusStatus>('meetily_plus_status')));

  const remove = () =>
    run('remove', async () => {
      await invoke('meetily_plus_remove_key');
      show({ hasKey: false, usage: null, problem: null });
      toast.success('Chave removida deste computador.');
    });

  const percent = usagePercent(status?.usage);

  return (
    <section aria-labelledby="meetily-plus-title" className="mb-4 space-y-3 rounded-xl border border-primary/25 bg-primary/5 p-4">
      <div className="space-y-1">
        <h4 id="meetily-plus-title" className="flex flex-wrap items-center gap-1.5 text-sm font-semibold">
          <Sparkles className="h-4 w-4 text-primary" aria-hidden />
          Meetily Plus: IA na nuvem, sem instalar nada
          {active && (
            <span className="inline-flex items-center gap-1 rounded-full bg-success-soft px-2 py-0.5 text-[11px] font-medium text-success">
              <CheckCircle2 className="h-3 w-3" aria-hidden />
              Em uso
            </span>
          )}
        </h4>
        <p className="text-xs text-muted-foreground">
          É opcional. Transcrição, resumo local, Ollama e chave própria continuam grátis. A assinatura ainda não está à venda.
        </p>
        <p className="text-xs text-foreground">
          <strong>Antes de ligar:</strong> o texto da reunião e as suas perguntas saem deste computador, passam pelo servidor da Tech
          Fernandes e são processados pela {AI_COMPANY}. O áudio não é enviado. Não use em conversa que não pode sair daqui.
        </p>
      </div>

      {status?.hasKey && (
        <div className="space-y-1.5 rounded-lg border border-border bg-background/70 p-2.5" aria-live="polite">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="font-medium">{status.usage ? usageLine(status.usage) : 'Chave salva neste computador'}</span>
            <span className="flex gap-1">
              <Button type="button" variant="ghost" size="sm" className="h-7 gap-1 text-xs" onClick={refresh} disabled={busy !== null}>
                <RefreshCw className={busy === 'refresh' ? 'h-3 w-3 animate-spin' : 'h-3 w-3'} aria-hidden />
                Atualizar
              </Button>
              <Button type="button" variant="ghost" size="sm" className="h-7 text-xs" onClick={remove} disabled={busy !== null || active}>
                Remover chave
              </Button>
            </span>
          </div>
          {percent !== null && (
            <div
              className="h-1.5 w-full overflow-hidden rounded-full bg-muted"
              role="progressbar"
              aria-label="Uso da IA na nuvem"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={percent}
            >
              <div className="h-full rounded-full bg-primary" style={{ width: `${percent}%` }} />
            </div>
          )}
          {active && <p className="text-[11px] text-muted-foreground">Para remover a chave, escolha antes outro provedor de resumo.</p>}
          {status.problem && <p className="text-xs text-danger">{status.problem}</p>}
          {!active && (
            <Button type="button" size="sm" className="h-8 text-xs" onClick={() => void onActivate(MEETILY_PLUS_MODEL)}>
              Usar nos resumos
            </Button>
          )}
        </div>
      )}

      {status && !status.hasKey && (
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" className="h-8 text-xs" onClick={startTrial} disabled={busy !== null}>
            {busy === 'trial' ? 'Ativando…' : 'Testar grátis em 5 reuniões'}
          </Button>
          <form
            className="flex min-w-[240px] flex-1 items-center gap-1.5"
            onSubmit={(event) => {
              event.preventDefault();
              void saveKey();
            }}
          >
            <Input
              value={keyInput}
              onChange={(event) => setKeyInput(event.target.value)}
              placeholder="TF-XXXX-XXXX-XXXX-XXXX"
              aria-label="Chave do Meetily Plus"
              autoComplete="off"
              spellCheck={false}
              className="h-8 font-mono text-xs"
            />
            <Button type="submit" size="sm" variant="secondary" className="h-8 gap-1 text-xs" disabled={busy !== null || !keyInput.trim()}>
              <KeyRound className="h-3 w-3" aria-hidden />
              {busy === 'key' ? 'Conferindo…' : 'Usar chave'}
            </Button>
          </form>
          <p className="w-full text-[11px] text-muted-foreground">
            O teste não pede cartão. Para valer uma vez por computador, enviamos um código calculado a partir do identificador dele; o
            identificador em si não sai daqui.
          </p>
        </div>
      )}
    </section>
  );
}
