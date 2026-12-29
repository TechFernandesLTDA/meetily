import { afterEach, beforeEach, expect, mock, test } from 'bun:test';
import { act, create, type ReactTestRenderer } from 'react-test-renderer';
import * as sonner from 'sonner';

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;

// Quantas vezes `is_recording` responde "não" antes de dizer que sim.
let freeAnswers = 0;
const invoke = mock(async () => freeAnswers-- <= 0);
const download = mock(async () => {});
const install = mock(async () => {});
const relaunch = mock(async () => {});

const core = { ...(await import('@tauri-apps/api/core')) };
mock.module('@tauri-apps/api/core', () => ({ ...core, invoke }));
mock.module('@tauri-apps/plugin-updater', () => ({ check: async () => ({ available: true, download, install }) }));
mock.module('@tauri-apps/plugin-process', () => ({ relaunch }));
mock.module('sonner', () => ({
  ...sonner,
  toast: Object.assign(() => {}, { success: () => {}, error: () => {}, info: () => {} }),
}));
const context = { ...(await import('../../src/contexts/RecordingStateContext')) };
mock.module('@/contexts/RecordingStateContext', () => ({
  ...context,
  useRecordingState: () => ({ status: context.RecordingStatus.IDLE }),
}));
const pass = ({ children }: { children?: React.ReactNode }) => <>{children}</>;
mock.module('@/components/ui/dialog', () => ({
  Dialog: pass, DialogContent: pass, DialogDescription: pass,
  DialogFooter: pass, DialogHeader: pass, DialogTitle: pass,
}));

const { UpdateDialog } = await import('../../src/components/UpdateDialog');

let renderer: ReactTestRenderer;
beforeEach(() => { download.mockClear(); install.mockClear(); relaunch.mockClear(); });
afterEach(async () => { await act(async () => renderer.unmount()); });

async function clickInstall() {
  const info = { available: true, currentVersion: '1.0.0', version: '1.0.1' };
  await act(async () => {
    renderer = create(<UpdateDialog open onOpenChange={() => {}} updateInfo={info} />);
  });
  const button = renderer.root.findAllByType('button')
    .find((node) => node.children.includes('Baixar e instalar'))!;
  await act(async () => { await button.props.onClick(); });
}

test('gravando, não baixa nem instala', async () => {
  freeAnswers = 0;
  await clickInstall();
  expect(download).not.toHaveBeenCalled();
  expect(install).not.toHaveBeenCalled();
});

test('gravação que começa durante o download não é cortada', async () => {
  freeAnswers = 1;
  await clickInstall();
  expect(download).toHaveBeenCalled();
  expect(install).not.toHaveBeenCalled();
  expect(relaunch).not.toHaveBeenCalled();
});

test('sem reunião, instala e reinicia', async () => {
  freeAnswers = 2;
  await clickInstall();
  expect(install).toHaveBeenCalled();
  expect(relaunch).toHaveBeenCalled();
});
