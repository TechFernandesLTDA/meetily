import { expect, test } from 'bun:test';
import { Glob } from 'bun';

const root = `${import.meta.dir}/../../src`;

/** O evento model-config-updated leva a chave de API do usuário. */
test('no listener of the model configuration writes its payload to the console', async () => {
  const offenders: string[] = [];
  for await (const file of new Glob('**/*.{ts,tsx}').scan(root)) {
    const text = await Bun.file(`${root}/${file}`).text();
    for (const block of text.split("'model-config-updated'").slice(1)) {
      if (/console\.\w+\([^;]*\b(payload|config)\b\s*\)/.test(block.slice(0, 600))) offenders.push(file);
    }
  }
  expect(offenders).toEqual([]);
});

test('the published app drops console.log and keeps errors', () => {
  const script = "process.env.NODE_ENV='production';console.log(JSON.stringify(require('./next.config.js').compiler))";
  const run = Bun.spawnSync(['node', '-e', script], { cwd: `${import.meta.dir}/../..` });
  expect(JSON.parse(run.stdout.toString())).toEqual({ removeConsole: { exclude: ['error', 'warn'] } });
});
