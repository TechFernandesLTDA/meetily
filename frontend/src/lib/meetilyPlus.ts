/** Meetily Plus: IA na nuvem, opcional. O endereço e a chave ficam no Rust (`meetily_plus.rs`). */
/**
 * Desligado na 1.9.0, por decisão de 26/12/2026: falta escolher o provedor de IA e pedir
 * consentimento antes do primeiro envio. Ligar exige os dois e a revisão de PRIVACY_POLICY.md.
 */
export const MEETILY_PLUS_AVAILABLE: boolean = false;

export const MEETILY_PLUS_PROVIDER = 'meetily-plus';
export const MEETILY_PLUS_MODEL = 'meetily-plus-fast';

/** Quem processa o texto depois do nosso servidor. Muda junto com o servidor e com PRIVACY_POLICY.md. */
export const AI_COMPANY = 'DeepSeek';

export interface PlusUsage {
  plan: string;
  tokens_used: number;
  token_quota: number | null;
  tokens_remaining: number | null;
  meetings_used: number;
  meetings_quota: number | null;
  meetings_remaining: number | null;
  expires_at: string | null;
}

export interface PlusStatus {
  hasKey: boolean;
  usage: PlusUsage | null;
  problem: string | null;
}

const PLANS: Record<string, string> = { trial: 'Teste grátis', monthly: 'Plano mensal', yearly: 'Plano anual', annual: 'Plano anual' };

export function usageLine(usage: PlusUsage): string {
  const parts = [PLANS[usage.plan] ?? `Plano ${usage.plan}`];
  if (usage.meetings_quota !== null && usage.meetings_remaining !== null) {
    parts.push(
      usage.meetings_remaining === 1
        ? `resta 1 de ${usage.meetings_quota} reuniões`
        : `restam ${usage.meetings_remaining} de ${usage.meetings_quota} reuniões`,
    );
  }
  const end = usage.expires_at ? new Date(usage.expires_at) : null;
  if (end && !Number.isNaN(end.getTime())) parts.push(`vence em ${end.toLocaleDateString('pt-BR', { timeZone: 'UTC' })}`);
  return parts.join(' · ');
}

/** Parte da cota já usada, de 0 a 100, ou null sem cota. */
export function usagePercent(usage: PlusUsage | null | undefined): number | null {
  if (!usage?.token_quota) return null;
  return Math.min(100, Math.max(0, Math.round((usage.tokens_used / usage.token_quota) * 100)));
}
