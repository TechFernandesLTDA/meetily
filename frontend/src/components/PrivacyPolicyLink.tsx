import { invoke } from '@tauri-apps/api/core';
import { toast } from 'sonner';
import { errorText } from '@/lib/errorText';

export const PRIVACY_POLICY_URL = 'https://github.com/renanlocatizfernandes/meetily/blob/main/PRIVACY_POLICY.md';

/** Abre no navegador a política deste app, e não a do Meetily original. */
export function PrivacyPolicyLink() {
  const open = () => invoke('open_external_url', { url: PRIVACY_POLICY_URL }).catch((error) => {
    toast.error('Não foi possível abrir a política de privacidade', { description: errorText(error) });
  });
  return (
    <button type="button" className="underline underline-offset-2 hover:text-foreground" onClick={() => void open()}>
      Política de privacidade
    </button>
  );
}
