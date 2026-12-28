import { expect, test } from 'bun:test';
import { AI_COMPANY, usageLine, usagePercent, type PlusUsage } from '../../src/lib/meetilyPlus';

const usage: PlusUsage = {
  plan: 'trial', tokens_used: 125, token_quota: 500, tokens_remaining: 375,
  meetings_used: 4, meetings_quota: 5, meetings_remaining: 1, expires_at: '2027-01-10T00:00:00Z',
};

test('usage is described in plain words with the end date', () => {
  expect(usageLine(usage)).toBe('Teste grátis · resta 1 de 5 reuniões · vence em 10/01/2027');
  expect(usageLine({ ...usage, plan: 'monthly', meetings_quota: null, expires_at: null })).toBe('Plano mensal');
  expect(usageLine({ ...usage, meetings_remaining: 0, expires_at: 'x' })).toBe('Teste grátis · restam 0 de 5 reuniões');
});

test('percent needs a quota and stays between 0 and 100', () => {
  expect(usagePercent(usage)).toBe(25);
  expect(usagePercent({ ...usage, tokens_used: 900 })).toBe(100);
  expect(usagePercent({ ...usage, token_quota: null })).toBeNull();
  expect(usagePercent(null)).toBeNull();
});

test('the policy, the card and the Rust module tell the same story', async () => {
  const root = `${import.meta.dir}/../../..`;
  const read = (path: string) => Bun.file(`${root}/${path}`).text();
  const [policy, card, rust] = await Promise.all([
    read('PRIVACY_POLICY.md'), read('frontend/src/components/MeetilyPlusCard.tsx'), read('frontend/src-tauri/src/meetily_plus.rs'),
  ]);
  expect(policy).toContain(AI_COMPANY);
  // Venda pausada: nem preço nem botão de assinar.
  expect(card).not.toMatch(/R\$|Assinar|#planos/);
  // A chave e o identificador não passam pela janela.
  expect(card).not.toMatch(/localStorage|api_key|fetch\(/);
  expect(rust).toContain("Policy::none()");
});

test('while Plus is off the settings do not show the card, which is the only caller of the server', async () => {
  const { MEETILY_PLUS_AVAILABLE } = await import('../../src/lib/meetilyPlus');
  expect(MEETILY_PLUS_AVAILABLE).toBe(false);
  const callers: string[] = [];
  const src = `${import.meta.dir}/../../src`;
  for await (const file of new Bun.Glob('**/*.{ts,tsx}').scan(src)) {
    const text = await Bun.file(`${src}/${file}`).text();
    if (text.includes('meetily_plus_')) callers.push(file.replaceAll('\\', '/')); // Windows devolve `\`
    if (text.includes('<MeetilyPlusCard')) expect(text).toMatch(/MEETILY_PLUS_AVAILABLE && \(\s*<MeetilyPlusCard/);
  }
  expect(callers).toEqual(['components/MeetilyPlusCard.tsx']);
});
