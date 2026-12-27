import { expect, test } from 'bun:test';
import { Glob } from 'bun';
import { PRIVACY_POLICY_URL } from '../../src/components/PrivacyPolicyLink';

test('a política e o suporte do app não apontam para o projeto original', async () => {
  expect(PRIVACY_POLICY_URL).toBe('https://github.com/renanlocatizfernandes/meetily/blob/main/PRIVACY_POLICY.md');
  const src = `${import.meta.dir}/../../src`;
  const wrong: string[] = [];
  for await (const file of new Glob('**/*.{ts,tsx}').scan(src)) {
    const text = await Bun.file(`${src}/${file}`).text();
    if (/Zackriya-Solutions\/(meeting-minutes|meetily\/(issues|blob))/.test(text)) wrong.push(file);
  }
  expect(wrong).toEqual([]);
});
