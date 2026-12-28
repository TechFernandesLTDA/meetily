import { afterEach, expect, mock, test } from 'bun:test';
import { act, create, type ReactTestRenderer } from 'react-test-renderer';

const calls: string[] = [];
let answers: Record<string, unknown> = {};
const originalCore = { ...(await import('@tauri-apps/api/core')) };
mock.module('@tauri-apps/api/core', () => ({
  ...originalCore,
  invoke: async (command: string) => {
    calls.push(command);
    const answer = answers[command];
    if (answer instanceof Error) throw answer.message;
    return answer;
  },
}));
const { MeetilyPlusCard } = await import('../../src/components/MeetilyPlusCard');

let view: ReactTestRenderer | undefined;
afterEach(async () => {
  await act(async () => view?.unmount());
  calls.length = 0;
  answers = {};
});

const text = () => JSON.stringify(view!.toJSON());
const button = (label: string) => view!.root.findAllByType('button').find((item) => JSON.stringify(item.children.map(String)).includes(label) || item.findAll(() => true).some((node) => node.children.includes(label)))!;
const none = { hasKey: false, usage: null, problem: null };

test('nothing but the local status is asked until the user clicks, and the notice comes first', async () => {
  answers = { meetily_plus_status: none };
  await act(async () => { view = create(<MeetilyPlusCard onActivate={() => {}} />); });
  expect(calls).toEqual(['meetily_plus_status']);
  expect(text()).toContain('saem deste computador');
  expect(text()).toContain('ainda não está à venda');
});

test('the trial activates the cloud model without showing the key', async () => {
  answers = {
    meetily_plus_status: none,
    meetily_plus_start_trial: { hasKey: true, problem: null, usage: { plan: 'trial', tokens_used: 0, token_quota: 10, tokens_remaining: 10, meetings_used: 0, meetings_quota: 5, meetings_remaining: 5, expires_at: null } },
  };
  const activated = mock((_: string) => {});
  await act(async () => { view = create(<MeetilyPlusCard onActivate={activated} />); });
  await act(async () => { button('Testar grátis em 5 reuniões').props.onClick(); });
  expect(activated).toHaveBeenCalledWith('meetily-plus-fast');
  expect(text()).toContain('restam 5 de 5 reuniões');
});

test('a refused trial changes nothing', async () => {
  answers = { meetily_plus_status: none, meetily_plus_start_trial: new Error('Muitos testes começaram nesta rede hoje.') };
  const activated = mock((_: string) => {});
  await act(async () => { view = create(<MeetilyPlusCard onActivate={activated} />); });
  await act(async () => { button('Testar grátis em 5 reuniões').props.onClick(); });
  expect(activated).not.toHaveBeenCalled();
  expect(text()).toContain('Testar grátis');
});
